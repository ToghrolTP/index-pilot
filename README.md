# Index Pilot

A PostgreSQL query optimizer and index advisor written in Rust with a **Terminal UI** (Ratatui).

Index Pilot inspects your PostgreSQL schema, runs safe read-only `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` plans, asks either a local **Ollama** model or an **OpenAI-compatible API** (OpenAI, OpenRouter, Groq, etc.) for `idx_opt_*` index and rewrite suggestions, benchmarks Before vs. After speedups, rolls back optimizer indexes safely, and exports Markdown reports.

## Project Structure

```text
crates/core   Shared library (PostgreSQL client, SQL checks, Ollama/OpenAI advisor, validator, report)
crates/tui    Ratatui terminal interface (index-pilot)
```

## Prerequisites

- **Rust** (Edition 2024)
- **Docker & Docker Compose** (for PostgreSQL 16)
- **Ollama** running locally, or an OpenAI-compatible API key

## Configuration

Copy `.env.example` to `.env` and configure your database and LLM provider:

```bash
cp .env.example .env
```

- `LLM_PROVIDER=ollama` uses local Ollama (`OLLAMA_URL`, `OLLAMA_MODEL`).
- `LLM_PROVIDER=openai` uses an online OpenAI-compatible API (`OPENAI_API_URL`, `OPENAI_API_KEY`, `OPENAI_MODEL`).
- If port `5432` is already used on your machine, set `POSTGRES_PORT` and update `DATABASE_URL` in `.env`.

## Running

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
| `s` | Seed 230k demo rows (`customers`, `products`, `orders`, `order_items`) |
| `e` | Export Markdown report to `reports/` |
| `q` / `Ctrl+C` | Quit |

## Safety Checks

- `validate_read_only_sql` strips comments, rejects stacked statements and write/DDL keywords, and requires `SELECT` or `WITH ... SELECT`. PostgreSQL also runs `EXPLAIN ANALYZE` inside `SET TRANSACTION READ ONLY` with a 30s `statement_timeout`, then rolls back.
- `validate_optimizer_index_ddl` only allows a single `CREATE [UNIQUE] INDEX ... idx_opt_* ON [public.]<table> (...)` statement.
- Failed benchmarks clean up newly created `idx_opt_*` indexes, and rollback only drops `idx_opt_*` indexes in `public`.

## Checks & Tests

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
