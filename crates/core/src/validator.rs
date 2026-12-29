use std::collections::BTreeSet;

use crate::db::{DbClient, is_valid_idx_opt_name, validate_read_only_sql};
use crate::error::CoreError;
use crate::models::{BenchmarkReport, PlanMetrics, SpeedupSummary, SuggestedIndex};

fn parse_public_table(token: &str) -> Result<String, CoreError> {
    let base = token.split('(').next().unwrap_or(token);
    let table = match base.split_once('.') {
        Some((schema, tbl)) if schema.trim_matches('"').eq_ignore_ascii_case("public") => tbl,
        Some(_) => {
            return Err(CoreError::InvalidIndexDdl(format!(
                "only 'public' schema is allowed (got '{base}')"
            )));
        }
        None => base,
    }
    .trim_matches('"');

    if table.is_empty() || !table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(CoreError::InvalidIndexDdl(format!(
            "invalid table name '{base}'"
        )));
    }
    Ok(table.to_string())
}

fn has_valid_columns(expr: &str) -> bool {
    let mut depth = 0i32;
    let (mut open, mut close) = (None, None);
    for (i, ch) in expr.char_indices() {
        match ch {
            '(' => {
                if depth == 0 && open.is_none() {
                    open = Some(i + 1);
                }
                depth += 1;
            }
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
                if depth == 0 && close.is_none() {
                    close = Some(i);
                }
            }
            _ => {}
        }
    }
    depth == 0 && matches!((open, close), (Some(a), Some(b)) if !expr[a..b].trim().is_empty())
}

/// Consume optional `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS]` prefix
/// and return the index-name token position.
pub(crate) fn index_name_pos(tokens: &[&str]) -> Result<usize, CoreError> {
    let is_kw = |i: usize, kw: &str| tokens.get(i).is_some_and(|t| t.eq_ignore_ascii_case(kw));
    let mut p = 0;

    if !is_kw(p, "CREATE") {
        return Err(CoreError::InvalidIndexDdl("expected 'CREATE'".into()));
    }
    p += 1 + usize::from(is_kw(p + 1, "UNIQUE"));
    if !is_kw(p, "INDEX") {
        return Err(CoreError::InvalidIndexDdl("expected 'INDEX'".into()));
    }
    p += 1 + usize::from(is_kw(p + 1, "CONCURRENTLY"));
    if is_kw(p, "IF") {
        if !(is_kw(p + 1, "NOT") && is_kw(p + 2, "EXISTS")) {
            return Err(CoreError::InvalidIndexDdl(
                "expected 'IF NOT EXISTS'".into(),
            ));
        }
        p += 3;
    }
    Ok(p)
}

/// Ensure `ddl` is a single `CREATE [UNIQUE] INDEX ... idx_opt_* ON [public.]<table> (...)`.
/// Returns `(index_name, table_name)`.
pub fn validate_optimizer_index_ddl(ddl: &str) -> Result<(String, String), CoreError> {
    let trimmed = ddl.trim();
    if trimmed.contains("--") || trimmed.contains("/*") || trimmed.contains("*/") {
        return Err(CoreError::InvalidIndexDdl(
            "SQL comments are not allowed in index DDL".into(),
        ));
    }
    let body = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    if body.contains(';') {
        return Err(CoreError::InvalidIndexDdl(
            "multiple statements are not allowed in index DDL".into(),
        ));
    }

    let tokens: Vec<&str> = body.split_whitespace().collect();
    let mut pos = index_name_pos(&tokens)?;

    let raw_idx = tokens
        .get(pos)
        .ok_or_else(|| CoreError::InvalidIndexDdl("missing index name".into()))?;
    let index_name = raw_idx.trim_matches('"').to_ascii_lowercase();
    if !is_valid_idx_opt_name(&index_name) {
        return Err(CoreError::InvalidIndexDdl(format!(
            "index name '{raw_idx}' must match idx_opt_[a-z0-9_]+"
        )));
    }
    pos += 1;

    if !tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("ON"))
    {
        return Err(CoreError::InvalidIndexDdl("expected 'ON'".into()));
    }
    pos += 1 + usize::from(
        tokens
            .get(pos + 1)
            .is_some_and(|t| t.eq_ignore_ascii_case("ONLY")),
    );

    let table_name = parse_public_table(
        tokens
            .get(pos)
            .ok_or_else(|| CoreError::InvalidIndexDdl("missing table name".into()))?,
    )?;
    let cols_start = body.find('(').ok_or_else(|| {
        CoreError::InvalidIndexDdl("CREATE INDEX must specify columns in parentheses".into())
    })?;
    if !has_valid_columns(&body[cols_start..]) {
        return Err(CoreError::InvalidIndexDdl(
            "invalid or empty column parentheses in CREATE INDEX".into(),
        ));
    }

    Ok((index_name, table_name))
}

fn pct_reduction(before: f64, after: f64) -> f64 {
    if before <= 0.0 {
        0.0
    } else {
        ((before - after) / before) * 100.0
    }
}

