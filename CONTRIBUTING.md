# Contributing to All In One

Thanks for taking the time to improve All In One! Whether you are reporting a bug, suggesting a command, fixing a typo or sending code, your help is welcome.

By participating in this project you agree to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Ways to contribute

- **Report a bug** using the [bug report form](.github/ISSUE_TEMPLATE/bug_report.yml). Include the command, what you expected, what happened and any relevant logs (without tokens or private data).
- **Suggest a feature or command** using the [feature request form](.github/ISSUE_TEMPLATE/feature_request.yml).
- **Improve the documentation** — README, command examples, deployment notes, translations.
- **Send a pull request** for a bug fix, a new command, a test or a refactor.

## Development setup

### Prerequisites

- [Rust](https://rustup.rs) 1.94 or newer (the project uses the 2024 edition).
- A Matador app with a bot token for manual testing. You can create one in the Matador developer portal.

### Run locally

```bash
git clone <your-fork-url>
cd all-in-one
cp .env.example .env
# Edit .env and set MATADOR_TOKEN (and optionally MATADOR_CLIENT_ID)
cargo run --release
```

The bot authenticates, opens `data/allinone.db`, registers its commands and connects to the gateway. Use the invite link from the README to add your test app to a server.

> Do not run two instances with the same bot token at the same time — both will answer interactions and send duplicate messages.

### Useful commands

```bash
cargo fmt --all -- --check          # formatting
cargo clippy --all-targets -- -D warnings  # lints
cargo test                          # test suite
cargo run -- --make-logo            # regenerate assets/logo.png
cargo run -- --make-samples         # render sample images to .scratch/samples/
```

## Before opening a pull request

1. Run the full check suite:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
2. Add or update tests when you change pure logic (calculators, parsers, game rules, database round-trips).
3. Update `README.md` if you add or change a command, and add a note to `CHANGELOG.md` under `Unreleased`.
4. Make sure no secrets, `.env` files, database files or logs are included in the diff.

## Project conventions

- **Commands** live in `src/commands/<name>.rs`. Each module exposes a `spec()` and a `handler(ctx: Ctx)`.
- **Registration**: add `pub mod <name>;` and `<name>::spec()` to `src/commands/mod.rs`. Components (buttons, menus, forms) are routed in `dispatch_component` / `dispatch_form`.
- **UI**: build cards, buttons and menus with the helpers in `src/ui.rs` so colours, footers and layouts stay consistent.
- **Images**: drawing helpers and renderers live in `src/image.rs`. Fonts are embedded from `assets/fonts/` (Noto Sans, OFL).
- **Persistence**: schema and queries live in `src/db.rs`; data models live in `src/store.rs`.
- **User-facing copy**: keep bot messages friendly and non-technical. Do not mention the implementation stack (Rust, SQLite, WebSocket, etc.) in messages the bot sends to users; technical details belong in the README and developer docs.
- **Errors**: return clear, actionable messages to users and log technical details with `tracing`.
- **Secrets**: never hard-code tokens, client secrets or webhook URLs. Read configuration from environment variables.

## Adding a command

1. Create `src/commands/mycommand.rs` with a `spec()` and a `handler(ctx: Ctx)`.
2. Register it in `src/commands/mod.rs` (`pub mod mycommand;` and `mycommand::spec()`).
3. If it has buttons, menus or forms, add a prefix arm to `dispatch_component` or `dispatch_form`.
4. Add a row to the command table in `README.md`.
5. Run `cargo test` and try the command against a test server.

## Commit and pull request guidelines

- Keep pull requests focused on one change; split unrelated refactors into separate PRs.
- Write clear commit messages in the imperative mood (`add /weather refresh button`, `fix poll percentage rounding`).
- Describe **what** changed and **why** in the PR template, and link the related issue when there is one.
- Include screenshots or sample images for visual changes (profile cards, wanted posters, new embeds).
- Be responsive to review comments; maintainers may ask for tests or small adjustments before merging.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE), the same license as the project.
