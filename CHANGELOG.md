# Changelog

All notable changes to All In One are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Link to the All In One Support server in the README.

## [0.1.1] - 2026-12-27

### Changed

- Updated `rand` from 0.8 to 0.10 and migrated to the new API (`rand::rng()`, `random_range`, `random_bool`, `RngExt`, `IndexedRandom`).

## [0.1.0] - 2026-12-27

First public release.

### Added

- **70 commands** across seven categories: Core, Tools, Interactive, Quick fun, Productivity, Text & language and Lookups.
- **Interactive messages** with buttons, select menus, cards and forms, updated in place.
- **Button-driven games** with persistent records: trivia (50 questions), rock paper scissors, hangman, tic-tac-toe (minimax bot), blackjack, number guessing, slots and Would You Rather.
- **Generated images** rendered with a native Rust canvas: profile cards, QR codes, quote cards, leaderboards, ship cards, color swatches, wanted posters and achievement cards.
- **Live lookups**: weather (Open-Meteo), Wikipedia, dictionary, currency (Frankfurter), crypto (CoinGecko), countries, GitHub, recipes (TheMealDB), earthquakes (USGS) and IP geolocation.
- **Productivity tools**: persistent reminders with snooze and cancel buttons, to-do lists and notes.
- **SQLite persistence** in WAL mode for polls, reminders, to-dos, notes, trivia sessions, leaderboards, game sessions, game stats, Would You Rather votes and usage counters, with automatic migration from the legacy JSON store.
- **Reminder scheduler** that delivers due reminders to the right channel.
- **Resilient gateway client** with ping/pong, silence detection, exponential backoff with jitter and automatic reconnection.
- **Respectful REST client** with retries on `429 slow_down` and transient 5xx errors.
- **62 unit tests** covering calculators, parsers, game rules, database round-trips, utilities and image rendering.
- **Open-source project files**: MIT license, README with screenshots, contributing guide, code of conduct, security policy, issue forms, pull request template, CI workflow, release workflow, Dependabot configuration and Dockerfile.

### Changed

- Refreshed every command with reroll/refresh buttons, auto-detection, extra units, random options and richer cards.
- Expanded `/leaderboard` to cover every game with a board menu and image button.
- Expanded `/stats`, `/ping`, `/userinfo`, `/serverinfo`, `/members` and `/invite` with more detail and actions.
- Formatted the codebase with `rustfmt` and made it clean under `cargo clippy --all-targets -- -D warnings`.

[Unreleased]: https://github.com/jersuxsss/all-in-one/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.1.1
[0.1.0]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.1.0
