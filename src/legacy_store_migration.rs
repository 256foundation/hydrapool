// Copyright (C) 2024-2026 Hydrapool Developers (see AUTHORS)
//
// This file is part of Hydrapool.
//
// Hydrapool is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free
// Software Foundation, either version 3 of the License, or (at your option)
// any later version.
//
// Hydrapool is distributed in the hope that it will be useful, but WITHOUT ANY
// WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
// FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License along with
// Hydrapool. If not, see <https://www.gnu.org/licenses/>.

//! Hydrapool-only fix-up of stores written by p2poolv2 v0.12 and earlier
//! (Hydrapool 2.6.0 and earlier), run before p2poolv2 opens the store.
//!
//! p2poolv2 v0.13 appended a `coinbase_root_height` u32 to every `outputs`
//! row without a schema migration. p2poolv2's own migration to schema
//! version 2 assumes every unversioned store already has it, so it fails
//! with `UnexpectedEof` on an older store.
//!
//! A Hydrapool store holds no share chain beyond its genesis, so the only
//! outputs rows are the genesis coinbase outputs, at height 0. The root
//! coinbase height of a coinbase output is its own block's height, so
//! appending a zero `coinbase_root_height` gives exactly what v0.13+ would
//! have written. Hydrapool then replaces the old genesis anyway
//! (`init_for_mode` in hydrapool mode); the point of migrating instead of
//! deleting the store is to keep users and PPLNS shares.
//!
//! The on-disk layout is hardcoded here instead of using p2poolv2's
//! encoders, because it is the frozen v0.12 layout and must not follow
//! later changes in p2poolv2.
//!
//! The store is opened outside p2poolv2's `Store`, so every column family
//! that p2poolv2 gives a merge operator must get the same one here: when
//! RocksDB replays the write-ahead log without it, replay stops at the
//! first merge record and the rest of the log is dropped. A read-only open
//! decides whether anything needs fixing, so an up-to-date store is never
//! opened writable by this module.

use bitcoin::consensus::{Decodable, Encodable, encode};
use bitcoin::{BlockHash, TxOut};
use rocksdb::{ColumnFamilyDescriptor, DB, IteratorMode, Options, WriteBatch};
use std::fmt;
use std::path::Path;
use tracing::info;

/// Column family holding transaction outputs, keyed `"{txid}:{index}"`.
const OUTPUTS_CF: &str = "outputs";

/// Column family holding the schema version once p2poolv2 has versioned
/// the store.
const METADATA_CF: &str = "metadata";

/// Column family with one row per stored share block.
const BLOCK_TXIDS_CF: &str = "block_txids";

/// Key p2poolv2 writes in `METADATA_CF` once a store is versioned.
const SCHEMA_VERSION_KEY: &[u8] = b"schema_version";

/// Bytes after the `TxOut` in a v0.12 outputs row: the coinbase flag.
const LEGACY_TRAILER_LENGTH: usize = 1;

/// Bytes after the `TxOut` in a v0.13+ outputs row: the coinbase flag, then
/// `coinbase_root_height` as a consensus-encoded (little-endian) u32.
const CURRENT_TRAILER_LENGTH: usize = 5;

/// A consensus-encoded `coinbase_root_height` of 0, the genesis height.
const GENESIS_COINBASE_ROOT_HEIGHT: [u8; 4] = [0; 4];

/// Consensus encoding of `true`, the coinbase flag.
const COINBASE_FLAG_TRUE: u8 = 1;

/// Column families p2poolv2 opens with `blockhash_list_merge`, in v0.12
/// and in v0.19.
const MERGE_COLUMN_FAMILIES: [&str; 4] = ["block_index", "block_height", "txids_blocks", "uncles"];

/// Name p2poolv2 registers its merge operator under.
const MERGE_OPERATOR_NAME: &str = "blockhash_list_merge";

#[derive(Debug)]
pub enum LegacyStoreError {
    Database(rocksdb::Error),
    /// The store has rows this fix-up cannot repair safely.
    Unsupported(String),
}

