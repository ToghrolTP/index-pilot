use chrono::Utc;

use crate::models::{AnalysisResult, BenchmarkReport, PlanMetrics};

fn format_metrics_table(headers: &[&str], plans: &[&PlanMetrics]) -> String {
    let sep = headers
        .iter()
        .enumerate()
        .map(|(i, _)| if i == 0 { "---" } else { "---:" })
        .collect::<Vec<_>>()
        .join("|");
    let row = |label: &str, f: fn(&PlanMetrics) -> String| {
        let cells: Vec<String> = plans.iter().map(|p| f(p)).collect();
        format!("| {label} | {} |\n", cells.join(" | "))
    };
    let scans = |p: &PlanMetrics| {
        if p.scan_types.is_empty() {
            "—".to_string()
        } else {
            p.scan_types.join(", ")
        }
    };

    format!(
        "| {} |\n|{sep}|\n{}{}{}{}{}",
        headers.join(" | "),
        row("Execution Time (ms)", |p| format!(
            "{:.3}",
            p.execution_time_ms
        )),
        row("Total Cost", |p| format!("{:.2}", p.total_cost)),
        row("Shared Hit Blocks", |p| p.shared_hit_blocks.to_string()),
        row("Shared Read Blocks", |p| p.shared_read_blocks.to_string()),
        row("Scan Types", scans),
    )
}

/// Render an English Markdown optimization report.
pub fn render_markdown_report(
    analysis: &AnalysisResult,
    benchmark: Option<&BenchmarkReport>,
) -> String {
    let ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    let indexes = if analysis.recommendation.suggested_indexes.is_empty() {
        "_No new indexes suggested._\n\n".to_string()
    } else {
        analysis
            .recommendation
            .suggested_indexes
            .iter()
            .map(|idx| {
                let note = if idx.rationale.is_empty() {
                    String::new()
                } else {
                    format!("{}\n\n", idx.rationale)
                };
                format!(
                    "### `{}` (`{}`)\n\n```sql\n{}\n```\n\n{note}",
                    idx.name,
                    idx.table,
                    idx.ddl.trim()
                )
            })
            .collect()
    };
    let rewritten = analysis
        .recommendation
        .optimized_query
        .as_deref()
        .map(|sql| format!("## Rewritten Query\n\n```sql\n{}\n```\n\n", sql.trim()))
        .unwrap_or_default();

    let metrics = match benchmark {
        Some(b) => {
            let mut headers = vec!["Metric", "Before", "After (Indexes)"];
            let mut plans = vec![&b.before, &b.after];
            if let Some(opt) = &b.after_optimized {
                headers.push("After (Rewritten SQL)");
                plans.push(opt);
            }
            format!(
                "## Before vs. After Benchmark\n\n**Speedup:** `{:.2}x` faster (`-{:.1}%` execution time, `-{:.1}%` cost, `-{:.1}%` shared reads)\n\n{}",
                b.speedup.execution_time_speedup,
                b.speedup.execution_time_reduction_pct,
                b.speedup.cost_reduction_pct,
                b.speedup.shared_read_reduction_pct,
                format_metrics_table(&headers, &plans),
            )
        }
        None => format!(
            "## Baseline Metrics\n\n{}",
            format_metrics_table(&["Metric", "Value"], &[&analysis.baseline]),
        ),
    };

    format!(
        "# Index Pilot — PostgreSQL Optimization Report\n\n\
         - **Generated:** {ts}\n\
         - **AI Provider:** `{}`\n\n\
         ## Original Query\n\n```sql\n{}\n```\n\n\
         ## Bottleneck Summary\n\n{}\n\n\
         ## Suggested Indexes\n\n{indexes}{rewritten}{metrics}",
        analysis.recommendation.provider_used,
        analysis.query.trim(),
        analysis.recommendation.bottleneck_summary,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AiRecommendation, SpeedupSummary, SuggestedIndex};
    use serde_json::json;

    #[test]
    fn renders_english_report() {
        let base = PlanMetrics {
            execution_time_ms: 80.0,
            planning_time_ms: 0.3,
            total_cost: 1000.0,
            startup_cost: 0.0,
            actual_rows: 10,
            shared_hit_blocks: 20,
            shared_read_blocks: 500,
            scan_types: vec!["Seq Scan".into()],
            raw_plan: json!([]),
        };
        let after = PlanMetrics {
            execution_time_ms: 2.0,
            scan_types: vec!["Index Scan".into()],
            ..base.clone()
        };
        let analysis = AnalysisResult {
            query: "SELECT * FROM orders".into(),
            baseline: base.clone(),
            recommendation: AiRecommendation {
                provider_used: "ollama".into(),
                bottleneck_summary: "Seq scan".into(),
                suggested_indexes: vec![SuggestedIndex {
                    name: "idx_opt_orders_status".into(),
                    table: "orders".into(),
                    ddl: "CREATE INDEX idx_opt_orders_status ON orders (status);".into(),
                    rationale: "Avoid scan".into(),
                }],
                optimized_query: None,
            },
        };
        let bench = BenchmarkReport {
            query: analysis.query.clone(),
            applied_indexes: analysis.recommendation.suggested_indexes.clone(),
            before: base,
            after,
            speedup: SpeedupSummary {
                execution_time_speedup: 40.0,
                execution_time_reduction_pct: 97.5,
                cost_reduction_pct: 0.0,
                shared_read_reduction_pct: 0.0,
            },
            optimized_query: None,
            after_optimized: None,
            optimized_speedup: None,
        };
        let report = render_markdown_report(&analysis, Some(&bench));
        assert!(report.contains("# Index Pilot") && report.contains("40.00x"));
    }
}
