# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.7.0] - 2026-11-30

### Upgrade notes

- Back up your store directory before upgrading. It is migrated on the
  first start and cannot be read by Hydrapool 2.6.0 or earlier afterwards.
- Make sure `mode = "hydrapool"` is set in the `[stratum]` section of your
  config. Without it the pool runs in P2Poolv2 share chain mode. The
  example configs have set it since 2.5.9.
- `background_task_frequency_hours` in `[store]` is no longer used and can
  be removed. Old PPLNS shares are now pruned every 24 hours.
- On the first start, a warning that the store was built on another share
  chain genesis is expected. Hydrapool keeps no share chain, so it switches
  to the new genesis and keeps your users and PPLNS shares.

### Changed

- Update p2poolv2 libraries to v0.19.1
- Store accepted shares through a dedicated PPLNS share worker, so stratum
  connections no longer wait on database writes
- Calculate payouts with the simple PPLNS payout used by p2poolv2's
  hydrapool mode
- The coinbase now carries two zero-value `OP_RETURN` outputs from
  p2poolv2: a padding output and a share commitment hash

### Fixed

- Migrate stores written by Hydrapool 2.6.0 and earlier, which failed to
  open with p2poolv2 v0.19.1 (`UnexpectedEof` during the schema version 2
  migration)

## [2.6.0] - 2026-06-12

### Fixed

- Stop waiting for chain sync in hydrapool mode

## [2.5.9] - 2026-06-12

### Fixed

- Ignore pool ASERT difficulty used in P2Poolv2 when running a
  hydrapool PPLNS instance

## [2.5.5] - 2026-05-16

### Fixed

- Fix u64 saturation of total valid shares in prom exposition
- Fix docker release build on tags

## [2.5.4] - 2026-05-15

### Changed

- Optimisations for submit handling from p2poolv2 libs

## [2.5.3] - 2026-05-14

### Changed

- Remove windows and mac builds

## [2.5.2] - 2026-05-14

### Fixed

- Fix bad releease

## [2.5.1] - 2026-05-14

### Changed

- Update cargo dist ci workflow

## [2.5.0] - 2026-05-14

### Changed

- Update copyright and fix hydrapool name usage
- Add signal and background tasks modules
- Add debug log for first notify
- Bump p2poolv2 libs to v0.10.12

## [2.4.0] - 2026-01-24

### Changed

- Yanked release 2.3.0
- Bump p2poolv2 to v0.7.0

## [2.3.0] - 2026-01-20 - YANKED

### Changed

- Optimisations for reducing system load
- Bump p2poolv2 to v0.6.0


## [2.2.2] - 2026-01-19

### Changed

- Enable web api for prometheus

## [2.2.1] - 2026-01-19

Bad tag. Ignore.

## [2.2.0] - 2026-01-19

### Changed

- Optimise broadcast of notify messages to clients
- Clean up inactive users and workers from stats and prometheus exposition
- Bump p2poolv2 libs to v0.5.0

## [2.1.9] - 2026-01-18

### Fixed

- Support graceful terimation
- The above helps to remove spikes from grafana dashboard on system restart
- Bump p2poolv2 libs to v0.4.9

## [2.1.8] - 2026-01-16

### Fixed

- Performance optimisations
- Bump p2poolv2 libs to v0.4.8

## [2.1.7] - 2026-01-16

### Fixed

- Stop saving chain and pplns shares for now
- Bump p2poolv2 libs to v0.4.7


## [2.1.6] - 2026-01-15

### Fixed

- Increase notify channel capacity to handle concurrent clients
- Skip PPLNS computations when in 100% donation mode
- Bump p2poolv2 libs to v0.4.6

## [2.1.5] - 2026-01-15

### Fixed

- Skip PPLNS accounting if donation is at 100%. That enables non
  addresses as usernames and we avoid any parsing issues with
  btcaddresses when we allow random usernames.
- Bump p2poolv2 libs to v0.4.5

## [2.1.4] - 2026-01-15

### Fixed

- Skip address validation if donation is 100%, i.e. we are using
  hydrapool for a telelhash like event.
- Bump p2poolv2 libs to v0.4.4

## [2.1.3] - 2026-01-12

### Fixed

- Handle authorize failure using two strike policy is used in ckpool
- Bump p2poolv2 libs to v0.4.3

## [2.1.2] - 2026-01-12

### Fixed

- Properly pass the testing config option to stratum server

## [2.1.1] - 2026-01-12

### Changed

- Fix share count in grafana dashboard. We now show accepted shares
  and rejected shares.
- Bump p2poolv2 libs to v0.4.2

## [2.1.0] - 2026-01-12

### Changed

- Detect duplicate shares submitted by clients and reject them
- Add support for load testing by ignoring difficulty in test configs
- Bump p2poolv2 libs to v0.4.1

## [2.0.1] - 2025-12-24

### Changed

- Upgrade cargo dist to using macos-14 on github actions when building
  release binaries


## [2.0.0] - 2025-12-24

### Added

- Show coinbase distribution in grafana dashboard
- Upgrade to p2poolv2 hydrapool.v0.4.0

### Changed