impl fmt::Display for LegacyStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LegacyStoreError::Database(error) => write!(f, "store error: {error}"),
            LegacyStoreError::Unsupported(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for LegacyStoreError {}

impl From<rocksdb::Error> for LegacyStoreError {
    fn from(error: rocksdb::Error) -> Self {
        LegacyStoreError::Database(error)
    }
}

/// Bring the outputs rows of a pre-v0.13 store at `path` up to the v0.13
/// layout so p2poolv2's migrations can run. Returns how many rows were
/// rewritten.
///
/// Does nothing for a missing store, a store p2poolv2 has already
/// versioned, or one whose rows are already in the v0.13 layout, so it is
/// safe to run on every start. All rewrites go in one batch.
pub fn migrate_legacy_outputs(path: &str) -> Result<usize, LegacyStoreError> {
    //* A fresh store has nothing to fix
    if !Path::new(path).join("CURRENT").exists() {
        return Ok(0);
    }
    let column_families = DB::list_cf(&Options::default(), path)?;
    if !column_families.iter().any(|cf| cf == OUTPUTS_CF) {
        return Ok(0);
    }

    //* Decide read-only, so a store with nothing to fix is never opened writable
    {
        let db = DB::open_cf_descriptors_read_only(
            &Options::default(),
            path,
            column_family_descriptors(&column_families),
            false,
        )?;
        if legacy_outputs_rows(&db)?.is_empty() {
            return Ok(0);
        }
    }

    let db = DB::open_cf_descriptors(
        &Options::default(),
        path,
        column_family_descriptors(&column_families),
    )?;
    let legacy_rows = legacy_outputs_rows(&db)?;
    let outputs_cf = db.cf_handle(OUTPUTS_CF).unwrap();
    let mut batch = WriteBatch::default();
    for (key, value) in &legacy_rows {
        let mut migrated = value.clone();
        migrated.extend_from_slice(&GENESIS_COINBASE_ROOT_HEIGHT);
        batch.put_cf(&outputs_cf, key, migrated);
    }
    db.write(batch)?;
    info!(
        "Migrated {} outputs rows of pre-v0.13 store at {path} to the v0.13 layout",
        legacy_rows.len()
    );
    Ok(legacy_rows.len())
}

/// A raw (key, value) row of the outputs column family.
type OutputsRow = (Vec<u8>, Vec<u8>);

/// The outputs rows of `db` still in the v0.12 layout.
///
/// Empty for a store p2poolv2 has versioned. Fails, before anything is
/// written, if a v0.12 row's coinbase root height cannot be known to be 0.
fn legacy_outputs_rows(db: &DB) -> Result<Vec<OutputsRow>, LegacyStoreError> {
    //* A versioned store was written by v0.13+ and is p2poolv2's to migrate
    if let Some(metadata_cf) = db.cf_handle(METADATA_CF)
        && db.get_cf(&metadata_cf, SCHEMA_VERSION_KEY)?.is_some()
    {
        return Ok(Vec::new());
    }

    let outputs_cf = db.cf_handle(OUTPUTS_CF).unwrap();
    let mut legacy_rows = Vec::new();
    for entry in db.iterator_cf(&outputs_cf, IteratorMode::Start) {
        let (key, value) = entry?;
        let key_display = String::from_utf8_lossy(&key).into_owned();
        let mut reader = &value[..];
        TxOut::consensus_decode(&mut reader).map_err(|error| {
            LegacyStoreError::Unsupported(format!(
                "outputs row {key_display} does not decode as an output: {error}"
            ))
        })?;
        match reader.len() {
            CURRENT_TRAILER_LENGTH => {}
            LEGACY_TRAILER_LENGTH if reader[0] == COINBASE_FLAG_TRUE => {
                legacy_rows.push((key.to_vec(), value.to_vec()));
            }
            LEGACY_TRAILER_LENGTH => {
                return Err(LegacyStoreError::Unsupported(format!(
                    "outputs row {key_display} is a non-coinbase output in the v0.12 layout; \
                     its coinbase root height cannot be inferred"
                )));
            }
            other => {
                return Err(LegacyStoreError::Unsupported(format!(
                    "outputs row {key_display} has {other} unexpected bytes after the output"
                )));
            }
        }
    }

    //* Only a genesis-only store has height 0 for every coinbase output
    if !legacy_rows.is_empty() {
        let block_count = match db.cf_handle(BLOCK_TXIDS_CF) {
            Some(block_txids_cf) => db.iterator_cf(&block_txids_cf, IteratorMode::Start).count(),
            None => 0,
        };
        if block_count > 1 {
            return Err(LegacyStoreError::Unsupported(format!(
                "store predates p2poolv2 v0.13 and holds {block_count} share blocks; only a \
                 store with just its genesis block can be migrated. Move the store aside to \
                 start with a new one."
            )));
        }
    }
    Ok(legacy_rows)
}

/// Descriptors for every column family on disk, with p2poolv2's merge
/// operator on the ones p2poolv2 merges into. Other options, such as bloom
/// filters, only affect performance and are left at their defaults.
fn column_family_descriptors(column_families: &[String]) -> Vec<ColumnFamilyDescriptor> {
    column_families
        .iter()
        .map(|name| {
            let mut options = Options::default();
            if MERGE_COLUMN_FAMILIES.contains(&name.as_str()) {
                options.set_merge_operator_associative(MERGE_OPERATOR_NAME, blockhash_list_merge);
            }
            ColumnFamilyDescriptor::new(name, options)
        })
        .collect()
}

/// Copy of p2poolv2's `blockhash_list_merge` (`p2poolv2_lib/src/store/mod.rs`,
/// unchanged from v0.12 to v0.19): appends each operand's blockhashes not
/// already in the list. It must produce what p2poolv2's would, as RocksDB
/// may run it when it flushes or compacts while this module has the store
/// open.
fn blockhash_list_merge(
    _key: &[u8],
    existing_val: Option<&[u8]>,
    operands: &rocksdb::MergeOperands,
) -> Option<Vec<u8>> {
    let mut blockhashes: Vec<BlockHash> = match existing_val {
        Some(bytes) => parse_blockhash_bytes(bytes)?,
        None => Vec::new(),
    };
    for operand in operands {
        for hash in parse_blockhash_bytes(operand)? {
            if !blockhashes.contains(&hash) {
                blockhashes.push(hash);
            }
        }
    }
    let mut result = Vec::new();
    blockhashes.consensus_encode(&mut result).ok()?;
    Some(result)
}

/// Copy of p2poolv2's `parse_blockhash_bytes`: a raw 32-byte blockhash, or
/// a serialized `Vec<BlockHash>`, which is never 32 bytes long.
fn parse_blockhash_bytes(bytes: &[u8]) -> Option<Vec<BlockHash>> {
    const BLOCKHASH_LENGTH: usize = 32;
    if bytes.len() == BLOCKHASH_LENGTH {
        return Some(vec![encode::deserialize::<BlockHash>(bytes).ok()?]);
    }
    encode::deserialize::<Vec<BlockHash>>(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitcoin::consensus::serialize;
    use bitcoin::{Amount, ScriptBuf};
    use tempfile::tempdir;

    const ALL_CFS: [&str; 4] = [OUTPUTS_CF, METADATA_CF, BLOCK_TXIDS_CF, "block_height"];

    fn output_bytes(value: u64) -> Vec<u8> {
        serialize(&TxOut {
            value: Amount::from_sat(value),
            script_pubkey: ScriptBuf::new_op_return([1u8, 2, 3]),
        })
    }

    fn legacy_row(value: u64, is_coinbase: bool) -> Vec<u8> {
        let mut bytes = output_bytes(value);
        bytes.extend(serialize(&is_coinbase));
        bytes
    }

    fn current_row(value: u64, root_height: u32) -> Vec<u8> {
        let mut bytes = legacy_row(value, true);
        bytes.extend(serialize(&root_height));
        bytes
    }

    /// Write a store with `outputs` and `block_count` block_txids rows,
    /// optionally versioned.
    fn write_store(path: &str, outputs: &[(&str, Vec<u8>)], block_count: usize, versioned: bool) {
        let mut options = Options::default();
        options.create_if_missing(true);
        options.create_missing_column_families(true);
        let names: Vec<String> = ALL_CFS.iter().map(|name| name.to_string()).collect();
        let db =
            DB::open_cf_descriptors(&options, path, column_family_descriptors(&names)).unwrap();
        let outputs_cf = db.cf_handle(OUTPUTS_CF).unwrap();
        for (key, value) in outputs {
            db.put_cf(&outputs_cf, key, value).unwrap();
        }
        let block_txids_cf = db.cf_handle(BLOCK_TXIDS_CF).unwrap();
        for index in 0..block_count {
            db.put_cf(&block_txids_cf, format!("block{index}"), b"txids")
                .unwrap();
        }
        if versioned {
            let metadata_cf = db.cf_handle(METADATA_CF).unwrap();
            db.put_cf(&metadata_cf, SCHEMA_VERSION_KEY, serialize(&2u32))
                .unwrap();
        }
    }

    fn read_output(path: &str, key: &str) -> Vec<u8> {
        let names: Vec<String> = ALL_CFS.iter().map(|name| name.to_string()).collect();
        let db = DB::open_cf_descriptors_read_only(
            &Options::default(),
            path,
            column_family_descriptors(&names),
            false,
        )
        .unwrap();
        let outputs_cf = db.cf_handle(OUTPUTS_CF).unwrap();
        db.get_cf(&outputs_cf, key).unwrap().unwrap()
    }

    /// Merge records still only in the write-ahead log, as p2poolv2 leaves
    /// them, survive the migration's opens and read back with p2poolv2's
    /// merge operator.
    #[test]
    fn test_unflushed_merges_survive_migration() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        write_store(path, &[("tx:0", legacy_row(100, true))], 1, false);
        let first = [1u8; 32];
        let second = [2u8; 32];
        {
            //* With the WAL on, RocksDB does not flush memtables on close
            let options = Options::default();
            let names: Vec<String> = ALL_CFS.iter().map(|name| name.to_string()).collect();
            let db =
                DB::open_cf_descriptors(&options, path, column_family_descriptors(&names)).unwrap();
            let block_height_cf = db.cf_handle("block_height").unwrap();
            db.merge_cf(&block_height_cf, b"height0", first).unwrap();
            db.merge_cf(&block_height_cf, b"height0", second).unwrap();
            //* Written after the merges, so lost if log replay stops at them
            let metadata_cf = db.cf_handle(METADATA_CF).unwrap();
            db.put_cf(&metadata_cf, b"after_merges", b"marker").unwrap();
        }

        assert_eq!(migrate_legacy_outputs(path).unwrap(), 1);

        let names: Vec<String> = ALL_CFS.iter().map(|name| name.to_string()).collect();
        let db = DB::open_cf_descriptors_read_only(
            &Options::default(),
            path,
            column_family_descriptors(&names),
            false,
        )
        .unwrap();
        let block_height_cf = db.cf_handle("block_height").unwrap();
        let merged = db.get_cf(&block_height_cf, b"height0").unwrap().unwrap();
        let expected: Vec<BlockHash> = vec![
            encode::deserialize(&first).unwrap(),
            encode::deserialize(&second).unwrap(),
        ];
        assert_eq!(merged, encode::serialize(&expected));
        let metadata_cf = db.cf_handle(METADATA_CF).unwrap();
        assert!(db.get_cf(&metadata_cf, b"after_merges").unwrap().is_some());
    }

    #[test]
    fn test_missing_store_is_left_alone() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("store.db");
        assert_eq!(migrate_legacy_outputs(path.to_str().unwrap()).unwrap(), 0);
        assert!(!path.exists());
    }

    #[test]
    fn test_legacy_genesis_outputs_get_zero_root_height_once() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        write_store(
            path,
            &[
                ("tx:0", legacy_row(100, true)),
                ("tx:1", legacy_row(0, true)),
            ],
            1,
            false,
        );

        assert_eq!(migrate_legacy_outputs(path).unwrap(), 2);
        assert_eq!(read_output(path, "tx:0"), current_row(100, 0));
        assert_eq!(read_output(path, "tx:1"), current_row(0, 0));

        //* A second run finds nothing to do
        assert_eq!(migrate_legacy_outputs(path).unwrap(), 0);
        assert_eq!(read_output(path, "tx:0"), current_row(100, 0));
    }

    #[test]
    fn test_versioned_store_is_left_alone() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        write_store(path, &[("tx:0", legacy_row(100, true))], 1, true);

        assert_eq!(migrate_legacy_outputs(path).unwrap(), 0);
        assert_eq!(read_output(path, "tx:0"), legacy_row(100, true));
    }

    #[test]
    fn test_current_layout_rows_are_left_alone() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        write_store(path, &[("tx:0", current_row(100, 7))], 2, false);

        assert_eq!(migrate_legacy_outputs(path).unwrap(), 0);
        assert_eq!(read_output(path, "tx:0"), current_row(100, 7));
    }

    #[test]
    fn test_legacy_store_with_more_than_genesis_is_refused_untouched() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        write_store(path, &[("tx:0", legacy_row(100, true))], 2, false);

        let error = migrate_legacy_outputs(path).unwrap_err();
        assert!(matches!(error, LegacyStoreError::Unsupported(_)));
        assert_eq!(read_output(path, "tx:0"), legacy_row(100, true));
    }

    #[test]
    fn test_legacy_non_coinbase_output_is_refused_untouched() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        write_store(path, &[("tx:0", legacy_row(100, false))], 1, false);

        let error = migrate_legacy_outputs(path).unwrap_err();
        assert!(matches!(error, LegacyStoreError::Unsupported(_)));
        assert_eq!(read_output(path, "tx:0"), legacy_row(100, false));
    }
}
