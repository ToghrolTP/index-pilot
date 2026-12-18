# Index Pilot

AI-Assisted PostgreSQL Query Optimizer & Index Advisor built as a Rust workspace with a **Material 3 Web UI** (Qwik + `@material/web`) and a **Ratatui Terminal UI (TUI)**.

Index Pilot introspects your PostgreSQL schema, executes safe read-only `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` plans, queries a local Ollama model or an OpenAI-compatible cloud LLM (OpenAI, OpenRouter, Groq, DeepSeek) for `idx_opt_*` index and query rewrite recommendations, benchmarks Before vs. After execution speedups in place, rolls back optimizer indexes cleanly, and exports English (`en`) or Persian (`fa`) Markdown reports.

## Architecture

```text
+-------------------------------------------------------------------+
|                        Frontend Consumers                         |
|  - crates/tui : Ratatui + Crossterm TUI (index-pilot)             |
|  - crates/api : Axum 0.8 REST API (/api/v1/*)                     |
|  - web/       : Qwik CSR SPA (Material 3, HCT Dynamic Color, RTL) |
+---------------------------------+---------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|               crates/core (index-pilot-core library)              |
|  - db.rs        : PgPool, schema introspection, COPY 230k seeder, |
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
|      PostgreSQL 16+       |           |  Ollama / OpenAI-Compat   |
|  EXPLAIN, ANALYZE, DDL    |           |  Local or Cloud Advisor   |
+---------------------------+           +---------------------------+
```

`crates/core` has zero TUI or HTTP dependencies so both the TUI and REST API consume the exact same optimization engine.

---

## Prerequisites

