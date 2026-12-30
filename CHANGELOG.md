# Changelog

All notable changes to All In One are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0] - 2026-12-30

### Added

- **Per-server verification** with three configurable levels: Level 1 one-click button, Level 2 math challenge form and Level 3 generated image captcha. Settings include verified role, verification channel and custom prompt message with `{user}`, `{username}`, `{server}` and `{member_count}` variables.
- **`/verify` command** and join-time verification prompts: new members get a card with a Verify button in the configured channel; challenges expire after 10 minutes, allow 3 attempts and assign the verified role through `PUT /api/v1/servers/{server}/members/{user}/roles/{role}`.
- **Welcome messages** per server: enable a welcome card in a chosen channel with a customizable template and live member count.
- **Per-server ticket panels**: enable tickets per server, configure staff role, prefix, welcome message and closed message, and post a panel with the new **`/ticketpanel`** command (server owner/admin only). Ticket threads restrict visibility to the creator and staff role and can be closed by the creator or staff.
- **`/website` command** with Website, Dashboard, GitHub and Support buttons, plus website/dashboard links in `/help`, `/about`, `/ping`, `/invite`, `/stats` and `/support`.
- **Dashboard Server systems editor**: Configure (and the owner's Server setup view) now edits verification, welcome and ticket settings per server with channel and role pickers populated from the live bot cache. `GET/PUT /api/user/server-config` includes nested `verification`, `welcome`, `tickets`, `channels` and `roles`.
- Matador API helper `add_member_role` and captcha renderer `render_captcha` (420×160 PNG).
- Tests for verification challenge generation, answer matching, template variables, command registry count (74) and per-server system settings validation (95 tests total).

### Changed

- New project description and website copy covering verification, welcome messages, per-server tickets and dashboard configuration; updated command count to 74 and default site notice/changelog to v0.6.0.
- Owner deck includes a Server setup nav entry for configuring any server the bot can see; normal users keep Configure for servers they own or administer.

### Fixed

- Bumped version to `0.6.0`.

## [0.5.0] - 2026-12-30

### Added

- **Owner-gated admin deck**: Matador user `130666920088174592` (overridable with `DASHBOARD_OWNER_ID`) always signs in with the full admin menu. Other Matador accounts get the normal user menu; password sessions remain owner/admin fallback.
- **Normal user deck**: Overview and Servers plus a new **Configure** view for Matador users who own or administer servers. Users pick a server they manage, enable/disable commands for it and override command descriptions.
- **Per-server configuration** stored as `server_config:<server_id>` in SQLite, with `/api/user/server-config` GET/PUT endpoints protected by Matador server admin permissions. Overrides merge with global settings in command dispatch, `/help`, `/about` and `/stats`.
- Tests for owner role gating, per-server permissions and server config validation/merging (91 tests total).

### Changed

- Matador admin role is no longer granted automatically to support-server or bot-server admins; only the owner account sees the admin menu.
- Dashboard labels distinguish Owner and User; normal user overview copy and menu are tailored to server owners.

### Fixed

- Bumped version to `0.5.0`.

## [0.4.3] - 2026-12-30

### Added

- Official production domain: **https://jersuxstudios.podu.dev** (dashboard at `/dashboard`, Matador OAuth callback `https://jersuxstudios.podu.dev/api/auth/matador/callback`).
- Custom 1200×630 Signal Deck embed banner served at `/assets/og.png`, with Open Graph and Twitter card metadata, canonical URL and dynamic embed metadata from the dashboard configuration.
- README banner and website/dashboard links updated for the new domain.

### Changed

- Default `bot.public_url`, Matador OAuth redirect URI and bot embeds (`/help`, `/about`, `/support`) now point to `https://jersuxstudios.podu.dev`.
- Dashboard auth kicker and security info show the Signal Deck branding and current host instead of the internal port.
- `.env.example` documents the production OAuth callback URL.

### Fixed

- Matador sign-in now sends the redirect URI registered in the Matador developer portal (`https://jersuxstudios.podu.dev/api/auth/matador/callback`), fixing login failures caused by the old `http://nl-ams01.altare.global:28571` callback.
- Bumped version to `0.4.3`.

## [0.4.2] - 2026-12-30

### Fixed

- Matador server icons and profile avatars now resolve to `{MATADOR_URL}/api/v1/media/{id}` with the `u-` prefix stripped, matching Matador's media endpoint. Dashboard server cards display real icons and Matador OAuth sessions show the signed-in user's avatar.
- Updated media normalization tests for the real Matador icon format.
- Bumped version to `0.4.2`.

## [0.4.1] - 2026-12-30

### Fixed

- Legacy `site_config` rows without a `schema_version` now migrate to the English Signal Deck defaults even though serde's container-level default fills the missing field with the current schema version. Stored version detection now reads the raw JSON before deserializing, so legacy content, appearance and Spanish copy are replaced while site name, enabled flag, bot settings and command overrides are preserved.
- Added regression test covering direct legacy deserialization versus `SiteConfig::from_stored`.
- Bumped version to `0.4.1`.

## [0.4.0] - 2026-12-30

### Added

- **Matador OAuth2 sign-in** on `/dashboard` using Authorization Code + PKCE (S256), with `/api/auth/matador/start`, `/api/auth/matador/callback` and `/api/matador/servers`. Sessions are stored in an HttpOnly `aio_session` cookie (bearer tokens remain supported for API clients).
- **Servers view** in the dashboard: lists every server the bot can see, the servers the signed-in Matador account belongs to, which servers already have All In One and one-click invite links for the rest.
- **Roles**: Matador users can view the overview and servers; admins (support server owner/admin, admin of a bot server, first Matador admin to claim access, or password session) can edit configuration. Other Matador accounts are read-only viewers.
- `MATADOR_CLIENT_SECRET` and `MATADOR_REDIRECT_URI` configuration, plus `matador`/`matador_oauth`/`role` fields in auth status and Matador metadata (`icon_url`, `about`, `role`, `matador`) on overview servers.
- Tests for schema migration, PKCE vector, cookie/permission/media parsing and OAuth callback helpers (85 tests total).

### Changed

- **New visual identity — «Signal Deck»**: dark navy/ink surfaces, electric lime, cyan and coral accents, Space Grotesk + JetBrains Mono typography, and custom inline SVG illustrations (orbital signal core, Matador server graph, support beacon and CTA target) across the public site, auth screen and dashboard.
- **English-only copy** across the public site, dashboard, auth screen and default configuration. `SiteConfig` schema version 2 migrates legacy stored configs: existing site name, enabled flag, bot settings and commands are preserved while site/content/appearance are replaced with English Signal Deck defaults, and legacy `#novedades`/`#announcements` references become `#news`.
- Rebuilt the dashboard UI with the same visual language, a new Command Deck auth screen, sidebar user chip, welcome strip and English navigation labels.
- Mobile polish: notice bar wraps instead of truncating, responsive dashboard sidebar and server cards.

### Fixed

- **Custom cursor** now initializes after configuration is applied, so it appears and follows the pointer reliably instead of staying hidden.
- Public assets keep the lowercase `announce` substring out of served HTML, CSS, JS and JSON.
- Bumped version to `0.4.0`.

## [0.3.1] - 2026-12-29

### Fixed

- Renamed the public notice bar identifiers and API fields from `announcement_*` to `notice_*` (legacy keys still accepted when loading stored config), and removed the literal `announce` substring from public assets and default copy so the site loads cleanly behind network filters that throttle that BitTorrent keyword on non-standard ports.
- Updated the default support channel list to use `#novedades` instead of the legacy keyword.
- Bumped version to `0.3.1`.

## [0.3.0] - 2026-12-29

### Added

- **Public website** at `/` on port `28571` (`nl-ams01.altare.global:28571`) following the «Archivo Vivo» editorial design: hero with animated canvas, manifesto, live stats, searchable command archive with category filters and copy-to-clipboard, features, support section, FAQ accordion, changelog timeline, CTA, ticker, marquees, custom cursor, preloader and grain.
- **Configurable dashboard** at `/dashboard`: first-run password setup, login with bearer sessions, live overview, site editor, command manager, support/ticket/maintenance settings, structured content editors (announcement, stats, features, steps, FAQ, changelog), appearance editor with 12-color palette and live preview, password change and audit log.
- **Dynamic bot integration**: settings persisted in SQLite (`settings` and `audit_log` tables) and applied live — maintenance mode, disabled commands, custom command descriptions, support button toggle, ticket toggle and copy, ticket prefix, support server/channel/role IDs, support invite, GitHub URL and public URL.
- Public API (`/api/public/site`, `/api/public/config`, `/api/health`) and authenticated admin API (`/api/admin/config`, `/api/admin/overview`, `/api/admin/defaults`, `/api/admin/audit`, `/api/admin/password`, `/api/admin/commands/sync`).
- Command registration now respects disabled commands and custom descriptions from the dashboard, and saving command changes syncs with Matador automatically.
- Security hardening: salted password hashing, login throttling, 7-day sessions, security headers and a strict Content Security Policy; embedded site/dashboard assets with no external dependencies.
- `--web-only` preview mode for local website/dashboard development without the gateway or command sync.
- New tests for site config validation, settings/audit persistence and password hashing (80 tests total).
- Dockerfile copies `web/` and exposes port `28571`; README and `.env.example` document `DASHBOARD_PORT`, `DASHBOARD_BIND` and `DASHBOARD_PASSWORD`.

### Changed

- Support command and ticket system read their copy, prefix and IDs from the dashboard configuration.
- `/help`, `/about`, `/stats` and command responses reflect enabled commands, custom descriptions and the support button toggle.
- Bumped version to `0.3.0`.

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

[Unreleased]: https://github.com/jersuxsss/all-in-one/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.3.0
[0.2.0]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.2.0
[0.1.1]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.1.1
[0.1.0]: https://github.com/jersuxsss/all-in-one/releases/tag/v0.1.0