- BREAKING: Use bitcoin compatible serialisation of shares in
  database. This requires that you nuke your existing store.db
  directory and start the server from no data. We want to make this
  change early before any servers are using Hydrapool at scale. We are
  not shipping a script to migrate existing data - if you really need
  it, please reach out to us and we'll try to make it work for
  you. Ideally, a PR will be welcome too with a script to migrate the
  rocksdb data.
- Update README with auth instructions on securing the server
- Use 256Foundation's address as default mainnet config


## [1.1.18] - 2025-10-31

### Fixed

- Change how we trigger docker build


## [1.1.17] - 2025-10-31

### Fixed

- Give package write permissions to build docker workflow

## [1.1.16] - 2025-10-31

### Fixed

- Prometheus docker image

## [1.1.15] - 2025-10-31

### Fixed

- Add extra artifacts for config and docker compose to release

## [1.1.14] - 2025-10-31

### Added

- Cosign docker images
- Add docker compose and config example to release
- Add docker compose instruction as primary way to run pool
- Support custom prometheus authentication

### Deprecated

- Ansible templates are not being maintained. We might bring them back
  in the future.
- Enable running workflows from github tags page.
- Sign docker images with cosign

## [1.1.13] - 2025-10-30

### Added

- Add docker files for hydrapool, grafana and prometheus
- Add a docker compose file for ease of use for end users
- Add docker build work flow to build docker images on github actions

## [1.1.12] - 2025-10-29

### Fixed

- Fix write permission for writing debian package from workflow

## [1.1.11] - 2025-10-29

### Fixed

- Book keeping fix for tag

## [1.1.10] - 2025-10-29

### Fixed

- Fix debian package failure to get release tag

## [1.1.9] - 2025-10-29

### Added

- Add debian package workflow using cargo-deb

[unreleased]: https://github.com/256-foundation/hydrapool/compare/v2.7.0...HEAD
[2.7.0]: https://github.com/256-foundation/hydrapool/compare/v2.6.0...v2.7.0
[2.6.0]: https://github.com/256-foundation/hydrapool/compare/v2.5.9...v2.6.0
[2.5.9]: https://github.com/256-foundation/hydrapool/compare/v2.5.8...v2.5.9
[2.5.1]: https://github.com/256-foundation/hydrapool/compare/v2.5.0...v2.5.1
[2.5.0]: https://github.com/256-foundation/hydrapool/compare/v2.4.0...v2.5.0
[2.4.0]: https://github.com/256-foundation/hydrapool/compare/v2.3.0...v2.4.0
[2.3.0]: https://github.com/256-foundation/hydrapool/compare/v2.2.2...v2.3.0
[2.2.2]: https://github.com/256-foundation/hydrapool/compare/v2.2.1...v2.2.2
[2.2.1]: https://github.com/256-foundation/hydrapool/compare/v2.2.0...v2.2.1
[2.2.0]: https://github.com/256-foundation/hydrapool/compare/v2.1.9...v2.2.0
[2.1.9]: https://github.com/256-foundation/hydrapool/compare/v2.1.8...v2.1.9
[2.1.8]: https://github.com/256-foundation/hydrapool/compare/v2.1.7...v2.1.8
[2.1.7]: https://github.com/256-foundation/hydrapool/compare/v2.1.6...v2.1.7
[2.1.6]: https://github.com/256-foundation/hydrapool/compare/v2.1.5...v2.1.6
[2.1.5]: https://github.com/256-foundation/hydrapool/compare/v2.1.4...v2.1.5
[2.1.4]: https://github.com/256-foundation/hydrapool/compare/v2.1.3...v2.1.4
[2.1.3]: https://github.com/256-foundation/hydrapool/compare/v2.1.2...v2.1.3
[2.1.2]: https://github.com/256-foundation/hydrapool/compare/v2.1.1...v2.1.2
[2.1.1]: https://github.com/256-foundation/hydrapool/compare/v2.1.0...v2.1.1
[2.1.0]: https://github.com/256-foundation/hydrapool/compare/v2.0.1...v2.1.0
[2.0.1]: https://github.com/256-foundation/hydrapool/compare/v2.0.0...v2.0.1
[2.0.0]: https://github.com/256-foundation/hydrapool/compare/v1.1.18...v2.0.0
[1.1.18]: https://github.com/256-foundation/hydrapool/compare/v1.1.17...v1.1.18
[1.1.17]: https://github.com/256-foundation/hydrapool/compare/v1.1.16...v1.1.17
[1.1.16]: https://github.com/256-foundation/hydrapool/compare/v1.1.15...v1.1.16
[1.1.15]: https://github.com/256-foundation/hydrapool/compare/v1.1.14...v1.1.15
[1.1.14]: https://github.com/256-foundation/hydrapool/compare/v1.1.13...v1.1.14
[1.1.13]: https://github.com/256-foundation/hydrapool/compare/v1.1.12...v1.1.13
[1.1.12]: https://github.com/256-foundation/hydrapool/compare/v1.1.11...v1.1.12
[1.1.11]: https://github.com/256-foundation/hydrapool/compare/v1.1.10...v1.1.11
[1.1.10]: https://github.com/256-foundation/hydrapool/compare/v1.1.9...v1.1.10
[1.1.9]: https://github.com/256-foundation/hydrapool/compare/v1.1.8...v1.1.9

