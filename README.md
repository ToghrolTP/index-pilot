# Index Pilot

A PostgreSQL query optimizer and index advisor written in Rust with both a **Web UI** (Qwik + Axum REST API) and a **Terminal UI** (Ratatui).

Index Pilot inspects your PostgreSQL schema, runs safe read-only `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` plans, asks either a local **Ollama** model or an **OpenAI-compatible API** (OpenAI, OpenRouter, Groq, etc.) for `idx_opt_*` index and rewrite suggestions, benchmarks Before vs. After speedups, rolls back optimizer indexes safely, and exports **English (`en`)** or **Persian (`fa`)** Markdown reports.

## Project Structure

```text
crates/core   Shared library (PostgreSQL client, SQL checks, Ollama/OpenAI advisor, validator, report)
crates/api    Simple Axum REST API (/api/v1/*)
crates/tui    Ratatui terminal interface (index-pilot)
web/          Qwik frontend with Ring UI patterns, Gruvbox Dark default, Ring Light/Dark, RTL/LTR
```

## Prerequisites

- **Rust** (Edition 2024)
- **Docker & Docker Compose** (for PostgreSQL 16)
- **Node.js >= 20** and `npm` (for `web/`)
- **Ollama** running locally, or an OpenAI-compatible API key

## Configuration

Copy `.env.example` to `.env` and configure your database and LLM provider:

```bash
cp .env.example .env
```

- `LLM_PROVIDER=auto` tries local Ollama first, then falls back to the OpenAI-compatible endpoint if `OPENAI_API_KEY` is set.
- `LLM_PROVIDER=ollama` uses local Ollama (`OLLAMA_URL`, `OLLAMA_MODEL`).
- `LLM_PROVIDER=openai` uses an online OpenAI-compatible API (`OPENAI_API_URL`, `OPENAI_API_KEY`, `OPENAI_MODEL`).
- If port `5432` is already used on your machine, set `POSTGRES_PORT` and update `DATABASE_URL` in `.env`.

## Running

### Web UI + API

Terminal 1 (PostgreSQL + API on `http://127.0.0.1:8080`):

```bash
docker compose up -d
cargo run -p index-pilot-api
```

Terminal 2 (Web UI on `http://127.0.0.1:5173`):

```bash
cd web
npm install
npm run dev
```

Open `http://127.0.0.1:5173/`. Click **Seed DB** on the first run to populate 230,000 sample e-commerce rows (`customers`, `products`, `orders`, `order_items`).

### Terminal UI (TUI)

```bash
docker compose up -d
cargo run
```

| Key | Action |
|---|---|
| `Tab` / `Shift+Tab` | Switch pane |
| `j` / `k` (or arrows) | Move selection / scroll analysis |
| `Enter` | Load preset or edit SQL |
| `i` / `Esc` | Enter / exit SQL edit mode |
| `r` | Run `EXPLAIN ANALYZE` + AI advisor |
| `a` | Apply `idx_opt_*` indexes and benchmark |
| `d` | Roll back all `idx_opt_*` indexes |
| `s` | Seed 230k demo rows |
| `e` | Export Markdown report (`1`/`e` English, `2`/`f` Persian) |
| `q` / `Ctrl+C` | Quit |

## API Endpoints (`/api/v1`)

- `GET /health` — DB connectivity and LLM provider mode
- `GET /presets` — 5 built-in slow SQL benchmark queries
- `GET /schema` — `public` tables, columns, and indexes
- `POST /seed` — Populate sample dataset
- `POST /analyze` — Run `EXPLAIN ANALYZE` + AI suggestion (`{ sql, lang }`)
- `POST /benchmark` — Apply validated `idx_opt_*` indexes and compare plans
- `POST /rollback` — Drop all `idx_opt_*` indexes in `public`
- `POST /report` — Generate an `en` or `fa` Markdown report

## Safety Checks

- `validate_read_only_sql` strips comments, rejects stacked statements and write/DDL keywords, and requires `SELECT` or `WITH ... SELECT`. PostgreSQL also runs `EXPLAIN ANALYZE` inside `SET TRANSACTION READ ONLY` with a 30s `statement_timeout`, then rolls back.
- `validate_optimizer_index_ddl` only allows a single `CREATE [UNIQUE] INDEX ... idx_opt_* ON [public.]<table> (...)` statement.
- Failed benchmarks clean up newly created `idx_opt_*` indexes, and rollback only drops `idx_opt_*` indexes in `public`.

## Checks & Tests

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd web && npm run check
```

Live PostgreSQL integration tests (requires `docker compose up -d`):

```bash
cargo test -p index-pilot-core --test postgres_integration -- --ignored
cargo test -p index-pilot-api --test postgres_api_integration -- --ignored
```
