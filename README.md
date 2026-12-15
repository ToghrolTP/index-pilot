# Index Pilot

AI-Assisted PostgreSQL Query Optimizer & Index Advisor built as a Rust workspace with a Gruvbox-themed Ratatui TUI.

Index Pilot introspects your PostgreSQL schema, runs safe read-only `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` plans, asks a local Ollama model (with automatic OpenAI-compatible cloud fallback) for `idx_opt_*` index and query recommendations, benchmarks Before vs. After execution speedups in-place, rolls back optimizer indexes cleanly, and exports English or Persian (`fa`) Markdown reports.

## Architecture (Phase 1 & Phase 2)

```text
+-------------------------------------------------------------------+
|                        Frontend Consumers                         |
|  Phase 1: crates/tui (index-pilot Ratatui + Crossterm TUI)        |
|  Phase 2: crates/api (Axum 0.8 REST) + web/ (Qwik RTL UI)         |
+---------------------------------+---------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|               crates/core (index-pilot-core library)              |
|  - db.rs        : PgPool, schema introspection, COPY 230k seeder  |
|                   read-only EXPLAIN ANALYZE + SQL lexer/sanitizer |
|  - ai.rs        : AiAdvisor (Ollama /api/generate -> OpenAI)      |
|  - validator.rs : idx_opt_* DDL guard, Before/After benchmark,    |
|                   and safe public-schema rollback                 |
|  - report.rs    : English & Persian (fa) Markdown report renderer |
+---------------------------------+---------------------------------+
                                  |
              +-------------------+-------------------+
              v                                       v
+---------------------------+           +---------------------------+
|      PostgreSQL 16        |           |  Ollama / OpenAI-Compat   |
|  EXPLAIN, ANALYZE, DDL    |           |  Local or Cloud Advisor   |
+---------------------------+           +---------------------------+
```

`crates/core` has zero TUI dependencies so Phase 2 (HTTP API / Web UI) can consume the exact same core library directly.

## Quickstart

### Prerequisites

