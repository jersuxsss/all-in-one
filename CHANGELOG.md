# Changelog

All notable changes to All In One are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-29

### Added

- **`/support` command** with support server invite, GitHub link, help center and a ticket button inside the support server.
- **Private ticket system**: the 🎫 Open a ticket button creates a thread in `#support`, sets permissions for the creator and Support Team, and adds a 🔒 Close ticket button.
- **Support link in every command**: all responses include a 🆘 Support button (including forms and component updates).
- **Advanced support server**: Community and Information categories, new channels (`introductions`, `showcase`, `off-topic`, `faq`, `status`, `changelog`), roles (`Contributor`, `Bot Tester`, `Bug Hunter`), pinned guides, ticket button and refreshed welcome/support/bug/suggestion/announcement/rules cards.
- Support server settings in config and `.env.example` (`SUPPORT_SERVER_ID`, `SUPPORT_CHANNEL_ID`, `SUPPORT_ROLE_ID`, `SUPPORT_SERVER_INVITE`, `GITHUB_URL`).
- New tests for QR content types, UUID formats, password entropy, random uniqueness, riddle hints, ship names/meters, vaporwave decoding and calculator functions.

### Changed

- **Every command category improved** with richer cards, extra fields, buttons, menus, options and examples:
  - Core: `/ping`, `/about`, `/invite`, `/stats`, `/serverinfo`, `/userinfo`, `/roles`, `/members` and `/card` gained more detail and actions.
  - Tools: `/calc` functions and example button; `/time` UTC/day/week/random zone; `/timestamp` fields and random; `/convert` swap and rates; `/color` inversion and WCAG; `/qr` types and link; `/base64`, `/morse`, `/binary` and `/caesar` reverse buttons; `/hash` Base64/uppercase; `/uuid` formats; `/password` symbols/entropy; `/random` unique mode; `/bmi` goal and categories; `/age` totals and zodiac; `/zodiac` modality/planet/compatibility/today; `/tip` quick percentages; `/moon` quarters and refresh.
  - Interactive: trivia stats and leaderboard; dice odds; poll menus and leading option; RPS rules/records; leaderboard medals/rank/random; countdown totals; hangman length; tic-tac-toe menu; blackjack totals/deck; guess give-up; slot payouts/odds; Would You Rather leading/vote.
  - Quick Fun: 8-ball outlook; coin flip calls/percentages; choose runner-up/odds; ship meter/name/vibe; rate stars/review; joke/quote/fact numbers; quote/fact of the day; riddle hints; wanted random rewards; achievement tiers.
  - Productivity: reminder snooze options and status; reminders summary; to-do completion stats; note word/character counts.
  - Text & Lookups: reversible morse/binary/caesar/vaporwave; lorem sentences; mock start option; weather °C/°F/pressure/coordinates/timezone; wiki type/reading time; define antonyms/audio; currency swap/inverse; crypto direction/updated; country flag/codes; GitHub topics/watchers; recipe random/video; earthquake day/week toggle/tsunami/depth; IP map link.
- Updated README, command count badges and documentation for 71 commands and 72 tests.
- Bumped version to 0.2.0.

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

[Unreleased]: https://github.com/jersuxsss/all-in-one/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.2.0
[0.1.1]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.1.1
[0.1.0]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.1.0
