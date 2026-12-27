# Security Policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | ✅ |

## Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities.

Use GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Click **Report a vulnerability**.
3. Describe the issue, the affected version or commit, steps to reproduce and the potential impact.

If private reporting is not available, contact the maintainer, Iker (jersuxs), through GitHub. Reports are reviewed on a best-effort basis, usually within 72 hours. Please give the maintainer a reasonable amount of time to fix the issue before disclosing it publicly.

## Secrets and sensitive data

- `.env` contains `MATADOR_TOKEN` and `MATADOR_CLIENT_SECRET`. It is git-ignored and must never be committed, pasted into issues or shared in screenshots.
- `data/` contains the SQLite database (`allinone.db`), which stores polls, reminders, to-dos, notes, game sessions, leaderboards and user IDs. It is runtime state and is git-ignored.
- `data/events.jsonl` (only when `MATADOR_DEBUG_EVENTS=1`) and `data/feedback.jsonl` may contain user content. Treat them as private.
- The bot only needs `MATADOR_TOKEN` at runtime. `MATADOR_CLIENT_SECRET` is not used by the bot itself; keep it private anyway.
- If a token or client secret is ever exposed, reset it immediately in the Matador developer portal and review the bot's recent activity.

## Deployment checklist

- Keep `.env` readable only by the bot user (`chmod 600 .env`).
- Run the bot as an unprivileged user when possible.
- Back up `data/allinone.db` if you care about polls, reminders, notes and leaderboards.
- Keep dependencies up to date; Dependabot is configured for Cargo and GitHub Actions.
- Do not expose the bot's data directory or logs publicly.

## Scope

In scope:

- Bot token handling and authentication flows.
- The REST API client, gateway connection and interaction handling.
- SQLite storage and data isolation between users and servers.
- Image generation and file uploads.
- Vulnerable dependencies used by the project.

Out of scope:

- Vulnerabilities in the Matador platform itself (report them to the Matador team).
- Social engineering, spam or denial-of-service attacks against third-party APIs.
- Issues that require access to a server or account you do not own.
