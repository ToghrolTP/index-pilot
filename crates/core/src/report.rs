use std::fmt::Write as _;

use chrono::Utc;

use crate::models::{AnalysisResult, BenchmarkReport, Lang, PlanMetrics};

struct ReportLabels {
    title: &'static str,
    generated_prefix: &'static str,
    quote_timestamp: bool,
    provider_label: &'static str,
    language_label: &'static str,
    original_query_heading: &'static str,
    bottleneck_heading: &'static str,
    suggested_indexes_heading: &'static str,
    no_indexes_msg: &'static str,
    rewritten_query_heading: &'static str,
    benchmark_heading: &'static str,
    baseline_heading: &'static str,
    metric_col: &'static str,
    value_col: &'static str,
    before_col: &'static str,
    after_idx_col: &'static str,
    after_opt_col: &'static str,
    exec_time_label: &'static str,
    total_cost_label: &'static str,
    shared_hit_label: &'static str,
    shared_read_label: &'static str,
    scan_types_label: &'static str,
}

impl ReportLabels {
    fn for_lang(lang: Lang) -> Self {
        match lang {
            Lang::En => Self {
                title: "# Index Pilot — PostgreSQL Optimization Report",
                generated_prefix: "Generated:",
                quote_timestamp: false,
                provider_label: "AI Provider:",
                language_label: "Language:",
                original_query_heading: "## Original Query",
                bottleneck_heading: "## Bottleneck Summary",
                suggested_indexes_heading: "## Suggested Indexes",
                no_indexes_msg: "_No new indexes suggested._",
                rewritten_query_heading: "## Rewritten Query",
                benchmark_heading: "## Before vs. After Benchmark",
                baseline_heading: "## Baseline Metrics",
                metric_col: "Metric",
                value_col: "Value",
                before_col: "Before",
                after_idx_col: "After (Indexes)",
                after_opt_col: "After (Rewritten SQL)",
                exec_time_label: "Execution Time (ms)",
                total_cost_label: "Total Cost",
                shared_hit_label: "Shared Hit Blocks",
                shared_read_label: "Shared Read Blocks",
                scan_types_label: "Scan Types",
            },
            Lang::Fa => Self {
                title: "# گزارش بهینه‌سازی کوئری PostgreSQL — Index Pilot",
                generated_prefix: "زمان تولید:",
                quote_timestamp: true,
                provider_label: "سرویس هوش مصنوعی:",
                language_label: "زبان گزارش:",
                original_query_heading: "## کوئری اصلی",
                bottleneck_heading: "## خلاصه گلوگاه‌های اجرایی",
                suggested_indexes_heading: "## ایندکس‌های پیشنهادی",
                no_indexes_msg: "_ایندکس جدیدی پیشنهاد نشده است._",
                rewritten_query_heading: "## کوئری بازنویسی‌شده",
                benchmark_heading: "## مقایسه عملکرد قبل و بعد",
                baseline_heading: "## شاخص‌های پایه (قبل از ایندکس)",
                metric_col: "شاخص",
                value_col: "مقدار",
                before_col: "قبل",
                after_idx_col: "بعد (ایندکس‌ها)",
                after_opt_col: "بعد (کوئری بازنویسی‌شده)",
                exec_time_label: "زمان اجرا (ms)",
                total_cost_label: "هزینه کل",
                shared_hit_label: "بلاک‌های کش (Hit)",
                shared_read_label: "بلاک‌های خوانده‌شده (Read)",
                scan_types_label: "نوع اسکن",
            },
        }
    }
}

fn write_metric_row<F>(out: &mut String, label: &str, plans: &[&PlanMetrics], format_cell: F)
where
    F: Fn(&mut String, &PlanMetrics),
{
    let _ = write!(out, "| {label}");
    for plan in plans {
        out.push_str(" | ");
        format_cell(out, plan);
    }
    out.push_str(" |\n");
}

