use std::collections::BTreeSet;

use crate::db::{DbClient, validate_read_only_sql};
use crate::error::CoreError;
use crate::models::{BenchmarkReport, PlanMetrics, SpeedupSummary, SuggestedIndex};

fn is_valid_idx_opt_name(name: &str) -> bool {
    name.starts_with("idx_opt_")
        && name.len() > "idx_opt_".len()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_valid_table_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Strip balanced surrounding double quotes (preserving case) or fold unquoted identifiers to lowercase.
fn parse_identifier(raw: &str, kind: &str) -> Result<String, CoreError> {
    if raw.starts_with('"') || raw.ends_with('"') {
        let inner = raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .ok_or_else(|| {
                CoreError::InvalidIndexDdl(format!("unbalanced quotes in {kind} '{raw}'"))
            })?;
        Ok(inner.to_string())
    } else {
        Ok(raw.to_ascii_lowercase())
    }
}

fn parse_public_table_name(raw_table_token: &str) -> Result<String, CoreError> {
    let table_part = raw_table_token.split('(').next().unwrap_or(raw_table_token);
    let raw_table = if let Some((schema, table)) = table_part.split_once('.') {
        let is_public_schema = schema == "\"public\""
            || (!schema.contains('"') && schema.eq_ignore_ascii_case("public"));
        if !is_public_schema {
            return Err(CoreError::InvalidIndexDdl(format!(
                "invalid or non-public schema in '{table_part}'"
            )));
        }
        table
    } else {
        table_part
    };

    let table_name = parse_identifier(raw_table, "table identifier")?;
    if !is_valid_table_name(&table_name) {
        return Err(CoreError::InvalidIndexDdl(format!(
            "invalid table identifier '{table_part}'"
        )));
    }
    Ok(table_name)
}

/// Validate that a DDL statement is a single `CREATE [UNIQUE] INDEX ... idx_opt_* ON <table> ...`.
/// Returns `(index_name, table_name)`.
pub fn validate_optimizer_index_ddl(ddl: &str) -> Result<(String, String), CoreError> {
    let trimmed = ddl.trim();
    if trimmed.contains("--") || trimmed.contains("/*") || trimmed.contains("*/") {
        return Err(CoreError::InvalidIndexDdl(
            "SQL comments are not allowed in optimizer index DDL".to_string(),
        ));
    }

    let without_trailing_semi = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    if without_trailing_semi.contains(';') {
        return Err(CoreError::InvalidIndexDdl(
            "multiple statements are not allowed in index DDL".to_string(),
        ));
    }

    let tokens: Vec<&str> = without_trailing_semi.split_whitespace().collect();
    let mut pos = 0;

    let expect_kw = |tokens: &[&str], pos: &mut usize, kw: &str| -> Result<(), CoreError> {
        match tokens.get(*pos) {
            Some(tok) if tok.eq_ignore_ascii_case(kw) => {
                *pos += 1;
                Ok(())
            }
            other => Err(CoreError::InvalidIndexDdl(format!(
                "expected '{kw}', found '{}'",
                other.copied().unwrap_or("<eof>")
            ))),
        }
    };

    expect_kw(&tokens, &mut pos, "CREATE")?;

    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("UNIQUE"))
    {
        pos += 1;
    }

    expect_kw(&tokens, &mut pos, "INDEX")?;

    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("CONCURRENTLY"))
    {
        pos += 1;
    }

    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("IF"))
    {
        expect_kw(&tokens, &mut pos, "IF")?;
        expect_kw(&tokens, &mut pos, "NOT")?;
        expect_kw(&tokens, &mut pos, "EXISTS")?;
    }

    let raw_index_name = tokens.get(pos).copied().ok_or_else(|| {
        CoreError::InvalidIndexDdl("missing index name in CREATE INDEX".to_string())
    })?;
    let index_name = parse_identifier(raw_index_name, "index name")?;
    if !is_valid_idx_opt_name(&index_name) {
        return Err(CoreError::InvalidIndexDdl(format!(
            "index name '{raw_index_name}' must match idx_opt_[a-z0-9_]+"
        )));
    }
    pos += 1;

    expect_kw(&tokens, &mut pos, "ON")?;

    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("ONLY"))
    {
        pos += 1;
    }

    let raw_table_token = tokens.get(pos).copied().ok_or_else(|| {
        CoreError::InvalidIndexDdl("missing target table name after ON".to_string())
    })?;
    let table_name = parse_public_table_name(raw_table_token)?;

    if !without_trailing_semi.contains('(') || !without_trailing_semi.contains(')') {
        return Err(CoreError::InvalidIndexDdl(
            "CREATE INDEX statement must specify indexed columns in parentheses".to_string(),
        ));
    }

    Ok((index_name, table_name))
}

fn sanitize_optional_query(optimized_query: Option<&str>) -> Option<String> {
    optimized_query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| validate_read_only_sql(s).ok())
}

