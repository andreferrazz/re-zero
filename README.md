# Re-zero

A task management app based on Mark Forster's Resistance Zero system.

## About

Resistance Zero (Re-zero) is a time management system created by [Mark Forster](http://markforster.squarespace.com/). Instead of traditional prioritization, you always do what feels easy right now. As easy tasks are completed, the tasks that once seemed hard become the "easiest remaining" and resistance drops naturally. Rephrasing resistant tasks into smaller steps further lowers the barrier. Over time, everything gets done.

**Core principles:**

- **Zero resistance** — Read your task list from bottom to top. Dot any task you feel no resistance to doing.
- **Work bottom-up** — Execute dotted tasks starting from the end of the list.
- **Little and often** — You don't need to finish a task in one go. If resistance increases, stop and move on.
- **Re-enter tasks** — If a task wasn't completed, rewrite it at the end of the list.
- **Rephrase resistance** — If a task consistently causes resistance, rephrase it to be smaller.

## Features

- Server-rendered pages that work with JavaScript switched off
- Updates in place, inline editing and keyboard shortcuts when it is on
- Swipe gestures for task actions on touch screens
- Accounts, with tasks kept per user
- Light and dark themes
- English and Brazilian Portuguese
- Installable as an app on mobile and desktop

The app needs a connection and an account: there is no offline mode.

## Tech stack

- **Server:** Rust, [Axum](https://github.com/tokio-rs/axum), [Askama](https://github.com/askama-rs/askama) templates
- **Database:** PostgreSQL through [sqlx](https://github.com/launchbadge/sqlx), with compile-time checked queries
- **Browser:** [htmx](https://htmx.org/), one small script and one hand-written stylesheet; no build step
- **Tests:** Rust tests against a real database, and Playwright for the browser

## Getting started

### Prerequisites

- [Rust](https://www.rust-lang.org/) (the version is pinned in `mise.toml`)
- [Docker](https://www.docker.com/), for the Postgres database
- [Node.js](https://nodejs.org/), only for the browser tests
- [sqlx-cli](https://github.com/launchbadge/sqlx/tree/main/sqlx-cli): `cargo install sqlx-cli`

### Setup

```sh
git clone https://github.com/andreferrazz/re-zero.git
cd re-zero
cp .env.example server/.env
docker compose up -d
cd server
cargo run
```

The app is then at <http://127.0.0.1:8080>. The database tables are created on first start. Open `/signup` to create an account.

`cargo run` has to be started from `server/`, because the static files are read from `server/static`.

## Development commands

Run the first four from `server/`, the last from the repository root.

| Command                               | Description                                              |
| ------------------------------------- | -------------------------------------------------------- |
| `cargo run`                           | Start the server                                         |
| `cargo test`                          | Run the Rust tests (needs the database running)          |
| `cargo clippy --all-targets`          | Lint                                                     |
| `cargo sqlx prepare -- --all-targets` | Refresh `.sqlx/` after adding or changing a query        |
| `npm run test:e2e`                    | Run the browser tests (Playwright) against a test server |

The browser tests need `npm ci` and `npx playwright install chromium` once.

## Deployment

`server/Dockerfile` builds the app and `server/compose.yml` runs it together with its database. Set `POSTGRES_PASSWORD` in the environment, and `ALLOW_SIGNUP=true` only until your account exists.