fn write_metrics_table(out: &mut String, labels: &ReportLabels, columns: &[(&str, &PlanMetrics)]) {
    let _ = write!(out, "| {}", labels.metric_col);
    for (header, _) in columns {
        let _ = write!(out, " | {header}");
    }
    out.push_str(" |\n|---");
    for _ in columns {
        out.push_str("|---:");
    }
    out.push_str("|\n");

    let plans: Vec<&PlanMetrics> = columns.iter().map(|(_, plan)| *plan).collect();
    write_metric_row(out, labels.exec_time_label, &plans, |buf, p| {
        let _ = write!(buf, "{:.3}", p.execution_time_ms);
    });
    write_metric_row(out, labels.total_cost_label, &plans, |buf, p| {
        let _ = write!(buf, "{:.2}", p.total_cost);
    });
    write_metric_row(out, labels.shared_hit_label, &plans, |buf, p| {
        let _ = write!(buf, "{}", p.shared_hit_blocks);
    });
    write_metric_row(out, labels.shared_read_label, &plans, |buf, p| {
        let _ = write!(buf, "{}", p.shared_read_blocks);
    });
    write_metric_row(out, labels.scan_types_label, &plans, |buf, p| {
        if p.scan_types.is_empty() {
            buf.push('—');
        } else {
            buf.push_str(&p.scan_types.join(", "));
        }
    });
}