- Rust toolchain (Edition 2024)
- Docker & Docker Compose (for local PostgreSQL 16)
- Local [Ollama](https://ollama.com/) (`qwen2.5-coder:7b` by default) and/or an OpenAI-compatible API key
- Node.js >= 20 and `npm` (optional, for the Phase 2 Web UI)

### Setup & Run

```bash
cp .env.example .env
docker compose up -d
cargo run
```

Once inside the TUI:
1. Press `s` to seed the 230,000-row e-commerce dataset (`customers`: 25k, `products`: 5k, `orders`: 80k, `order_items`: 120k) via PostgreSQL `COPY FROM STDIN`.
2. Pick one of the 5 preset slow queries (`j`/`k` + `Enter`) or edit custom SQL (`i` to enter Insert mode, `Esc` to exit).
3. Press `r` to run `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` and fetch AI index recommendations.
4. Press `a` to validate and create the suggested `idx_opt_*` indexes, run `ANALYZE`, and benchmark Before vs. After metrics.
5. Press `d` to roll back all `idx_opt_*` indexes, or `e` to export a Markdown report (`reports/index-pilot-YYYYMMDD-HHMMSS-{en|fa}.md`).

### Web UI & REST API (Phase 2)

```bash
# Terminal 1: PostgreSQL + Axum REST API (http://127.0.0.1:8080)
docker compose up -d
cargo run -p index-pilot-api

# Terminal 2: Qwik RTL Web UI (http://localhost:5173)
cd web
npm install
npm run dev
```

## TUI Keybindings

| Key | Action |
|---|---|
| `Tab` / `Shift+Tab` | Cycle focus across panes (Presets, Tables, SQL Editor, AI Analysis, Metrics) |
| `j` / `k` (or `Up` / `Down`) | Navigate Presets / Tables lists or scroll AI Analysis |
| `Enter` | Load selected preset into SQL Editor (in Presets pane) or enter Insert mode (in SQL Editor) |
| `i` / `Esc` | Enter SQL Editor Insert mode / return to Normal mode |
| `r` | Run read-only `EXPLAIN ANALYZE` + AI Index Advisor |
| `a` | Apply validated `idx_opt_*` indexes, `ANALYZE`, and run Before vs. After benchmark |
| `d` | Drop (`rollback`) all `idx_opt_*` optimizer indexes in `public` schema |
| `s` | Seed 230,000-row e-commerce demo dataset (`customers`, `products`, `orders`, `order_items`) |
| `e` | Open Markdown report export modal (`1`/`e` English, `2`/`f` Persian/Fa, `Esc` cancel) |
| `q` / `Ctrl+C` | Quit |

## Configuration (`.env`)

`CoreConfig::from_env` reads `.env` and environment variables using the keys defined in `.env.example`:

```dotenv
# PostgreSQL connection string (matches docker-compose.yml)
DATABASE_URL=postgres://postgres:postgres@localhost:5432/index_pilot

# LLM provider routing: auto (Ollama first -> OpenAI-compatible fallback) | ollama | openai
LLM_PROVIDER=auto

# Local/remote Ollama settings
OLLAMA_URL=http://localhost:11434
OLLAMA_MODEL=qwen2.5-coder:7b

# OpenAI-compatible cloud fallback (OpenAI, OpenRouter, Groq, DeepSeek, etc.)
OPENAI_API_URL=https://api.openai.com/v1
OPENAI_API_KEY=
OPENAI_MODEL=gpt-4o-mini

# HTTP timeout for LLM requests in seconds
LLM_TIMEOUT_SECS=60

# HTTP API server settings (crates/api)
API_HOST=127.0.0.1
API_PORT=8080
CORS_ORIGINS=http://localhost:5173
```

- `LLM_PROVIDER=auto` tries local Ollama (`/api/generate` in JSON mode) first and falls back to the OpenAI-compatible `/chat/completions` endpoint if `OPENAI_API_KEY` is configured.
- `LLM_PROVIDER=ollama` forces Ollama only; `LLM_PROVIDER=openai` (or `cloud`) routes directly to the OpenAI-compatible endpoint.

## Safety Guardrails

- **Read-Only `EXPLAIN` Execution:** `validate_read_only_sql` lexes SQL to strip comments, reject stacked statements (`;`), enforce `SELECT` / `WITH ... SELECT`, and block mutating keywords (`INSERT`, `UPDATE`, `DELETE`, `DROP`, `ALTER`, `TRUNCATE`, `CREATE`, `GRANT`, `REVOKE`, `COPY`, `CALL`, `DO`, `VACUUM`, `MERGE`, `LOCK`, `SET`, `REINDEX`, `CLUSTER`, `REFRESH`, `INTO`). `DbClient::explain_analyze` then executes inside `BEGIN TRANSACTION READ ONLY` with `SET LOCAL statement_timeout = '30000'` and always issues `ROLLBACK`.
- **Strict `idx_opt_*` DDL Validation:** `validate_optimizer_index_ddl` rejects SQL comments and multi-statement inputs, and permits only a single `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] idx_opt_<name> ON [ONLY] [public.]<table> (<columns...>)` statement where the normalized index name matches `idx_opt_[a-z0-9_]+`.
- **Partial-Failure Cleanup & Scoped Rollback:** If applying multiple suggested indexes fails mid-way, `Validator::apply_and_benchmark` drops any newly created `idx_opt_*` indexes that did not pre-exist. `Validator::rollback_optimizer_indexes` / `DbClient::drop_optimizer_index` only inspects and drops `idx_opt_*` indexes in the `public` schema, never touching application or primary-key indexes.

## Testing & Quality Checks

Run all unit tests (no Docker or LLM server required):

```bash
cargo test --workspace
```

Run the end-to-end integration test against live Docker PostgreSQL 16 (seeds 230k rows, verifies `Seq Scan` -> index speedup, and verifies `idx_opt_*` rollback):

```bash
docker compose up -d --wait
cargo test -p index-pilot-core --test postgres_integration -- --ignored --nocapture
docker compose down
```

Formatting, lint, and Web UI checks:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cd web && npm run check
```