fn pct_reduction(before: f64, after: f64) -> f64 {
    if before <= 0.0 {
        0.0
    } else {
        ((before - after) / before) * 100.0
    }
}

/// Compute relative speedup and percentage reductions between `before` and `after` plans.
pub fn compute_speedup(before: &PlanMetrics, after: &PlanMetrics) -> SpeedupSummary {
    let execution_time_speedup = if after.execution_time_ms > 0.0 {
        before.execution_time_ms / after.execution_time_ms
    } else if before.execution_time_ms > 0.0 {
        before.execution_time_ms
    } else {
        1.0
    };

    SpeedupSummary {
        execution_time_speedup,
        execution_time_reduction_pct: pct_reduction(
            before.execution_time_ms,
            after.execution_time_ms,
        ),
        cost_reduction_pct: pct_reduction(before.total_cost, after.total_cost),
        shared_read_reduction_pct: pct_reduction(
            before.shared_read_blocks as f64,
            after.shared_read_blocks as f64,
        ),
    }
}

/// Executes Before/After index benchmarks and safe `idx_opt_*` rollbacks.
#[derive(Debug, Clone)]
pub struct Validator {
    db: DbClient,
}

impl Validator {
    pub fn new(db: DbClient) -> Self {
        Self { db }
    }

    /// Run baseline EXPLAIN, apply validated `idx_opt_*` indexes, ANALYZE tables, and re-benchmark.
    pub async fn apply_and_benchmark(
        &self,
        query: &str,
        indexes: &[SuggestedIndex],
        optimized_query: Option<&str>,
    ) -> Result<BenchmarkReport, CoreError> {
        let sanitized_query = validate_read_only_sql(query)?;

        // Validate every DDL upfront before mutating Postgres.
        let mut validated_names = Vec::with_capacity(indexes.len());
        let mut validated_tables = Vec::with_capacity(indexes.len());
        for idx in indexes {
            let (name, table) = validate_optimizer_index_ddl(&idx.ddl)?;
            validated_names.push(name);
            validated_tables.push(table);
        }

        let before = self.db.explain_analyze(&sanitized_query).await?;
        let pre_existing: BTreeSet<String> = self
            .db
            .list_optimizer_indexes()
            .await?
            .into_iter()
            .collect();

        let apply_result: Result<PlanMetrics, CoreError> = async {
            for idx in indexes {
                self.db.execute_ddl(&idx.ddl).await?;
            }

            if !validated_tables.is_empty() {
                self.db.analyze_tables(&validated_tables).await?;
            }

            self.db.explain_analyze(&sanitized_query).await
        }
        .await;

        let after = match apply_result {
            Ok(after) => after,
            Err(err) => {
                for name in &validated_names {
                    if !pre_existing.contains(name) {
                        let _ = self.db.drop_optimizer_index(name).await;
                    }
                }
                return Err(err);
            }
        };

        let speedup = compute_speedup(&before, &after);

        let (opt_query_clean, after_optimized, optimized_speedup) =
            match sanitize_optional_query(optimized_query) {
                Some(sanitized_opt) => match self.db.explain_analyze(&sanitized_opt).await {
                    Ok(opt_metrics) => {
                        let opt_speedup = compute_speedup(&before, &opt_metrics);
                        (Some(sanitized_opt), Some(opt_metrics), Some(opt_speedup))
                    }
                    Err(_) => (Some(sanitized_opt), None, None),
                },
                None => (None, None, None),
            };

        Ok(BenchmarkReport {
            query: sanitized_query,
            applied_indexes: indexes.to_vec(),
            before,
            after,
            speedup,
            optimized_query: opt_query_clean,
            after_optimized,
            optimized_speedup,
        })
    }