/// Render a formatted English or Persian Markdown report for export.
pub fn render_markdown_report(
    analysis: &AnalysisResult,
    benchmark: Option<&BenchmarkReport>,
    lang: Lang,
) -> String {
    let ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    let labels = ReportLabels::for_lang(lang);
    let mut out = String::with_capacity(2048);

    let _ = writeln!(out, "{}\n", labels.title);
    if labels.quote_timestamp {
        let _ = writeln!(out, "- **{}** `{ts}`", labels.generated_prefix);
    } else {
        let _ = writeln!(out, "- **{}** {ts}", labels.generated_prefix);
    }
    let _ = writeln!(
        out,
        "- **{}** `{}`",
        labels.provider_label, analysis.recommendation.provider_used
    );
    let _ = writeln!(
        out,
        "- **{}** `{}`\n",
        labels.language_label,
        lang.as_code()
    );

    let _ = writeln!(out, "{}\n", labels.original_query_heading);
    let _ = writeln!(out, "```sql\n{}\n```\n", analysis.query.trim());

    let _ = writeln!(out, "{}\n", labels.bottleneck_heading);
    let _ = writeln!(out, "{}\n", analysis.recommendation.bottleneck_summary);

    let _ = writeln!(out, "{}\n", labels.suggested_indexes_heading);
    if analysis.recommendation.suggested_indexes.is_empty() {
        let _ = writeln!(out, "{}\n", labels.no_indexes_msg);
    } else {
        for idx in &analysis.recommendation.suggested_indexes {
            let _ = writeln!(out, "### `{}` (`{}`)\n", idx.name, idx.table);
            let _ = writeln!(out, "```sql\n{}\n```\n", idx.ddl.trim());
            if !idx.rationale.is_empty() {
                let _ = writeln!(out, "{}\n", idx.rationale);
            }
        }
    }

    if let Some(opt_sql) = &analysis.recommendation.optimized_query {
        let _ = writeln!(out, "{}\n", labels.rewritten_query_heading);
        let _ = writeln!(out, "```sql\n{}\n```\n", opt_sql.trim());
    }

    if let Some(bench) = benchmark {
        let _ = writeln!(out, "{}\n", labels.benchmark_heading);
        match lang {
            Lang::En => {
                let _ = writeln!(
                    out,
                    "**Speedup:** `{:.2}x` faster (`-{:.1}%` execution time, `-{:.1}%` cost, `-{:.1}%` shared reads)\n",
                    bench.speedup.execution_time_speedup,
                    bench.speedup.execution_time_reduction_pct,
                    bench.speedup.cost_reduction_pct,
                    bench.speedup.shared_read_reduction_pct
                );
            }
            Lang::Fa => {
                let _ = writeln!(
                    out,
                    "**بهبود سرعت:** `{:.2}x` سریع‌تر (`-{:.1}%` زمان اجرا، `-{:.1}%` هزینه، `-{:.1}%` خواندن دیسک)\n",
                    bench.speedup.execution_time_speedup,
                    bench.speedup.execution_time_reduction_pct,
                    bench.speedup.cost_reduction_pct,
                    bench.speedup.shared_read_reduction_pct
                );
            }
        }
        let mut columns = vec![
            (labels.before_col, &bench.before),
            (labels.after_idx_col, &bench.after),
        ];
        if let Some(after_opt) = &bench.after_optimized {
            columns.push((labels.after_opt_col, after_opt));
        }
        write_metrics_table(&mut out, &labels, &columns);
    } else {
        let _ = writeln!(out, "{}\n", labels.baseline_heading);
        write_metrics_table(&mut out, &labels, &[(labels.value_col, &analysis.baseline)]);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AiRecommendation, PlanMetrics, SpeedupSummary, SuggestedIndex};
    use serde_json::json;

    fn sample_analysis(lang: Lang) -> AnalysisResult {
        AnalysisResult {
            query: "SELECT * FROM orders WHERE status = 'paid'".to_string(),
            baseline: PlanMetrics {
                execution_time_ms: 85.2,
                planning_time_ms: 0.3,
                total_cost: 2100.0,
                startup_cost: 0.0,
                actual_rows: 100,
                shared_hit_blocks: 50,
                shared_read_blocks: 900,
                scan_types: vec!["Seq Scan".to_string()],
                raw_plan: json!([]),
            },
            recommendation: AiRecommendation {
                lang,
                provider_used: "ollama (qwen2.5-coder:7b)".to_string(),
                bottleneck_summary: "Sequential scan on orders.".to_string(),
                suggested_indexes: vec![SuggestedIndex {
                    name: "idx_opt_orders_status".to_string(),
                    table: "orders".to_string(),
                    ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);"
                        .to_string(),
                    rationale: "Avoids full table scan.".to_string(),
                }],
                optimized_query: Some(
                    "SELECT id, status FROM orders WHERE status = 'paid'".to_string(),
                ),
            },
        }
    }

    fn sample_benchmark(analysis: &AnalysisResult) -> BenchmarkReport {
        let after = PlanMetrics {
            execution_time_ms: 2.1,
            planning_time_ms: 0.2,
            total_cost: 90.0,
            startup_cost: 0.4,
            actual_rows: 100,
            shared_hit_blocks: 25,
            shared_read_blocks: 5,
            scan_types: vec!["Index Scan".to_string()],
            raw_plan: json!([]),
        };
        BenchmarkReport {
            query: analysis.query.clone(),
            applied_indexes: analysis.recommendation.suggested_indexes.clone(),
            before: analysis.baseline.clone(),
            after,
            speedup: SpeedupSummary {
                execution_time_speedup: 40.57,
                execution_time_reduction_pct: 97.5,
                cost_reduction_pct: 95.7,
                shared_read_reduction_pct: 99.4,
            },
            optimized_query: analysis.recommendation.optimized_query.clone(),
            after_optimized: None,
            optimized_speedup: None,
        }
    }

    #[test]
    fn render_markdown_report_should_render_english_with_benchmark_table() {
        let analysis = sample_analysis(Lang::En);
        let benchmark = sample_benchmark(&analysis);
        let md = render_markdown_report(&analysis, Some(&benchmark), Lang::En);
        assert!(md.contains("# Index Pilot"));
        assert!(md.contains("Before vs. After"));
        assert!(md.contains("40.57x"));
        assert!(md.contains("CREATE INDEX IF NOT EXISTS idx_opt_orders_status"));
        assert!(md.contains("| Metric | Before | After (Indexes) |"));
        assert!(!md.contains("After (Rewritten SQL)"));
    }

    #[test]
    fn render_markdown_report_should_render_english_with_after_optimized_column() {
        let analysis = sample_analysis(Lang::En);
        let mut benchmark = sample_benchmark(&analysis);
        benchmark.after_optimized = Some(PlanMetrics {
            execution_time_ms: 1.25,
            planning_time_ms: 0.15,
            total_cost: 42.5,
            startup_cost: 0.2,
            actual_rows: 100,
            shared_hit_blocks: 12,
            shared_read_blocks: 0,
            scan_types: vec!["Index Only Scan".to_string()],
            raw_plan: json!([]),
        });
        let md = render_markdown_report(&analysis, Some(&benchmark), Lang::En);
        assert!(md.contains("| Metric | Before | After (Indexes) | After (Rewritten SQL) |"));
        assert!(md.contains("| Execution Time (ms) | 85.200 | 2.100 | 1.250 |"));
        assert!(md.contains("| Total Cost | 2100.00 | 90.00 | 42.50 |"));
        assert!(md.contains("| Shared Hit Blocks | 50 | 25 | 12 |"));
        assert!(md.contains("| Shared Read Blocks | 900 | 5 | 0 |"));
        assert!(md.contains("| Scan Types | Seq Scan | Index Scan | Index Only Scan |"));
    }

    #[test]
    fn render_markdown_report_should_render_persian_headings_for_fa() {
        let analysis = sample_analysis(Lang::Fa);
        let md = render_markdown_report(&analysis, None, Lang::Fa);
        assert!(md.contains("گزارش بهینه‌سازی"));
        assert!(md.contains("ایندکس‌های پیشنهادی"));
        assert!(md.contains("شاخص‌های پایه (قبل از ایندکس)"));
        assert!(md.contains("```sql"));
    }

    #[test]
    fn render_markdown_report_should_render_persian_with_after_optimized_benchmark() {
        let analysis = sample_analysis(Lang::Fa);
        let mut benchmark = sample_benchmark(&analysis);
        benchmark.after_optimized = Some(PlanMetrics {
            execution_time_ms: 1.25,
            planning_time_ms: 0.15,
            total_cost: 42.5,
            startup_cost: 0.2,
            actual_rows: 100,
            shared_hit_blocks: 12,
            shared_read_blocks: 0,
            scan_types: vec!["Index Only Scan".to_string()],
            raw_plan: json!([]),
        });
        let md = render_markdown_report(&analysis, Some(&benchmark), Lang::Fa);
        assert!(md.contains("مقایسه عملکرد قبل و بعد"));
        assert!(md.contains("40.57x"));
        assert!(md.contains("| شاخص | قبل | بعد (ایندکس‌ها) | بعد (کوئری بازنویسی‌شده) |"));
        assert!(md.contains("|---|---:|---:|---:|"));
        assert!(md.contains("| زمان اجرا (ms) | 85.200 | 2.100 | 1.250 |"));
        assert!(md.contains("| هزینه کل | 2100.00 | 90.00 | 42.50 |"));
        assert!(md.contains("| بلاک‌های کش (Hit) | 50 | 25 | 12 |"));
        assert!(md.contains("| بلاک‌های خوانده‌شده (Read) | 900 | 5 | 0 |"));
        assert!(md.contains("| نوع اسکن | Seq Scan | Index Scan | Index Only Scan |"));
    }

    #[test]
    fn render_markdown_report_should_handle_baseline_en_and_3col_fa_without_indexes() {
        let mut analysis = sample_analysis(Lang::En);
        analysis.recommendation.suggested_indexes.clear();
        analysis.recommendation.optimized_query = None;
        let md_en = render_markdown_report(&analysis, None, Lang::En);
        assert!(md_en.contains("_No new indexes suggested._"));
        assert!(md_en.contains("## Baseline Metrics"));
        assert!(md_en.contains("| Metric | Value |"));
        assert!(!md_en.contains("## Rewritten Query"));

        let benchmark_fa = sample_benchmark(&analysis);
        let md_fa = render_markdown_report(&analysis, Some(&benchmark_fa), Lang::Fa);
        assert!(md_fa.contains("_ایندکس جدیدی پیشنهاد نشده است._"));
        assert!(md_fa.contains("| شاخص | قبل | بعد (ایندکس‌ها) |"));
        assert!(!md_fa.contains("بعد (کوئری بازنویسی‌شده)"));
    }

    #[test]
    fn render_markdown_report_should_trim_sql_blocks_and_render_dash_on_empty_scans() {
        let mut analysis = sample_analysis(Lang::En);
        analysis.baseline.scan_types.clear();
        analysis.recommendation.suggested_indexes[0].ddl =
            "  CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);  \n"
                .to_string();
        analysis.recommendation.optimized_query =
            Some("\n  SELECT id FROM orders WHERE status = 'paid' \n".to_string());

        let md = render_markdown_report(&analysis, None, Lang::En);
        assert!(md.contains("| Scan Types | — |"));
        assert!(md.contains(
            "```sql\nCREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);\n```"
        ));
        assert!(md.contains("```sql\nSELECT id FROM orders WHERE status = 'paid'\n```"));
    }
}
