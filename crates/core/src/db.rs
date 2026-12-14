use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use chrono::{Duration as ChronoDuration, Utc};
use fake::Fake;
use fake::faker::company::en::Buzzword;
use fake::faker::name::en::Name;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};

use crate::error::CoreError;
use crate::models::{ColumnInfo, IndexInfo, PlanMetrics, SchemaContext, SeedStats, TableSchema};

const FORBIDDEN_KEYWORDS: &[&str] = &[
    "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "TRUNCATE", "CREATE", "GRANT", "REVOKE", "COPY",
    "CALL", "DO", "VACUUM", "MERGE", "LOCK", "SET", "REINDEX", "CLUSTER", "REFRESH", "INTO",
];

/// PostgreSQL database client encapsulating introspection, read-only EXPLAIN, DDL, and seeding.
#[derive(Debug, Clone)]
pub struct DbClient {
    pool: PgPool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WordKind {
    None,
    Ident,
    Number,
}

fn flush_word(current_word: &mut String, word_kind: &mut WordKind, words: &mut Vec<String>) {
    if !current_word.is_empty() {
        words.push(std::mem::take(current_word));
    }
    *word_kind = WordKind::None;
}

fn consume_doubled_quote(
    chars: &[char],
    start: usize,
    quote: char,
    normalized: &mut String,
) -> Result<usize, CoreError> {
    normalized.push(quote);
    let mut i = start + 1;
    while i < chars.len() {
        let ch = chars[i];
        normalized.push(ch);
        if ch == quote {
            if i + 1 < chars.len() && chars[i + 1] == quote {
                normalized.push(quote);
                i += 2;
                continue;
            }
            return Ok(i + 1);
        }
        i += 1;
    }
    Err(CoreError::UnsafeQuery(
        "unterminated quoted literal".to_string(),
    ))
}

fn consume_escape_string(
    chars: &[char],
    start: usize,
    normalized: &mut String,
) -> Result<usize, CoreError> {
    normalized.push(chars[start]);
    normalized.push('\'');
    let mut i = start + 2;
    while i < chars.len() {
        let ch = chars[i];
        normalized.push(ch);
        if ch == '\\' {
            i += 1;
            if i >= chars.len() {
                break;
            }
            normalized.push(chars[i]);
            i += 1;
            continue;
        }
        if ch == '\'' {
            if i + 1 < chars.len() && chars[i + 1] == '\'' {
                normalized.push('\'');
                i += 2;
                continue;
            }
            return Ok(i + 1);
        }
        i += 1;
    }
    Err(CoreError::UnsafeQuery(
        "unterminated quoted literal".to_string(),
    ))
}

fn is_pg_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || !ch.is_ascii()
}

fn is_pg_ident_cont(ch: char) -> bool {
    is_pg_ident_start(ch) || ch.is_ascii_digit() || ch == '$'
}

fn is_pg_dollar_tag_cont(ch: char) -> bool {
    is_pg_ident_start(ch) || ch.is_ascii_digit()
}

fn parse_dollar_delimiter_end(chars: &[char], start: usize) -> Option<usize> {
    if chars.get(start) != Some(&'$') {
        return None;
    }
    let next = *chars.get(start + 1)?;
    if next == '$' {
        return Some(start + 2);
    }
    if !is_pg_ident_start(next) {
        return None;
    }
    let mut j = start + 2;
    while j < chars.len() {
        let ch = chars[j];
        if ch == '$' {
            return Some(j + 1);
        }
        if !is_pg_dollar_tag_cont(ch) {
            return None;
        }
        j += 1;
    }
    None
}

fn is_pg_digits(s: &str, radix: u32) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.first() == Some(&b'_') || bytes.last() == Some(&b'_') {
        return false;
    }
    let mut prev_underscore = false;
    for &b in bytes {
        if b == b'_' {
            if prev_underscore {
                return false;
            }
            prev_underscore = true;
        } else {
            if !(b as char).is_digit(radix) {
                return false;
            }
            prev_underscore = false;
        }
    }
    true
}

fn is_pg_numeric_token(word: &str) -> bool {
    if let Some(rest) = word.strip_prefix("0X") {
        return is_pg_digits(rest, 16);
    }
    if let Some(rest) = word.strip_prefix("0O") {
        return is_pg_digits(rest, 8);
    }
    if let Some(rest) = word.strip_prefix("0B") {
        return is_pg_digits(rest, 2);
    }
    if let Some((mantissa, exp)) = word.split_once('E') {
        return is_pg_digits(mantissa, 10) && is_pg_digits(exp, 10);
    }
    is_pg_digits(word, 10)
}

