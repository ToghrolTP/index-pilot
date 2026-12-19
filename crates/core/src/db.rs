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

pub(crate) const MAX_PG_IDENT_BYTES: usize = 63;

/// PostgreSQL client for schema reading, safe EXPLAIN ANALYZE, index DDL, and demo seeding.
#[derive(Debug, Clone)]
pub struct DbClient {
    pool: PgPool,
}

/// Strip SQL comments and collect unquoted uppercase words while rejecting multiple statements.
fn strip_comments_and_extract_words(sql: &str) -> Result<(String, Vec<String>), CoreError> {
    let chars: Vec<char> = sql.chars().collect();
    let mut cleaned = String::with_capacity(sql.len());
    let mut words = Vec::new();
    let mut word = String::new();
    let mut saw_semicolon = false;
    let mut i = 0;

    let flush = |w: &mut String, out: &mut Vec<String>| {
        if !w.is_empty() {
            out.push(std::mem::take(w));
        }
    };

    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();

        // Line comment: -- ...
        if ch == '-' && next == Some('-') {
            flush(&mut word, &mut words);
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            cleaned.push(' ');
            continue;
        }

        // Block comment: /* ... */
        if ch == '/' && next == Some('*') {
            flush(&mut word, &mut words);
            i += 2;
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err(CoreError::UnsafeQuery("unterminated block comment".into()));
            }
            cleaned.push(' ');
            continue;
        }

        if ch.is_whitespace() {
            flush(&mut word, &mut words);
            cleaned.push(ch);
            i += 1;
            continue;
        }

        if saw_semicolon {
            return Err(CoreError::UnsafeQuery(
                "multiple SQL statements are not allowed".into(),
            ));
        }

        // Single- or double-quoted strings/identifiers (handling doubled quotes '' / "").
        if ch == '\'' || ch == '"' {
            flush(&mut word, &mut words);
            let quote = ch;
            cleaned.push(quote);
            i += 1;
            let mut closed = false;
            while i < chars.len() {
                let qch = chars[i];
                cleaned.push(qch);
                i += 1;
                if qch == quote {
                    if chars.get(i) == Some(&quote) {
                        cleaned.push(quote);
                        i += 1;
                    } else {
                        closed = true;
                        break;
                    }
                }
            }
            if !closed {
                return Err(CoreError::UnsafeQuery("unterminated quote".into()));
            }
            continue;
        }

        if ch == ';' {
            flush(&mut word, &mut words);
            saw_semicolon = true;
            i += 1;
            continue;
        }

        if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch.to_ascii_uppercase());
        } else {
            flush(&mut word, &mut words);
        }
        cleaned.push(ch);
        i += 1;
    }

    flush(&mut word, &mut words);
    Ok((cleaned.trim().to_string(), words))
}

/// Ensure `sql` is a single read-only `SELECT` or `WITH ... SELECT` statement.
/// PostgreSQL also runs it inside `SET TRANSACTION READ ONLY` with a timeout.
pub fn validate_read_only_sql(sql: &str) -> Result<String, CoreError> {
    let (cleaned, words) = strip_comments_and_extract_words(sql)?;
    let Some(first) = words.first() else {
        return Err(CoreError::UnsafeQuery("empty SQL query".into()));
    };

    if first != "SELECT" && first != "WITH" {
        return Err(CoreError::UnsafeQuery(format!(
            "only SELECT / WITH queries are allowed (got '{first}')"
        )));
    }
    if !words.iter().any(|w| w == "SELECT") {
        return Err(CoreError::UnsafeQuery(
            "CTE query must include SELECT".into(),
        ));
    }
    if let Some(bad) = words
        .iter()
        .find(|w| FORBIDDEN_KEYWORDS.contains(&w.as_str()))
    {
        return Err(CoreError::UnsafeQuery(format!(
            "forbidden keyword '{bad}' in read-only query"
        )));
    }

    Ok(cleaned)
}

fn collect_scan_types(node: &Value, scans: &mut Vec<String>) {
    if let Some(kind) = node.get("Node Type").and_then(Value::as_str)
        && kind.contains("Scan")
        && !scans.iter().any(|s| s == kind)
    {
        scans.push(kind.to_string());
    }
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            collect_scan_types(child, scans);
        }
    }
}