- **Rust toolchain** (Edition 2024, `cargo` & `rustc`)
- **Docker & Docker Compose** (for the local PostgreSQL database container)
- **Node.js >= 20** and `npm` (for the Material 3 Web UI)
- **An LLM Provider** (choose at least one):
  - Local [Ollama](https://ollama.com/) (`qwen2.5-coder:7b` by default), **or**
  - Any OpenAI-compatible cloud API key (OpenAI, OpenRouter, Groq, DeepSeek, etc.)

---

## Configuration (`.env`)

1. Copy the example environment file:

```bash
cp .env.example .env
```

2. Edit `.env` to match your PostgreSQL and LLM setup.

### Option A: Local Ollama (Default)

```dotenv
DATABASE_URL=postgres://postgres:postgres@localhost:5432/index_pilot
LLM_PROVIDER=ollama
OLLAMA_URL=http://localhost:11434
OLLAMA_MODEL=qwen2.5-coder:7b
LLM_TIMEOUT_SECS=90
API_HOST=127.0.0.1
API_PORT=8080
CORS_ORIGINS=http://localhost:5173,http://127.0.0.1:5173
```

### Option B: Cloud OpenAI-Compatible Provider (e.g., OpenRouter / OpenAI)

```dotenv
DATABASE_URL=postgres://postgres:postgres@localhost:5432/index_pilot
LLM_PROVIDER=openai
OPENAI_API_URL=https://openrouter.ai/api/v1
OPENAI_API_KEY=your-api-key-here
OPENAI_MODEL=nvidia/nemotron-3-ultra-550b-a55b:free
LLM_TIMEOUT_SECS=120
API_HOST=127.0.0.1
API_PORT=8080
CORS_ORIGINS=http://localhost:5173,http://127.0.0.1:5173
```

### Routing & Docker Overrides

- `LLM_PROVIDER=auto` tries local Ollama (`/api/generate` in JSON mode) first and falls back to the OpenAI-compatible `/chat/completions` endpoint when `OPENAI_API_KEY` is set.
- `LLM_PROVIDER=ollama` uses Ollama only; `LLM_PROVIDER=openai` (or `cloud`) routes directly to the OpenAI-compatible endpoint.
- If port `5432` is already occupied on your machine or you want to use a different PostgreSQL image, add these optional overrides to `.env` (read automatically by `docker-compose.yml`):

```dotenv
POSTGRES_IMAGE=postgres:16-alpine
POSTGRES_PORT=5433
DATABASE_URL=postgres://postgres:postgres@localhost:5433/index_pilot
```

---

## How to Run

### Mode 1: Web UI + REST API (Recommended)

Open two terminals from the repository root:

**Terminal 1 - Start PostgreSQL and the Axum REST API (`http://127.0.0.1:8080`):**

```bash
docker compose up -d
cargo run -p index-pilot-api
```

**Terminal 2 - Install web dependencies and start the Material 3 Web UI (`http://127.0.0.1:5173`):**

```bash
cd web
npm install
npm run dev
```

Open **[http://127.0.0.1:5173/](http://127.0.0.1:5173/)** in your browser. The Vite dev server proxies `/api/*` requests directly to `http://127.0.0.1:8080`.

### Mode 2: Terminal UI (TUI)

If you prefer working entirely in the terminal:

```bash
docker compose up -d
cargo run
```

---

## How to Use the Web UI

1. **Verify Connections:** Check the **PostgreSQL** status chip and **LLM** badge in the Top App Bar. Click the PostgreSQL chip anytime to refresh database health and table metadata.
2. **Seed Sample Data (First Run):** Click **Seed DB** (`داده نمونه`) in the Top App Bar. This populates 230,000 realistic e-commerce rows (`customers`: 25k, `products`: 5k, `orders`: 80k, `order_items`: 120k) using PostgreSQL `COPY FROM STDIN` in a few seconds.
3. **Inspect Schema & Pick a Query:**
   - Use the **Presets** tab in the Supporting Pane (or Navigation Rail / bottom Navigation Bar on smaller screens) to load one of the 5 slow benchmark queries into the SQL Editor, or type any custom read-only `SELECT` query.
   - Switch to the **Schema** tab to inspect tables, row estimates, columns (`PK`), and active indexes.
   - Inside the SQL Editor, press `Tab` to indent and `Ctrl+Enter` (`Cmd+Enter` on macOS) as a shortcut to run analysis.
4. **Analyze Query:** Click **Analyze Query** (`تحلیل کوئری`) or press the floating **Play FAB**. Index Pilot runs `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` inside a read-only transaction and asks the AI advisor for a bottleneck diagnosis, `CREATE INDEX idx_opt_*` DDL statements, and optional SQL rewrites.
5. **Apply & Benchmark:** Click **Apply & Benchmark** (`اعمال و بنچمارک`). Index Pilot validates every `idx_opt_*` DDL statement, creates the indexes, runs `ANALYZE`, re-executes the query, and renders:
   - Before vs. After **Execution Speedup**, **Execution Time Drop**, **Planner Cost Drop**, and **Disk Read Reduction** KPI cards
   - Full comparison table (`Execution Time`, `Planning Time`, `Total Cost`, `Shared Hit/Read Blocks`, `Actual Rows`, and `Scan Types` such as `Seq Scan` -> `Index Only Scan`)
   - Visual linear comparison bars and collapsible raw `EXPLAIN (FORMAT JSON)` output
6. **Export Markdown Report:** Click **Export Markdown** (`گزارش Markdown`) to open the preview dialog, copy the report to clipboard, or download it as a `.md` file in your currently selected language (`fa` or `en`).
7. **Rollback Indexes:** Click **Rollback** (`حذف ایندکس‌ها`) in the Top App Bar (which shows a badge with the count of active `idx_opt_*` indexes) to safely drop all optimizer-created indexes before testing another query.
8. **Customize Material 3 Theme & Language:**
   - Click the **Palette icon** to open the **Material 3 Dynamic Color Studio** and adjust the HCT Seed Color (6 presets or custom hex picker), Polarity (`System` / `Light` / `Dark`), Dynamic Scheme Variant (`Tonal Spot`, `Expressive`, `Vibrant`, `Fidelity`, `Neutral`, `Monochrome`), and Accessibility Contrast (`Standard AA`, `Medium`, `High AAA`).
   - Use the **`فارسی | EN`** segmented button in the Top App Bar to switch between Persian (RTL) and English (LTR) at any time.

---

## How to Use the TUI

Once `cargo run` launches:

1. Press `s` to seed the 230,000-row e-commerce dataset.
2. Select one of the 5 slow preset queries (`j`/`k` + `Enter`) or edit custom SQL (`i` for Insert mode, `Esc` for Normal mode).
3. Press `r` to run `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` and fetch AI index recommendations.
4. Press `a` to apply validated `idx_opt_*` indexes, run `ANALYZE`, and benchmark Before vs. After metrics.
5. Press `d` to roll back all `idx_opt_*` indexes, or `e` to export a Markdown report to `reports/index-pilot-YYYYMMDD-HHMMSS-{en|fa}.md`.

### TUI Keybindings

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

---

## REST API Reference (`/api/v1`)

| Method | Endpoint | Purpose |
|---|---|---|
| `GET` | `/api/v1/health` | Check PostgreSQL connectivity and configured LLM provider status |
| `GET` | `/api/v1/presets` | List built-in slow SQL benchmark presets |
| `GET` | `/api/v1/schema` | Introspect `public` schema tables, estimated rows, columns, and indexes |
| `POST` | `/api/v1/seed` | Seed the 230,000-row e-commerce demo dataset |
| `POST` | `/api/v1/analyze` | Run read-only `EXPLAIN ANALYZE` + AI diagnosis (`{ sql, lang }`) |
| `POST` | `/api/v1/benchmark` | Apply validated `idx_opt_*` indexes and measure Before vs. After speedup |
| `POST` | `/api/v1/rollback` | Drop all `idx_opt_*` optimizer indexes in the `public` schema |
| `POST` | `/api/v1/report` | Render a localized English or Persian Markdown optimization report |

---

## Safety Guardrails

- **Read-Only `EXPLAIN` Execution:** `validate_read_only_sql` lexes SQL to strip comments, reject stacked statements (`;`), enforce `SELECT` / `WITH ... SELECT`, and block mutating keywords (`INSERT`, `UPDATE`, `DELETE`, `DROP`, `ALTER`, `TRUNCATE`, `CREATE`, `GRANT`, `REVOKE`, `COPY`, `CALL`, `DO`, `VACUUM`, `MERGE`, `LOCK`, `SET`, `REINDEX`, `CLUSTER`, `REFRESH`, `INTO`). `DbClient::explain_analyze` executes inside `BEGIN TRANSACTION READ ONLY` with `SET LOCAL statement_timeout = '30000'` and always issues `ROLLBACK`.
- **Strict `idx_opt_*` DDL Validation:** `validate_optimizer_index_ddl` rejects SQL comments and multi-statement inputs, permitting only a single `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] idx_opt_<name> ON [ONLY] [public.]<table> (<columns...>)` statement where the normalized index name matches `idx_opt_[a-z0-9_]+`.
- **Partial-Failure Cleanup & Scoped Rollback:** If applying multiple suggested indexes fails mid-way, `Validator::apply_and_benchmark` drops any newly created `idx_opt_*` indexes that did not pre-exist. `Validator::rollback_optimizer_indexes` / `DbClient::drop_optimizer_index` only inspects and drops `idx_opt_*` indexes in the `public` schema, never touching application or primary-key indexes.

---

## Testing & Quality Checks

Run all Rust unit tests (no Docker or LLM server required):

```bash
cargo test --workspace
```

Run live PostgreSQL integration tests (seeds 230k rows, verifies `Seq Scan` -> index speedup, API endpoints, and `idx_opt_*` rollback):

```bash
docker compose up -d --wait
cargo test -p index-pilot-core --test postgres_integration -- --ignored --nocapture
cargo test -p index-pilot-api --test postgres_api_integration -- --ignored --nocapture
docker compose down
```

Formatting, lint, and Web UI verification (`tsc --noEmit`, `vitest run`, `vite build`):

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cd web && npm run check
```

---

## Troubleshooting

- **Port `5432` already in use:** Set `POSTGRES_PORT=5433` and update `DATABASE_URL=postgres://postgres:postgres@localhost:5433/index_pilot` in `.env`, then run `docker compose up -d`.
- **Blank page or CORS error in the Web UI:** Open `http://127.0.0.1:5173/` (matching `web/vite.config.ts`), ensure `cargo run -p index-pilot-api` is running on `127.0.0.1:8080`, and verify `CORS_ORIGINS` in `.env` includes `http://127.0.0.1:5173`.
- **LLM request timed out:** Free/large cloud models or local CPU-bound Ollama models may take longer than 60s. Increase `LLM_TIMEOUT_SECS=120` in `.env` and restart `index-pilot-api`.