/// Compare execution time, planner cost, and disk reads before and after indexing.
pub fn compute_speedup(before: &PlanMetrics, after: &PlanMetrics) -> SpeedupSummary {
    let execution_time_speedup = if after.execution_time_ms > 0.0 {
        before.execution_time_ms / after.execution_time_ms
    } else if before.execution_time_ms > 0.0 {
        (before.execution_time_ms / 0.001).max(1.0)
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

/// Applies validated `idx_opt_*` indexes, runs benchmarks, and cleans up safely.
#[derive(Debug, Clone)]
pub struct Validator {
    db: DbClient,
}

impl Validator {
    pub fn new(db: DbClient) -> Self {
        Self { db }
    }

    pub async fn apply_and_benchmark(
        &self,
        query: &str,
        indexes: &[SuggestedIndex],
        optimized_query: Option<&str>,
    ) -> Result<BenchmarkReport, CoreError> {
        let sanitized_query = validate_read_only_sql(query)?;

        let mut names = Vec::with_capacity(indexes.len());
        let mut tables = Vec::with_capacity(indexes.len());
        for idx in indexes {
            let (name, table) = validate_optimizer_index_ddl(&idx.ddl)?;
            names.push(name);
            tables.push(table);
        }

        let before = self.db.explain_analyze(&sanitized_query).await?;
        let pre_existing: BTreeSet<String> = self
            .db
            .list_optimizer_indexes()
            .await?
            .into_iter()
            .collect();

        let run = async {
            for idx in indexes {
                self.db.execute_ddl(&idx.ddl).await?;
            }
            if !tables.is_empty() {
                self.db.analyze_tables(&tables).await?;
            }
            self.db.explain_analyze(&sanitized_query).await
        }
        .await;

        let after = match run {
            Ok(plan) => plan,
            Err(err) => {
                // Undo only indexes created by this failed benchmark run.
                for name in &names {
                    if !pre_existing.contains(name) {
                        let _ = self.db.drop_optimizer_index(name).await;
                    }
                }
                return Err(err);
            }
        };

        let speedup = compute_speedup(&before, &after);
        let safe_opt = optimized_query
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|s| validate_read_only_sql(s).ok());

        let (after_optimized, optimized_speedup) = match &safe_opt {
            Some(opt_sql) => match self.db.explain_analyze(opt_sql).await {
                Ok(plan) => (Some(plan.clone()), Some(compute_speedup(&before, &plan))),
                Err(_) => (None, None),
            },
            None => (None, None),
        };

        Ok(BenchmarkReport {
            query: sanitized_query,
            applied_indexes: indexes.to_vec(),
            before,
            after,
            speedup,
            optimized_query: safe_opt,
            after_optimized,
            optimized_speedup,
        })
    }

    pub async fn rollback_optimizer_indexes(&self) -> Result<Vec<String>, CoreError> {
        let names = self.db.list_optimizer_indexes().await?;
        for name in &names {
            self.db.drop_optimizer_index(name).await?;
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plan(ms: f64, cost: f64, reads: u64) -> PlanMetrics {
        PlanMetrics {
            execution_time_ms: ms,
            planning_time_ms: 0.2,
            total_cost: cost,
            startup_cost: 0.0,
            actual_rows: 10,
            shared_hit_blocks: 10,
            shared_read_blocks: reads,
            scan_types: vec!["Seq Scan".into()],
            raw_plan: json!([]),
        }
    }

    #[test]
    fn validate_optimizer_index_ddl_accepts_and_rejects_correctly() {
        let (idx, tbl) = validate_optimizer_index_ddl(
            "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON public.orders (status);",
        )
        .unwrap();
        assert_eq!(
            (idx.as_str(), tbl.as_str()),
            ("idx_opt_orders_status", "orders")
        );

        for bad in [
            "DROP TABLE orders;",
            "CREATE INDEX idx_regular ON orders (status);",
            "CREATE INDEX idx_opt_a ON orders (status); DROP TABLE orders;",
            "CREATE INDEX idx_opt_a ON orders (status) -- comment",
            "CREATE INDEX idx_opt_a ON other.orders (status);",
            "CREATE INDEX idx_opt_a ON orders ();",
        ] {
            assert!(
                validate_optimizer_index_ddl(bad).is_err(),
                "expected error for: {bad}"
            );
        }
    }

    #[test]
    fn compute_speedup_handles_normal_and_zero_values() {
        let s = compute_speedup(&plan(100.0, 500.0, 200), &plan(5.0, 25.0, 10));
        assert!((s.execution_time_speedup - 20.0).abs() < 1e-6);
        assert!((s.execution_time_reduction_pct - 95.0).abs() < 1e-6);
        assert!(
            compute_speedup(&plan(10.0, 10.0, 0), &plan(0.0, 0.0, 0))
                .execution_time_speedup
                .is_finite()
        );
    }
}