fn consume_dollar_quoted(
    chars: &[char],
    start: usize,
    tag_end: usize,
    normalized: &mut String,
) -> Result<usize, CoreError> {
    let tag = &chars[start..tag_end];
    for &c in tag {
        normalized.push(c);
    }
    let mut j = tag_end;
    while j + tag.len() <= chars.len() {
        if &chars[j..j + tag.len()] == tag {
            for &c in tag {
                normalized.push(c);
            }
            return Ok(j + tag.len());
        }
        normalized.push(chars[j]);
        j += 1;
    }
    Err(CoreError::UnsafeQuery(
        "unterminated dollar-quoted literal".to_string(),
    ))
}

/// Single-pass PostgreSQL lexer that strips comments, validates quote/comment balance,
/// rejects stacked statements, and extracts unquoted bare SQL word tokens.
fn lex_read_only_sql(sql: &str) -> Result<(String, Vec<String>), CoreError> {
    let chars: Vec<char> = sql.chars().collect();
    let mut normalized = String::with_capacity(sql.len());
    let mut words = Vec::new();
    let mut current_word = String::new();
    let mut word_kind = WordKind::None;
    let mut saw_semicolon = false;
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        // Line comment: `-- ...`
        if ch == '-' && i + 1 < chars.len() && chars[i + 1] == '-' {
            flush_word(&mut current_word, &mut word_kind, &mut words);
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            normalized.push(' ');
            continue;
        }

        // Nested block comment: `/* /* ... */ */`
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            flush_word(&mut current_word, &mut word_kind, &mut words);
            i += 2;
            let mut depth = 1usize;
            while i < chars.len() && depth > 0 {
                if i + 1 < chars.len() && chars[i] == '/' && chars[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if depth > 0 {
                return Err(CoreError::UnsafeQuery(
                    "unterminated block comment".to_string(),
                ));
            }
            normalized.push(' ');
            continue;
        }

        if ch.is_whitespace() {
            flush_word(&mut current_word, &mut word_kind, &mut words);
            normalized.push(ch);
            i += 1;
            continue;
        }

        if saw_semicolon {
            return Err(CoreError::UnsafeQuery(
                "multiple SQL statements are not allowed".to_string(),
            ));
        }

        let can_start_prefixed_literal = word_kind == WordKind::None
            || (word_kind == WordKind::Number && is_pg_numeric_token(&current_word));

        // PostgreSQL escape string literal: `E'...'` / `e'...'`
        if can_start_prefixed_literal
            && (ch == 'E' || ch == 'e')
            && i + 1 < chars.len()
            && chars[i + 1] == '\''
        {
            flush_word(&mut current_word, &mut word_kind, &mut words);
            i = consume_escape_string(&chars, i, &mut normalized)?;
            continue;
        }

        // PostgreSQL dollar-quoted string literal: `$tag$...$tag$`
        if can_start_prefixed_literal
            && ch == '$'
            && let Some(tag_end) = parse_dollar_delimiter_end(&chars, i)
        {
            flush_word(&mut current_word, &mut word_kind, &mut words);
            i = consume_dollar_quoted(&chars, i, tag_end, &mut normalized)?;
            continue;
        }

        match ch {
            '\'' | '"' => {
                flush_word(&mut current_word, &mut word_kind, &mut words);
                i = consume_doubled_quote(&chars, i, ch, &mut normalized)?;
            }
            ';' => {
                flush_word(&mut current_word, &mut word_kind, &mut words);
                saw_semicolon = true;
                i += 1;
            }
            c if word_kind == WordKind::Ident && is_pg_ident_cont(c) => {
                current_word.push(c.to_ascii_uppercase());
                normalized.push(ch);
                i += 1;
            }
            c if word_kind == WordKind::Number && (c.is_ascii_alphanumeric() || c == '_') => {
                current_word.push(c.to_ascii_uppercase());
                normalized.push(ch);
                i += 1;
            }
            c if word_kind == WordKind::None && is_pg_ident_start(c) => {
                word_kind = WordKind::Ident;
                current_word.push(c.to_ascii_uppercase());
                normalized.push(ch);
                i += 1;
            }
            c if word_kind == WordKind::None && c.is_ascii_digit() => {
                word_kind = WordKind::Number;
                current_word.push(c);
                normalized.push(ch);
                i += 1;
            }
            _ => {
                flush_word(&mut current_word, &mut word_kind, &mut words);
                normalized.push(ch);
                i += 1;
            }
        }
    }

    flush_word(&mut current_word, &mut word_kind, &mut words);
    Ok((normalized.trim().to_string(), words))
}

