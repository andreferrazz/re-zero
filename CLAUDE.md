# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

Run everything from the repository root (the Rust app reads `static/` and `.env` from there):

- `cargo run` — Start the server on `127.0.0.1:8080`
- `cargo test` — Rust tests; each `#[sqlx::test]` gets its own temporary database, so Postgres must be running
- `cargo clippy --all-targets` — Lint
- `cargo fmt` — Format
- `cargo sqlx prepare -- --all-targets` — Refresh `.sqlx/` after adding or changing any query; commit the result
- `docker compose up -d` — Start the local Postgres
- `npm run test:e2e` — E2E tests (Playwright, tests in `tests/e2e/`) against the Rust server, started on port 8091 with its own `rezero_e2e` database; needs the Postgres container running and `sqlx-cli` installed

## Architecture

A server-rendered Rust app: Axum, Askama templates, PostgreSQL through sqlx. There is no frontend build step. The browser gets HTML, one stylesheet (`static/app.css`), htmx and one script (`static/app.js`).

### Layout

- `src/main.rs` — configuration, database pool, router, startup migrations
- `src/auth.rs` — password hashing (Argon2id), sessions, the `CurrentUser` extractor
- `src/tasks.rs` — the task model and every query on it
- `src/routes/` — handlers: `account.rs` (login, signup, logout), `tasks.rs` (the task page and its actions), `pages.rs` (how-it-works, offline page, language choice, service worker)
- `src/i18n.rs` — the `Translations` struct, its two constants, and the `Ui` extractor (language and theme)
- `src/linkify.rs` — turns `[text](https://…)` in a task into a link, escaping everything else
- `src/security.rs` — rejects cross-site POSTs
- `src/http_tests.rs` — tests that drive the whole router
- `templates/` — Askama templates; files starting with `_` are partials
- `migrations/` — SQL migrations, run at startup; never edit one that has been applied
- `tests/e2e/` — Playwright tests
- `docker-compose.yml` — the local Postgres; `compose.prod.yml` and `Dockerfile` are production
- `.sqlx/` — saved query metadata, so the app builds without a database (used by the Docker build)

### Request flow

```
Browser → Router (main.rs) → handler (routes/) → queries (tasks.rs, auth.rs) → Postgres
                                   ↓
                         Askama template → HTML
```

Every task action is a plain form POST that answers with a redirect to `/`, so the app works with JavaScript off. With htmx, the same redirect is followed in the background and `/` answers with only the lists partial (`templates/_lists.html`) when the `HX-Request` header is present.

### Auth

Accounts live in Postgres. A session is a random token in an HttpOnly, SameSite=Lax cookie; only its SHA-256 hash is stored. Signup exists only when `ALLOW_SIGNUP=true`. Every task query is filtered by `user_id`.

### Task model

Statuses: `active`, `dotted`, `completed`, `deleted` (a Postgres enum). Allowed status changes are enforced in the `where` clause of each update. Re-entering a task completes it and inserts a child with `parent_id` set, in one transaction. Lists are ordered by `created_at`, newest first.

### Logs

`tracing`, set up in `init_logging` in `src/main.rs`. `RUST_LOG` picks the level (default `info`) and `LOG_FORMAT=json` switches to JSON, which production uses.

Every request runs inside a `request` span (`request_span` in `src/main.rs`) carrying `request_id`, `method`, `route`, `path`, `user_id`, `status` and `latency_ms`. The line printed when that span closes is the one log line per request. Query functions and password hashing have their own spans at `debug` level.

Never log passwords, session tokens, cookies, usernames or task text; a user is identified by id only. `#[tracing::instrument]` records every argument by default, so always write it with `skip_all` and add back only safe fields. Two tests in `src/http_tests.rs` capture the log output and fail if any of these appear.

### Languages and theme

Every user-visible string is a field of `Translations` in `src/i18n.rs`; add new strings there, in both languages. Page templates take a `ui: Ui` field and read strings as `ui.t.<name>`.

## Code style

- Rust: `cargo fmt` and a clean `cargo clippy --all-targets`
- JavaScript, CSS and tests: tabs, single quotes, no trailing commas (Prettier config in the root)
- Templates: formatted by djlint (`--profile=jinja --indent=2`), one block tag per line
- No Tailwind and no CSS framework: plain CSS with custom properties
- The only use of Askama's `|safe` filter is the output of `linkify`; keep it that way