    /// Safely drop all `idx_opt_%` indexes from the `public` schema and return dropped names.
    pub async fn rollback_optimizer_indexes(&self) -> Result<Vec<String>, CoreError> {
        let names = self.db.list_optimizer_indexes().await?;
        let mut dropped = Vec::with_capacity(names.len());
        for name in names {
            self.db.drop_optimizer_index(&name).await?;
            dropped.push(name);
        }
        Ok(dropped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plan_with(ms: f64, cost: f64, reads: u64) -> PlanMetrics {
        PlanMetrics {
            execution_time_ms: ms,
            planning_time_ms: 0.2,
            total_cost: cost,
            startup_cost: 0.0,
            actual_rows: 50,
            shared_hit_blocks: 100,
            shared_read_blocks: reads,
            scan_types: vec!["Seq Scan".to_string()],
            raw_plan: json!([]),
        }
    }

    #[test]
    fn validate_optimizer_index_ddl_should_accept_valid_idx_opt_statements() {
        let (idx, tbl) = validate_optimizer_index_ddl(
            "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON public.orders (status, created_at);",
        )
        .expect("valid index ddl");
        assert_eq!(idx, "idx_opt_orders_status");
        assert_eq!(tbl, "orders");

        let (idx2, tbl2) = validate_optimizer_index_ddl(
            "CREATE UNIQUE INDEX CONCURRENTLY idx_opt_customers_email ON customers (email)",
        )
        .expect("valid unique concurrently index");
        assert_eq!(idx2, "idx_opt_customers_email");
        assert_eq!(tbl2, "customers");

        let (idx3, tbl3) = validate_optimizer_index_ddl(
            "CREATE INDEX \"idx_opt_orders_status\" ON ONLY \"public\".\"orders\"(region) WHERE status = 'paid';",
        )
        .expect("valid quoted ONLY index ddl");
        assert_eq!(idx3, "idx_opt_orders_status");
        assert_eq!(tbl3, "orders");

        let (idx4, tbl4) = validate_optimizer_index_ddl(
            "CREATE INDEX idx_opt_orders_status ON PUBLIC.Orders (status);",
        )
        .expect("valid uppercase PUBLIC and mixed-case unquoted table");
        assert_eq!(idx4, "idx_opt_orders_status");
        assert_eq!(tbl4, "orders");

        let (idx5, tbl5) = validate_optimizer_index_ddl(
            "CREATE INDEX IDX_OPT_ORDERS_STATUS ON \"Orders\" (status);",
        )
        .expect("valid unquoted uppercase index and quoted mixed-case table");
        assert_eq!(idx5, "idx_opt_orders_status");
        assert_eq!(tbl5, "Orders");
    }

    #[test]
    fn validate_optimizer_index_ddl_should_reject_non_opt_names_and_injections() {
        let bad_cases = [
            "DROP TABLE orders;",
            "CREATE INDEX idx_regular ON orders (status);",
            "CREATE INDEX idx_opt_ ON orders (status);",
            "CREATE INDEX \"IDX_OPT_ORDERS_STATUS\" ON orders (status);",
            "CREATE INDEX \"idx_opt_a ON orders (status);",
            "CREATE INDEX idx_opt_a\" ON orders (status);",
            "CREATE INDEX IF NOT EXISTS idx_opt_a ON orders (status); DROP TABLE orders;",
            "CREATE INDEX idx_opt_a ON orders (status) -- comment",
            "CREATE INDEX idx_opt_a ON orders /* comment */ (status)",
            "ALTER TABLE orders ADD COLUMN x INT;",
            "CREATE INDEX idx_opt_bad-name ON orders (status);",
            "CREATE INDEX idx_opt_a ON other_schema.orders (status);",
            "CREATE INDEX idx_opt_a ON \"PUBLIC\".orders (status);",
            "CREATE INDEX idx_opt_a ON \"orders (status);",
            "CREATE INDEX idx_opt_a ON orders\" (status);",
            "CREATE INDEX idx_opt_a ON orders;",
        ];
        for bad in bad_cases {
            assert!(
                matches!(
                    validate_optimizer_index_ddl(bad),
                    Err(CoreError::InvalidIndexDdl(_))
                ),
                "expected InvalidIndexDdl for: {bad}"
            );
        }
    }

    #[test]
    fn sanitize_optional_query_should_discard_unsafe_sql_and_strip_comments() {
        assert_eq!(
            sanitize_optional_query(Some("SELECT 1; DROP TABLE orders")),
            None
        );
        assert_eq!(sanitize_optional_query(Some("DELETE FROM orders")), None);
        assert_eq!(sanitize_optional_query(Some("   ")), None);
        assert_eq!(sanitize_optional_query(None), None);
        assert_eq!(
            sanitize_optional_query(Some("  SELECT id FROM orders -- comment\n;")),
            Some("SELECT id FROM orders".to_string())
        );
    }

    #[test]
    fn compute_speedup_should_calculate_ratios_and_handle_zero_safely() {
        let before = plan_with(100.0, 5000.0, 1000);
        let after = plan_with(5.0, 250.0, 50);
        let summary = compute_speedup(&before, &after);
        assert!((summary.execution_time_speedup - 20.0).abs() < 1e-6);
        assert!((summary.execution_time_reduction_pct - 95.0).abs() < 1e-6);
        assert!((summary.cost_reduction_pct - 95.0).abs() < 1e-6);
        assert!((summary.shared_read_reduction_pct - 95.0).abs() < 1e-6);

        let zero_after = plan_with(0.0, 0.0, 0);
        let safe = compute_speedup(&before, &zero_after);
        assert!(safe.execution_time_speedup.is_finite());

        let zero_before = plan_with(0.0, 0.0, 0);
        let zero_both = compute_speedup(&zero_before, &zero_after);
        assert!((zero_both.execution_time_speedup - 1.0).abs() < 1e-6);
        assert!((zero_both.execution_time_reduction_pct - 0.0).abs() < 1e-6);
        assert!((zero_both.cost_reduction_pct - 0.0).abs() < 1e-6);
        assert!((zero_both.shared_read_reduction_pct - 0.0).abs() < 1e-6);
    }
}