/// Validate that `sql` is a single read-only SELECT (or WITH ... SELECT) statement.
/// Returns the normalized SQL with comments stripped and any single trailing semicolon removed.
pub fn validate_read_only_sql(sql: &str) -> Result<String, CoreError> {
    let (normalized, words) = lex_read_only_sql(sql)?;

    if normalized.is_empty() {
        return Err(CoreError::UnsafeQuery("empty SQL query".to_string()));
    }

    let Some(first) = words.first() else {
        return Err(CoreError::UnsafeQuery("empty SQL query".to_string()));
    };

    if first != "SELECT" && first != "WITH" {
        return Err(CoreError::UnsafeQuery(format!(
            "only SELECT / WITH read-only queries are permitted (got '{first}')"
        )));
    }

    if !words.iter().any(|w| w == "SELECT") {
        return Err(CoreError::UnsafeQuery(
            "CTE query must contain a SELECT statement".to_string(),
        ));
    }

    for word in &words {
        if FORBIDDEN_KEYWORDS.contains(&word.as_str()) {
            return Err(CoreError::UnsafeQuery(format!(
                "forbidden keyword '{word}' in read-only analyzer"
            )));
        }
    }

    Ok(normalized)
}

fn collect_scan_types(node: &Value, scans: &mut Vec<String>) {
    if let Some(node_type) = node.get("Node Type").and_then(Value::as_str)
        && node_type.contains("Scan")
        && !scans.iter().any(|existing| existing == node_type)
    {
        scans.push(node_type.to_string());
    }
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            collect_scan_types(child, scans);
        }
    }
}

/// Parse the JSON array returned by `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)`.
pub fn parse_explain_json(value: &Value) -> Result<PlanMetrics, CoreError> {
    let root_entry = value
        .as_array()
        .and_then(|arr| arr.first())
        .ok_or_else(|| {
            CoreError::QueryExecution("EXPLAIN JSON did not return a top-level array".to_string())
        })?;

    let plan = root_entry.get("Plan").ok_or_else(|| {
        CoreError::QueryExecution("EXPLAIN JSON entry missing 'Plan' object".to_string())
    })?;
    if !plan.is_object() {
        return Err(CoreError::QueryExecution(
            "EXPLAIN JSON 'Plan' entry is not an object".to_string(),
        ));
    }

    let execution_time_ms = root_entry
        .get("Execution Time")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let planning_time_ms = root_entry
        .get("Planning Time")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let total_cost = plan
        .get("Total Cost")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let startup_cost = plan
        .get("Startup Cost")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let actual_rows = plan
        .get("Actual Rows")
        .and_then(|v| {
            v.as_u64().or_else(|| {
                v.as_f64()
                    .filter(|f| f.is_finite() && *f >= 0.0)
                    .map(|f| f.round() as u64)
            })
        })
        .unwrap_or(0);
    let shared_hit_blocks = plan
        .get("Shared Hit Blocks")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let shared_read_blocks = plan
        .get("Shared Read Blocks")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let mut scan_types = Vec::new();
    collect_scan_types(plan, &mut scan_types);

    Ok(PlanMetrics {
        execution_time_ms,
        planning_time_ms,
        total_cost,
        startup_cost,
        actual_rows,
        shared_hit_blocks,
        shared_read_blocks,
        scan_types,
        raw_plan: value.clone(),
    })
}

/// Escape text for PostgreSQL `COPY ... FROM STDIN` default text format.
pub fn escape_copy_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

pub(crate) const MAX_PG_IDENT_BYTES: usize = 63;

