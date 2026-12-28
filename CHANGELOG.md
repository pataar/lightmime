# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.3.0](https://github.com/pataar/lightmime/compare/v1.2.0...v1.3.0) - 2026-12-28

### Added

- live landing page hero and a new logo ([#88](https://github.com/pataar/lightmime/pull/88))

## [1.2.0](https://github.com/pataar/lightmime/compare/v1.1.0...v1.2.0) - 2026-12-28

### Added

- *(mqtt)* choose the entertainment area from Home Assistant ([#78](https://github.com/pataar/lightmime/pull/78))

### Fixed

- *(gui)* keep running in the tray when the window closes ([#77](https://github.com/pataar/lightmime/pull/77))

### Other

- describe using Bifrost instead of a Hue bridge ([#81](https://github.com/pataar/lightmime/pull/81))
- *(deps)* bump ksni from 0.3.9 to 0.4.0 ([#86](https://github.com/pataar/lightmime/pull/86))
- *(gui)* move from gpui-pre to gpui 0.3 ([#82](https://github.com/pataar/lightmime/pull/82))

## [1.1.0](https://github.com/pataar/lightmime/compare/v1.0.1...v1.1.0) - 2026-12-21

### Added

- ship a .deb for Debian and Ubuntu with each release ([#69](https://github.com/pataar/lightmime/pull/69))
- *(gui)* redesign the window and animate its state changes ([#71](https://github.com/pataar/lightmime/pull/71))

## [1.0.1](https://github.com/pataar/lightmime/compare/v1.0.0...v1.0.1) - 2026-12-18

### Fixed

- *(gui)* open the docs, not the landing page, from the Docs link ([#68](https://github.com/pataar/lightmime/pull/68))

### Other

- make the site, docs and README easier to find for Hue Sync searches on Linux ([#65](https://github.com/pataar/lightmime/pull/65))
- release v1.0.0 ([#63](https://github.com/pataar/lightmime/pull/63))

## [1.0.0](https://github.com/pataar/lightmime/compare/v0.7.1...v1.0.0) - 2026-12-11

### Other

- declare 1.0: the D-Bus interface, Home Assistant entities, `lightmime status --waybar` output and config file are stable

## [0.7.1](https://github.com/pataar/lightmime/compare/v0.7.0...v0.7.1) - 2026-12-06

### Added

- *(gui)* ask for a GitHub star in the footer link ([#60](https://github.com/pataar/lightmime/pull/60))

### Other

- update Cargo.lock dependencies

## [0.7.0](https://github.com/pataar/lightmime/compare/v0.6.0...v0.7.0) - 2026-11-18

### Added

- [**breaking**] let the outermost lights sample the screen's edges ([#53](https://github.com/pataar/lightmime/pull/53))

## [0.6.0](https://github.com/pataar/lightmime/compare/v0.5.1...v0.6.0) - 2026-11-17

### Added

- leave black bars out of the picture the lights sample ([#41](https://github.com/pataar/lightmime/pull/41))

### Fixed

- keep black bars while subtitles show in one of them ([#52](https://github.com/pataar/lightmime/pull/52))
- *(core)* cap DTLS at 1.2 so OpenSSL 4 builds can stream ([#51](https://github.com/pataar/lightmime/pull/51))

## [0.5.1](https://github.com/pataar/lightmime/compare/v0.5.0...v0.5.1) - 2026-11-17

### Fixed

- average the whole screen, in linear light, when scaling down ([#40](https://github.com/pataar/lightmime/pull/40))

### Other

- *(mqtt)* publish the state topics only when they change ([#46](https://github.com/pataar/lightmime/pull/46))
- *(capture)* keep the screen's shared memory mapped between frames ([#48](https://github.com/pataar/lightmime/pull/48))
- run the binary on two tokio workers ([#45](https://github.com/pataar/lightmime/pull/45))
- stop the engine's health timer while not syncing ([#43](https://github.com/pataar/lightmime/pull/43))

## [0.5.0](https://github.com/pataar/lightmime/compare/v0.4.1...v0.5.0) - 2026-11-17

### Added

- [**breaking**] name the lights on the room map's dots ([#39](https://github.com/pataar/lightmime/pull/39))

### Other

- move to Rust 1.100, use what it stabilised, add workspace lints ([#34](https://github.com/pataar/lightmime/pull/34))

## [0.4.1](https://github.com/pataar/lightmime/compare/v0.4.0...v0.4.1) - 2026-11-09

### Added

- make the engine's state machine explicit; stop works while starting ([#27](https://github.com/pataar/lightmime/pull/27))

## [0.4.0](https://github.com/pataar/lightmime/compare/v0.3.0...v0.4.0) - 2026-11-01

### Added

- control a running lightmime over D-Bus
- *(gui)* show a live room map in the status card ([#23](https://github.com/pataar/lightmime/pull/23))

### Other

- Hyprland and Omarchy page, remote-control commands
- make the landing page answer the first questions sooner

## [0.3.0](https://github.com/pataar/lightmime/compare/v0.2.0...v0.3.0) - 2026-10-29

### Added

- *(gui)* show version, author and project link in the window ([#14](https://github.com/pataar/lightmime/pull/14))
- *(gui)* tint the window background with the screen's colours while syncing ([#17](https://github.com/pataar/lightmime/pull/17))
- *(gui)* show the round trip to the bridge while syncing ([#15](https://github.com/pataar/lightmime/pull/15))

### Other

- move the book to /docs and add a landing page ([#18](https://github.com/pataar/lightmime/pull/18))
- render the whole window in the screenshots and show them sharp ([#21](https://github.com/pataar/lightmime/pull/21))

## [0.2.0](https://github.com/pataar/lightmime/compare/v0.1.4...v0.2.0) - 2026-10-29

### Added

- *(engine)* fade between the lights' own state and sync

## [0.1.4](https://github.com/pataar/lightmime/compare/v0.1.3...v0.1.4) - 2026-10-28

### Other

- *(capture)* ask the compositor for frames at the sync rate ([#8](https://github.com/pataar/lightmime/pull/8))

## [0.1.3](https://github.com/pataar/lightmime/compare/v0.1.2...v0.1.3) - 2026-10-27

### Fixed

- *(mqtt)* stop queueing status publishes while disconnected
- *(engine)* ignore stream failures from a session that already ended

## [0.1.2](https://github.com/pataar/lightmime/compare/v0.1.1...v0.1.2) - 2026-10-27

### Other

- fix build
- formatting

## [0.1.1](https://github.com/pataar/lightmime/compare/v0.1.0...v0.1.1) - 2026-10-27

### Added

- *(gui)* option to start syncing at login

### Fixed

- *(mqtt)* use OpenSSL for MQTT TLS instead of rustls

### Other

- share pairing retry, slider limits and state helpers

### Added

- Screen capture through the ScreenCast portal and PipeWire, mapped onto the lights of a Hue entertainment area and
  streamed over the Entertainment API.
- A window and tray icon (`lightmime gui`): pairing with bridge discovery, area choice, live tuning and start at login.
- A headless mode (`lightmime run`) and a systemd user unit.
- Optional Home Assistant integration over MQTT discovery.
- CLI commands to pair, import Lumux's pairing, list and choose areas, and test the connection.
- A Flatpak, with its own repository at <https://lightmime.pataar.nl/flatpak/lightmime.flatpakrepo>.
- Documentation at <https://lightmime.pataar.nl>.