/// Parse the JSON array returned by `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)`.
pub fn parse_explain_json(value: &Value) -> Result<PlanMetrics, CoreError> {
    let root = value
        .as_array()
        .and_then(|arr| arr.first())
        .ok_or_else(|| CoreError::QueryExecution("EXPLAIN JSON is not an array".into()))?;
    let plan = root
        .get("Plan")
        .filter(|p| p.is_object())
        .ok_or_else(|| CoreError::QueryExecution("EXPLAIN JSON missing 'Plan' object".into()))?;

    let mut scan_types = Vec::new();
    collect_scan_types(plan, &mut scan_types);

    Ok(PlanMetrics {
        execution_time_ms: root
            .get("Execution Time")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        planning_time_ms: root
            .get("Planning Time")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        total_cost: plan
            .get("Total Cost")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        startup_cost: plan
            .get("Startup Cost")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        actual_rows: plan
            .get("Actual Rows")
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_f64().map(|f| f.max(0.0).round() as u64))
            })
            .unwrap_or(0),
        shared_hit_blocks: plan
            .get("Shared Hit Blocks")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        shared_read_blocks: plan
            .get("Shared Read Blocks")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        scan_types,
        raw_plan: value.clone(),
    })
}

/// Escape text fields for PostgreSQL `COPY ... FROM STDIN`.
pub fn escape_copy_text(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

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
    mut write_row: F,
) -> Result<(), CoreError>
where
    F: FnMut(u64, &mut String),
{
    let mut copy = tx.copy_in_raw(copy_sql).await?;
    let mut buf = String::with_capacity(256 * 1024);
    for id in 1..=total_rows {
        write_row(id, &mut buf);
        if id.is_multiple_of(5_000) {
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
    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn connect(database_url: &str) -> Result<Self, CoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await?;
        Ok(Self { pool })
    }

    pub fn connect_lazy(database_url: &str) -> Result<Self, CoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(10))
            .connect_lazy(database_url)?;
        Ok(Self { pool })
    }

    pub async fn health_check(&self) -> Result<(), CoreError> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    /// Read public tables, columns, primary keys, and indexes from PostgreSQL metadata.
    pub async fn extract_schema(&self) -> Result<SchemaContext, CoreError> {
        let table_rows = sqlx::query(
            "SELECT c.relname AS table_name, GREATEST(c.reltuples::bigint, 0) AS estimated_rows
             FROM pg_class c
             JOIN pg_namespace n ON n.oid = c.relnamespace
             WHERE n.nspname = 'public' AND c.relkind = 'r'
             ORDER BY c.relname",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut tables: BTreeMap<String, TableSchema> = BTreeMap::new();
        for row in table_rows {
            let name: String = row.try_get("table_name")?;
            let estimated_rows: i64 = row.try_get("estimated_rows")?;
            tables.insert(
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
            "SELECT tc.table_name, kcu.column_name
             FROM information_schema.table_constraints tc
             JOIN information_schema.key_column_usage kcu
               ON tc.constraint_name = kcu.constraint_name
              AND tc.constraint_schema = kcu.constraint_schema
              AND tc.table_name = kcu.table_name
             WHERE tc.table_schema = 'public' AND tc.constraint_type = 'PRIMARY KEY'",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut pks = BTreeSet::new();
        for row in pk_rows {
            pks.insert((
                row.try_get::<String, _>("table_name")?,
                row.try_get::<String, _>("column_name")?,
            ));
        }

        let col_rows = sqlx::query(
            "SELECT table_name, column_name, data_type, is_nullable
             FROM information_schema.columns
             WHERE table_schema = 'public'
             ORDER BY table_name, ordinal_position",
        )
        .fetch_all(&self.pool)
        .await?;

        for row in col_rows {
            let table_name: String = row.try_get("table_name")?;
            let name: String = row.try_get("column_name")?;
            let data_type: String = row.try_get("data_type")?;
            let nullable: String = row.try_get("is_nullable")?;
            if let Some(table) = tables.get_mut(&table_name) {
                let is_primary_key = pks.contains(&(table_name, name.clone()));
                table.columns.push(ColumnInfo {
                    name,
                    data_type,
                    is_nullable: nullable.eq_ignore_ascii_case("YES"),
                    is_primary_key,
                });
            }
        }

        let idx_rows = sqlx::query(
            "SELECT tablename, indexname, indexdef
             FROM pg_indexes
             WHERE schemaname = 'public'
             ORDER BY tablename, indexname",
        )
        .fetch_all(&self.pool)
        .await?;

        for row in idx_rows {
            let table_name: String = row.try_get("tablename")?;
            let index_name: String = row.try_get("indexname")?;
            let definition: String = row.try_get("indexdef")?;
            let is_optimizer_managed = index_name.starts_with("idx_opt_");
            if let Some(table) = tables.get_mut(&table_name) {
                table.indexes.push(IndexInfo {
                    table_name,
                    index_name,
                    definition,
                    is_optimizer_managed,
                });
            }
        }

        Ok(SchemaContext {
            tables: tables.into_values().collect(),
        })
    }

    /// Run `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)` in a read-only transaction and roll it back.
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

    pub async fn execute_ddl(&self, ddl: &str) -> Result<(), CoreError> {
        sqlx::query(ddl).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn analyze_tables(&self, tables: &[String]) -> Result<(), CoreError> {
        let mut seen = BTreeSet::new();
        for table in tables {
            if !is_valid_pg_ident(table) {
                return Err(CoreError::InvalidIndexDdl(format!(
                    "invalid table name for ANALYZE: '{table}'"
                )));
            }
            if seen.insert(table.as_str()) {
                sqlx::query(&format!("ANALYZE \"public\".\"{table}\""))
                    .execute(&self.pool)
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn list_optimizer_indexes(&self) -> Result<Vec<String>, CoreError> {
        let rows = sqlx::query(
            "SELECT indexname FROM pg_indexes
             WHERE schemaname = 'public' AND starts_with(indexname, 'idx_opt_')
             ORDER BY indexname",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|r| r.try_get::<String, _>("indexname").map_err(CoreError::from))
            .collect()
    }

    pub async fn drop_optimizer_index(&self, index_name: &str) -> Result<(), CoreError> {
        if !is_valid_idx_opt_name(index_name) {
            return Err(CoreError::InvalidIndexDdl(format!(
                "refusing to drop non-optimizer index '{index_name}'"
            )));
        }
        sqlx::query(&format!("DROP INDEX IF EXISTS \"public\".\"{index_name}\""))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Reset and populate the 230,000-row demo e-commerce dataset via `COPY FROM STDIN`.
    pub async fn seed_ecommerce_data(&self) -> Result<SeedStats, CoreError> {
        const CUSTOMERS: u64 = 25_000;
        const PRODUCTS: u64 = 5_000;
        const ORDERS: u64 = 80_000;
        const ORDER_ITEMS: u64 = 120_000;

        let started = Instant::now();
        let mut tx = self.pool.begin().await?;

        for stmt in [
            "DROP TABLE IF EXISTS order_items CASCADE",
            "DROP TABLE IF EXISTS orders CASCADE",
            "DROP TABLE IF EXISTS products CASCADE",
            "DROP TABLE IF EXISTS customers CASCADE",
            "CREATE TABLE customers (id INT PRIMARY KEY, email TEXT NOT NULL, full_name TEXT NOT NULL, country TEXT NOT NULL, tier TEXT NOT NULL, created_at TIMESTAMPTZ NOT NULL)",
            "CREATE TABLE products (id INT PRIMARY KEY, sku TEXT NOT NULL, name TEXT NOT NULL, category TEXT NOT NULL, price_cents INT NOT NULL, stock INT NOT NULL, created_at TIMESTAMPTZ NOT NULL)",
            "CREATE TABLE orders (id INT PRIMARY KEY, customer_id INT NOT NULL, status TEXT NOT NULL, total_cents INT NOT NULL, region TEXT NOT NULL, created_at TIMESTAMPTZ NOT NULL)",
            "CREATE TABLE order_items (id INT PRIMARY KEY, order_id INT NOT NULL, product_id INT NOT NULL, quantity INT NOT NULL, unit_price_cents INT NOT NULL)",
        ] {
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

        copy_table_rows(
            &mut tx,
            "COPY customers (id, email, full_name, country, tier, created_at) FROM STDIN",
            CUSTOMERS,
            |id, buf| {
                let name = escape_copy_text(&Name().fake_with_rng::<String, _>(&mut rng));
                let country = countries[rng.random_range(0..countries.len())];
                let tier = tiers[rng.random_range(0..tiers.len())];
                let ts = (now - ChronoDuration::days(rng.random_range(0..730_i64))).to_rfc3339();
                let _ = writeln!(
                    buf,
                    "{id}\tcustomer{id}@example.com\t{name}\t{country}\t{tier}\t{ts}"
                );
            },
        )
        .await?;

        copy_table_rows(
            &mut tx,
            "COPY products (id, sku, name, category, price_cents, stock, created_at) FROM STDIN",
            PRODUCTS,
            |id, buf| {
                let buzz: String = Buzzword().fake_with_rng(&mut rng);
                let name = escape_copy_text(&format!("{buzz} Item #{id}"));
                let category = categories[rng.random_range(0..categories.len())];
                let price = rng.random_range(500..65_000_i32);
                let stock = rng.random_range(0..500_i32);
                let ts = (now - ChronoDuration::days(rng.random_range(0..730_i64))).to_rfc3339();
                let _ = writeln!(
                    buf,
                    "{id}\tSKU-{id:06}\t{name}\t{category}\t{price}\t{stock}\t{ts}"
                );
            },
        )
        .await?;

        copy_table_rows(
            &mut tx,
            "COPY orders (id, customer_id, status, total_cents, region, created_at) FROM STDIN",
            ORDERS,
            |id, buf| {
                let customer_id = rng.random_range(1..=CUSTOMERS);
                let status = statuses[rng.random_range(0..statuses.len())];
                let total = rng.random_range(1_000..250_000_i32);
                let region = regions[rng.random_range(0..regions.len())];
                let ts = (now - ChronoDuration::minutes(rng.random_range(0..(365 * 24 * 60_i64))))
                    .to_rfc3339();
                let _ = writeln!(
                    buf,
                    "{id}\t{customer_id}\t{status}\t{total}\t{region}\t{ts}"
                );
            },
        )
        .await?;

        copy_table_rows(
            &mut tx,
            "COPY order_items (id, order_id, product_id, quantity, unit_price_cents) FROM STDIN",
            ORDER_ITEMS,
            |id, buf| {
                let order_id = rng.random_range(1..=ORDERS);
                let product_id = rng.random_range(1..=PRODUCTS);
                let qty = rng.random_range(1..=6_i32);
                let price = rng.random_range(500..65_000_i32);
                let _ = writeln!(buf, "{id}\t{order_id}\t{product_id}\t{qty}\t{price}");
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
    fn validate_read_only_sql_allows_select_and_blocks_mutations() {
        let ok = validate_read_only_sql("SELECT 'DROP TABLE x' FROM orders -- comment\n;").unwrap();
        assert_eq!(ok, "SELECT 'DROP TABLE x' FROM orders");
        assert!(validate_read_only_sql("WITH c AS (SELECT 1) SELECT * FROM c").is_ok());

        for bad in [
            "",
            "DELETE FROM orders",
            "SELECT 1; DROP TABLE orders;",
            "SELECT * INTO backup FROM orders",
        ] {
            assert!(
                validate_read_only_sql(bad).is_err(),
                "expected error for: {bad}"
            );
        }
    }

    #[test]
    fn parse_explain_json_extracts_metrics_and_scans() {
        let sample = json!([{
            "Planning Time": 0.4,
            "Execution Time": 42.5,
            "Plan": {
                "Node Type": "Limit",
                "Startup Cost": 1.0,
                "Total Cost": 200.5,
                "Actual Rows": 50,
                "Shared Hit Blocks": 120,
                "Shared Read Blocks": 80,
                "Plans": [{ "Node Type": "Seq Scan" }]
            }
        }]);
        let metrics = parse_explain_json(&sample).unwrap();
        assert_eq!(metrics.execution_time_ms, 42.5);
        assert_eq!(metrics.scan_types, vec!["Seq Scan"]);
    }

    #[test]
    fn escape_copy_text_escapes_special_chars() {
        assert_eq!(escape_copy_text("a\tb\nc\\d"), "a\\tb\\nc\\\\d");
    }
}