pub(crate) fn is_valid_idx_opt_name(name: &str) -> bool {
    name.starts_with("idx_opt_")
        && name.len() > "idx_opt_".len()
        && name.len() <= MAX_PG_IDENT_BYTES
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_valid_pg_ident(ident: &str) -> bool {
    !ident.is_empty() && ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

async fn copy_table_rows<F>(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    copy_sql: &str,
    total_rows: u64,
    chunk_rows: usize,
    mut write_row: F,
) -> Result<(), CoreError>
where
    F: FnMut(u64, &mut String),
{
    let mut copy = tx.copy_in_raw(copy_sql).await?;
    let mut buf = String::with_capacity(512 * 1024);
    for id in 1..=total_rows {
        write_row(id, &mut buf);
        if (id as usize).is_multiple_of(chunk_rows) {
            copy.send(buf.as_bytes()).await?;
            buf.clear();
        }
    }
    if !buf.is_empty() {
        copy.send(buf.as_bytes()).await?;
    }
    copy.finish().await?;
    Ok(())
}

impl DbClient {
    /// Wrap an existing `PgPool`.
    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }
    /// Connect to PostgreSQL using `database_url`.
    pub async fn connect(database_url: &str) -> Result<Self, CoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await?;
        Ok(Self { pool })
    }

    /// Lazily configure a PostgreSQL connection pool without immediate network I/O.
    pub fn connect_lazy(database_url: &str) -> Result<Self, CoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(10))
            .connect_lazy(database_url)?;
        Ok(Self { pool })
    }

    /// Borrow the underlying `PgPool`.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Verify connectivity with a lightweight `SELECT 1`.
    pub async fn health_check(&self) -> Result<(), CoreError> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    /// Extract public tables, columns, existing indexes, and estimated row counts.
    pub async fn extract_schema(&self) -> Result<SchemaContext, CoreError> {
        let table_rows = sqlx::query(
            r#"
            SELECT c.relname AS table_name, GREATEST(c.reltuples::bigint, 0) AS estimated_rows
            FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public'
              AND c.relkind = 'r'
            ORDER BY c.relname
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut tables_map: BTreeMap<String, TableSchema> = BTreeMap::new();
        for row in table_rows {
            let name: String = row.try_get("table_name")?;
            let estimated_rows: i64 = row.try_get("estimated_rows")?;
            tables_map.insert(
                name.clone(),
                TableSchema {
                    name,
                    estimated_rows,
                    columns: Vec::new(),
                    indexes: Vec::new(),
                },
            );
        }

        let pk_rows = sqlx::query(
            r#"
            SELECT tc.table_name, kcu.column_name
            FROM information_schema.table_constraints tc
            JOIN information_schema.key_column_usage kcu
              ON tc.constraint_name = kcu.constraint_name
             AND tc.constraint_schema = kcu.constraint_schema
             AND tc.table_schema = kcu.table_schema
             AND tc.table_name = kcu.table_name
            WHERE tc.table_schema = 'public'
              AND tc.constraint_type = 'PRIMARY KEY'
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut pk_set: BTreeSet<(String, String)> = BTreeSet::new();
        for row in pk_rows {
            let table_name: String = row.try_get("table_name")?;
            let column_name: String = row.try_get("column_name")?;
            pk_set.insert((table_name, column_name));
        }

        let col_rows = sqlx::query(
            r#"
            SELECT table_name, column_name, data_type, is_nullable
            FROM information_schema.columns
            WHERE table_schema = 'public'
            ORDER BY table_name, ordinal_position
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        for row in col_rows {
            let table_name: String = row.try_get("table_name")?;
            let column_name: String = row.try_get("column_name")?;
            let data_type: String = row.try_get("data_type")?;
            let is_nullable_str: String = row.try_get("is_nullable")?;
            if let Some(table) = tables_map.get_mut(&table_name) {
                let is_primary_key = pk_set.contains(&(table_name.clone(), column_name.clone()));
                table.columns.push(ColumnInfo {
                    name: column_name,
                    data_type,
                    is_nullable: is_nullable_str.eq_ignore_ascii_case("YES"),
                    is_primary_key,
                });
            }
        }

        let idx_rows = sqlx::query(
            r#"
            SELECT tablename, indexname, indexdef
            FROM pg_indexes
            WHERE schemaname = 'public'
            ORDER BY tablename, indexname
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        for row in idx_rows {
            let table_name: String = row.try_get("tablename")?;
            let index_name: String = row.try_get("indexname")?;
            let definition: String = row.try_get("indexdef")?;
            let is_optimizer_managed = index_name.starts_with("idx_opt_");
            if let Some(table) = tables_map.get_mut(&table_name) {
                table.indexes.push(IndexInfo {
                    table_name,
                    index_name,
                    definition,
                    is_optimizer_managed,
                });
            }
        }

        Ok(SchemaContext {
            tables: tables_map.into_values().collect(),
        })
    }

    /// Execute `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` inside a rolled-back READ ONLY transaction.
    pub async fn explain_analyze(&self, sql: &str) -> Result<PlanMetrics, CoreError> {
        let sanitized = validate_read_only_sql(sql)?;
        let mut tx = self.pool.begin().await?;

        let result = async {
            sqlx::query("SET TRANSACTION READ ONLY")
                .execute(&mut *tx)
                .await?;
            sqlx::query("SET LOCAL statement_timeout = '30000'")
                .execute(&mut *tx)
                .await?;
            let explain_sql = format!("EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON) {sanitized}");
            let row = sqlx::query(&explain_sql).fetch_one(&mut *tx).await?;
            let json_plan: Value = row.try_get(0)?;
            parse_explain_json(&json_plan)
        }
        .await;

        let _ = tx.rollback().await;
        result
    }

    /// Execute a validated DDL statement (callers must validate via `validator::validate_optimizer_index_ddl`).
    pub async fn execute_ddl(&self, ddl: &str) -> Result<(), CoreError> {
        sqlx::query(ddl).execute(&self.pool).await?;
        Ok(())
    }

    /// Run `ANALYZE` on a list of validated public table names so the planner sees fresh index stats.
    pub async fn analyze_tables(&self, tables: &[String]) -> Result<(), CoreError> {
        let mut seen = BTreeSet::new();
        for table in tables {
            if !is_valid_pg_ident(table) {
                return Err(CoreError::InvalidIndexDdl(format!(
                    "invalid table identifier for ANALYZE: '{table}'"
                )));
            }
            if !seen.insert(table.as_str()) {
                continue;
            }
            let sql = format!("ANALYZE \"public\".\"{table}\"");
            sqlx::query(&sql).execute(&self.pool).await?;
        }
        Ok(())
    }

    /// List all optimizer-managed (`idx_opt_*`) indexes in the `public` schema.
    pub async fn list_optimizer_indexes(&self) -> Result<Vec<String>, CoreError> {
        let rows = sqlx::query(
            r#"
            SELECT indexname
            FROM pg_indexes
            WHERE schemaname = 'public'
              AND starts_with(indexname, 'idx_opt_')
            ORDER BY indexname
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut names = Vec::with_capacity(rows.len());
        for row in rows {
            names.push(row.try_get::<String, _>("indexname")?);
        }
        Ok(names)
    }

    /// Safely drop a single `idx_opt_*` index in `public` schema.
    pub async fn drop_optimizer_index(&self, index_name: &str) -> Result<(), CoreError> {
        if !is_valid_idx_opt_name(index_name) {
            return Err(CoreError::InvalidIndexDdl(format!(
                "refusing to drop non-optimizer or invalid index '{index_name}'"
            )));
        }
        let sql = format!("DROP INDEX IF EXISTS \"public\".\"{index_name}\"");
        sqlx::query(&sql).execute(&self.pool).await?;
        Ok(())
    }

    /// Reset and populate a 230,000-row e-commerce dataset using PostgreSQL `COPY FROM STDIN`.
    pub async fn seed_ecommerce_data(&self) -> Result<SeedStats, CoreError> {
        const CUSTOMERS: u64 = 25_000;
        const PRODUCTS: u64 = 5_000;
        const ORDERS: u64 = 80_000;
        const ORDER_ITEMS: u64 = 120_000;
        const CHUNK_ROWS: usize = 5_000;

        let started = Instant::now();
        let mut tx = self.pool.begin().await?;

        let ddl_statements = [
            "DROP TABLE IF EXISTS order_items CASCADE",
            "DROP TABLE IF EXISTS orders CASCADE",
            "DROP TABLE IF EXISTS products CASCADE",
            "DROP TABLE IF EXISTS customers CASCADE",
            r#"CREATE TABLE customers (
                id INT PRIMARY KEY,
                email TEXT NOT NULL,
                full_name TEXT NOT NULL,
                country TEXT NOT NULL,
                tier TEXT NOT NULL,
                created_at TIMESTAMPTZ NOT NULL
            )"#,
            r#"CREATE TABLE products (
                id INT PRIMARY KEY,
                sku TEXT NOT NULL,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                price_cents INT NOT NULL,
                stock INT NOT NULL,
                created_at TIMESTAMPTZ NOT NULL
            )"#,
            r#"CREATE TABLE orders (
                id INT PRIMARY KEY,
                customer_id INT NOT NULL,
                status TEXT NOT NULL,
                total_cents INT NOT NULL,
                region TEXT NOT NULL,
                created_at TIMESTAMPTZ NOT NULL
            )"#,
            r#"CREATE TABLE order_items (
                id INT PRIMARY KEY,
                order_id INT NOT NULL,
                product_id INT NOT NULL,
                quantity INT NOT NULL,
                unit_price_cents INT NOT NULL
            )"#,
        ];

        for stmt in ddl_statements {
            sqlx::query(stmt).execute(&mut *tx).await?;
        }

        let mut rng = StdRng::seed_from_u64(2026_1214);
        let now = Utc::now();
        let countries = ["US", "DE", "GB", "CA", "FR", "NL", "JP", "AU", "IR", "SE"];
        let tiers = ["free", "free", "free", "pro", "pro", "enterprise"];
        let categories = [
            "Electronics",
            "Home",
            "Books",
            "Apparel",
            "Sports",
            "Industrial",
            "Gaming",
            "Audio",
        ];
        let statuses = [
            "pending",
            "paid",
            "paid",
            "shipped",
            "shipped",
            "cancelled",
            "refunded",
        ];
        let regions = [
            "us-east",
            "us-west",
            "eu-west",
            "eu-central",
            "ap-south",
            "me-central",
        ];

        // 1. Seed customers (25,000)
        copy_table_rows(
            &mut tx,
            "COPY customers (id, email, full_name, country, tier, created_at) FROM STDIN",
            CUSTOMERS,
            CHUNK_ROWS,
            |id, buf| {
                let raw_name: String = Name().fake_with_rng(&mut rng);
                let full_name = escape_copy_text(&raw_name);
                let email = format!("customer{id}@example.com");
                let country = countries[rng.random_range(0..countries.len())];
                let tier = tiers[rng.random_range(0..tiers.len())];
                let days_ago = rng.random_range(0..730_i64);
                let created_at = (now - ChronoDuration::days(days_ago)).to_rfc3339();
                let _ = writeln!(
                    buf,
                    "{id}\t{email}\t{full_name}\t{country}\t{tier}\t{created_at}"
                );
            },
        )
        .await?;

        // 2. Seed products (5,000)
        copy_table_rows(
            &mut tx,
            "COPY products (id, sku, name, category, price_cents, stock, created_at) FROM STDIN",
            PRODUCTS,
            CHUNK_ROWS,
            |id, buf| {
                let buzz: String = Buzzword().fake_with_rng(&mut rng);
                let name = escape_copy_text(&format!("{buzz} Item #{id}"));
                let sku = format!("SKU-{id:06}");
                let category = categories[rng.random_range(0..categories.len())];
                let price_cents = rng.random_range(500..65_000_i32);
                let stock = rng.random_range(0..500_i32);
                let days_ago = rng.random_range(0..730_i64);
                let created_at = (now - ChronoDuration::days(days_ago)).to_rfc3339();
                let _ = writeln!(
                    buf,
                    "{id}\t{sku}\t{name}\t{category}\t{price_cents}\t{stock}\t{created_at}"
                );
            },
        )
        .await?;

        // 3. Seed orders (80,000)
        copy_table_rows(
            &mut tx,
            "COPY orders (id, customer_id, status, total_cents, region, created_at) FROM STDIN",
            ORDERS,
            CHUNK_ROWS,
            |id, buf| {
                let customer_id = rng.random_range(1..=CUSTOMERS);
                let status = statuses[rng.random_range(0..statuses.len())];
                let total_cents = rng.random_range(1_000..250_000_i32);
                let region = regions[rng.random_range(0..regions.len())];
                let minutes_ago = rng.random_range(0..(365 * 24 * 60_i64));
                let created_at = (now - ChronoDuration::minutes(minutes_ago)).to_rfc3339();
                let _ = writeln!(
                    buf,
                    "{id}\t{customer_id}\t{status}\t{total_cents}\t{region}\t{created_at}"
                );
            },
        )
        .await?;

        // 4. Seed order_items (120,000)
        copy_table_rows(
            &mut tx,
            "COPY order_items (id, order_id, product_id, quantity, unit_price_cents) FROM STDIN",
            ORDER_ITEMS,
            CHUNK_ROWS,
            |id, buf| {
                let order_id = rng.random_range(1..=ORDERS);
                let product_id = rng.random_range(1..=PRODUCTS);
                let quantity = rng.random_range(1..=6_i32);
                let unit_price_cents = rng.random_range(500..65_000_i32);
                let _ = writeln!(
                    buf,
                    "{id}\t{order_id}\t{product_id}\t{quantity}\t{unit_price_cents}"
                );
            },
        )
        .await?;

        sqlx::query("ANALYZE customers, products, orders, order_items")
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        Ok(SeedStats {
            customers: CUSTOMERS,
            products: PRODUCTS,
            orders: ORDERS,
            order_items: ORDER_ITEMS,
            total_rows: CUSTOMERS + PRODUCTS + ORDERS + ORDER_ITEMS,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validate_read_only_sql_should_accept_select_and_cte_with_comments() {
        let sql = "
            -- leading comment
            /* multi-line
               comment */
            WITH recent AS (
                SELECT id, customer_id FROM orders WHERE status = 'paid'
            )
            SELECT * FROM recent LIMIT 10;
        ";
        let sanitized = validate_read_only_sql(sql).expect("valid CTE select");
        assert!(!sanitized.ends_with(';'));
        assert!(sanitized.starts_with("WITH"));
    }

    #[test]
    fn validate_read_only_sql_should_allow_keywords_inside_string_literals() {
        let sql = "SELECT * FROM orders WHERE status = 'delete drop update; insert'";
        let sanitized = validate_read_only_sql(sql).expect("keywords in quotes are safe");
        assert_eq!(sanitized, sql);
    }

    #[test]
    fn validate_read_only_sql_should_reject_dml_ddl_and_stacked_queries() {
        let bad_cases = [
            "",
            "   -- only comment",
            "DELETE FROM orders",
            "UPDATE orders SET status = 'paid'",
            "INSERT INTO customers VALUES (1)",
            "DROP TABLE orders",
            "CREATE INDEX idx_x ON orders (status)",
            "SELECT 1; DROP TABLE orders",
            "WITH d AS (DELETE FROM orders RETURNING *) SELECT * FROM d",
            "SELECT * INTO temp_orders FROM orders",
        ];
        for bad in bad_cases {
            assert!(
                matches!(validate_read_only_sql(bad), Err(CoreError::UnsafeQuery(_))),
                "expected UnsafeQuery for: {bad}"
            );
        }
    }

    #[test]
    fn validate_read_only_sql_should_reject_pg_lexer_desync_bypasses() {
        let bypass_cases = [
            "SELECT E'\\''; DROP TABLE orders; --'",
            "SELECT e'\\\\'; DROP TABLE orders; --",
            "SELECT $$'$$; DROP TABLE orders; -- '",
            "SELECT $tag$'drop'$tag$; DROP TABLE orders; --",
            "SELECT $é$';$é$; DROP TABLE orders; --'",
            "SELECT 1$x$';$x$; DROP TABLE orders; --'",
            "SELECT 1_000$x$';$x$; DROP TABLE orders; --'",
            "SELECT 1e5$x$';$x$; DROP TABLE orders; --'",
            "SELECT 0x1a$x$';$x$; DROP TABLE orders; --'",
            "SELECT 1E'\\''; DROP TABLE orders; --'",
            "SELECT col$1$x$; DROP TABLE orders; -- $x$",
            r#"SELECT col$1E'\'; DROP TABLE orders; -- '"#,
            "SELECT é$x$; DROP TABLE orders; -- $x$",
            r#"SELECT éE'\'; DROP TABLE orders; -- '"#,
            "SELECT /* /* */ ' */ 1 INTO temp_orders -- '",
            "SELECT /* /* */ 1",
            "SELECT $$unterminated",
            "SELECT E'unterminated\\",
        ];
        for bad in bypass_cases {
            assert!(
                matches!(validate_read_only_sql(bad), Err(CoreError::UnsafeQuery(_))),
                "expected UnsafeQuery for bypass: {bad}"
            );
        }
    }

    #[test]
    fn validate_read_only_sql_should_allow_safe_pg_escape_dollar_and_nested_comments() {
        let safe_cases = [
            r#"SELECT E'hello\'world' AS msg"#,
            r#"SELECT e'back\\slash' AS msg"#,
            "SELECT $$hello;world; DROP TABLE orders$$ AS msg",
            "SELECT $tag$semi;colon$tag$ AS msg",
            "SELECT $é$hello;world$é$ AS msg",
            "SELECT 1$x$hello;world$x$ AS msg",
            "SELECT /* outer /* inner */ still comment */ 1 AS n; -- trailing comment",
            "SELECT $1 FROM orders WHERE status = 'paid'",
            "SELECT col$1, col$x$ FROM orders WHERE status = 'paid'",
        ];
        for safe in safe_cases {
            let sanitized =
                validate_read_only_sql(safe).unwrap_or_else(|e| panic!("failed {safe}: {e}"));
            assert!(sanitized.starts_with("SELECT"));
        }
    }

    #[test]
    fn parse_explain_json_should_extract_root_buffers_and_distinct_scans() {
        let fixture = json!([
            {
                "Plan": {
                    "Node Type": "Limit",
                    "Startup Cost": 1200.50,
                    "Total Cost": 1850.75,
                    "Actual Rows": 50,
                    "Shared Hit Blocks": 310,
                    "Shared Read Blocks": 920,
                    "Plans": [
                        {
                            "Node Type": "Hash Join",
                            "Shared Hit Blocks": 300,
                            "Shared Read Blocks": 900,
                            "Plans": [
                                {
                                    "Node Type": "Seq Scan",
                                    "Relation Name": "orders",
                                    "Shared Hit Blocks": 200,
                                    "Shared Read Blocks": 700
                                },
                                {
                                    "Node Type": "Hash",
                                    "Plans": [
                                        {
                                            "Node Type": "Index Scan",
                                            "Relation Name": "customers"
                                        },
                                        {
                                            "Node Type": "Seq Scan",
                                            "Relation Name": "order_items"
                                        }
                                    ]
                                }
                            ]
                        }
                    ]
                },
                "Planning Time": 0.42,
                "Execution Time": 84.65
            }
        ]);

        let metrics = parse_explain_json(&fixture).expect("parse explain json");
        assert!((metrics.execution_time_ms - 84.65).abs() < 1e-6);
        assert!((metrics.planning_time_ms - 0.42).abs() < 1e-6);
        assert!((metrics.total_cost - 1850.75).abs() < 1e-6);
        assert!((metrics.startup_cost - 1200.50).abs() < 1e-6);
        assert_eq!(metrics.actual_rows, 50);
        // Root buffers are cumulative in Postgres EXPLAIN JSON — must NOT double-count children.
        assert_eq!(metrics.shared_hit_blocks, 310);
        assert_eq!(metrics.shared_read_blocks, 920);
        assert_eq!(metrics.scan_types, vec!["Seq Scan", "Index Scan"]);
    }

    #[test]
    fn escape_copy_text_should_escape_backslash_tab_and_newlines() {
        assert_eq!(escape_copy_text("a\\b\tc\nd\re"), "a\\\\b\\tc\\nd\\re");
    }

    #[test]
    fn parse_explain_json_should_reject_non_object_plan_and_accept_float_rows() {
        assert!(matches!(
            parse_explain_json(&json!([{"Plan": null}])),
            Err(CoreError::QueryExecution(_))
        ));
        let metrics = parse_explain_json(&json!([{
            "Plan": {
                "Node Type": "Seq Scan",
                "Actual Rows": 50.0,
                "Total Cost": 12.5
            },
            "Execution Time": 1.25
        }]))
        .expect("float actual rows");
        assert_eq!(metrics.actual_rows, 50);
    }

    #[test]
    fn is_valid_idx_opt_name_should_enforce_prefix_charset_and_63_byte_limit() {
        let exact_63 = format!("idx_opt_{}", "a".repeat(63 - "idx_opt_".len()));
        assert_eq!(exact_63.len(), 63);
        assert!(is_valid_idx_opt_name(&exact_63));

        let too_long_64 = format!("idx_opt_{}", "a".repeat(64 - "idx_opt_".len()));
        assert!(!is_valid_idx_opt_name(&too_long_64));
        assert!(!is_valid_idx_opt_name("idx_opt_"));
        assert!(!is_valid_idx_opt_name("idx_opt_UPPER"));
    }

    #[tokio::test]
    async fn analyze_tables_and_drop_optimizer_index_should_reject_invalid_identifiers_before_network()
     {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/index_pilot")
            .expect("lazy pool");
        let db = DbClient::from_pool(pool);

        assert!(matches!(
            db.analyze_tables(&["bad;table".to_string()]).await,
            Err(CoreError::InvalidIndexDdl(_))
        ));
        for bad in ["idx_opt_", "idx_opt_UPPER", "regular_idx"] {
            assert!(matches!(
                db.drop_optimizer_index(bad).await,
                Err(CoreError::InvalidIndexDdl(_))
            ));
        }
    }

    #[tokio::test]
    async fn connect_lazy_should_accept_valid_url_without_network_and_reject_invalid_url() {
        let db = DbClient::connect_lazy("postgres://postgres:postgres@127.0.0.1:1/index_pilot")
            .expect("syntactically valid postgres URL must construct lazy pool");
        assert_eq!(db.pool().options().get_max_connections(), 5);

        let err = DbClient::connect_lazy("not-a-valid-url")
            .expect_err("malformed URL must fail synchronously");
        assert!(matches!(err, CoreError::Database(_)));
    }
}
