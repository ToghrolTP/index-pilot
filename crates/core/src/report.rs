use std::fmt::Write as _;

use chrono::Utc;

use crate::models::{AnalysisResult, BenchmarkReport, Lang, PlanMetrics};

fn write_table(out: &mut String, headers: &[&str], rows: &[(&str, Vec<String>)]) {
    let _ = writeln!(out, "| {} |", headers.join(" | "));
    let sep = headers
        .iter()
        .enumerate()
        .map(|(i, _)| if i == 0 { "---" } else { "---:" })
        .collect::<Vec<_>>()
        .join("|");
    let _ = writeln!(out, "|{sep}|");
    for (label, cells) in rows {
        let _ = writeln!(out, "| {label} | {} |", cells.join(" | "));
    }
}

fn metrics_rows(lang: Lang, plans: &[&PlanMetrics]) -> Vec<(&'static str, Vec<String>)> {
    let (exec, cost, hit, read, scans) = match lang {
        Lang::En => (
            "Execution Time (ms)",
            "Total Cost",
            "Shared Hit Blocks",
            "Shared Read Blocks",
            "Scan Types",
        ),
        Lang::Fa => (
            "زمان اجرا (ms)",
            "هزینه کل",
            "بلاک‌های کش (Hit)",
            "بلاک‌های خوانده‌شده (Read)",
            "نوع اسکن",
        ),
    };

    vec![
        (
            exec,
            plans
                .iter()
                .map(|p| format!("{:.3}", p.execution_time_ms))
                .collect(),
        ),
        (
            cost,
            plans
                .iter()
                .map(|p| format!("{:.2}", p.total_cost))
                .collect(),
        ),
        (
            hit,
            plans
                .iter()
                .map(|p| p.shared_hit_blocks.to_string())
                .collect(),
        ),
        (
            read,
            plans
                .iter()
                .map(|p| p.shared_read_blocks.to_string())
                .collect(),
        ),
        (
            scans,
            plans
                .iter()
                .map(|p| {
                    if p.scan_types.is_empty() {
                        "—".to_string()
                    } else {
                        p.scan_types.join(", ")
                    }
                })
                .collect(),
        ),
    ]
}

/// Render an English (`en`) or Persian (`fa`) Markdown optimization report.
pub fn render_markdown_report(
    analysis: &AnalysisResult,
    benchmark: Option<&BenchmarkReport>,
    lang: Lang,
) -> String {
    let ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    let fa = lang == Lang::Fa;
    let mut out = String::new();

    if fa {
        let _ = writeln!(out, "# گزارش بهینه‌سازی کوئری PostgreSQL — Index Pilot\n");
        let _ = writeln!(out, "- **زمان تولید:** `{ts}`");
        let _ = writeln!(
            out,
            "- **سرویس هوش مصنوعی:** `{}`",
            analysis.recommendation.provider_used
        );
        let _ = writeln!(out, "- **زبان گزارش:** `{}`\n", lang.as_code());
        let _ = writeln!(
            out,
            "## کوئری اصلی\n\n```sql\n{}\n```\n",
            analysis.query.trim()
        );
        let _ = writeln!(
            out,
            "## خلاصه گلوگاه‌های اجرایی\n\n{}\n",
            analysis.recommendation.bottleneck_summary
        );
        let _ = writeln!(out, "## ایندکس‌های پیشنهادی\n");
    } else {
        let _ = writeln!(out, "# Index Pilot — PostgreSQL Optimization Report\n");
        let _ = writeln!(out, "- **Generated:** {ts}");
        let _ = writeln!(
            out,
            "- **AI Provider:** `{}`",
            analysis.recommendation.provider_used
        );
        let _ = writeln!(out, "- **Language:** `{}`\n", lang.as_code());
        let _ = writeln!(
            out,
            "## Original Query\n\n```sql\n{}\n```\n",
            analysis.query.trim()
        );
        let _ = writeln!(
            out,
            "## Bottleneck Summary\n\n{}\n",
            analysis.recommendation.bottleneck_summary
        );
        let _ = writeln!(out, "## Suggested Indexes\n");
    }

    if analysis.recommendation.suggested_indexes.is_empty() {
        let msg = if fa {
            "_ایندکس جدیدی پیشنهاد نشده است._"
        } else {
            "_No new indexes suggested._"
        };
        let _ = writeln!(out, "{msg}\n");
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
        let heading = if fa {
            "## کوئری بازنویسی‌شده"
        } else {
            "## Rewritten Query"
        };
        let _ = writeln!(out, "{heading}\n\n```sql\n{}\n```\n", opt_sql.trim());
    }

    if let Some(bench) = benchmark {
        if fa {
            let _ = writeln!(out, "## مقایسه عملکرد قبل و بعد\n");
            let _ = writeln!(
                out,
                "**بهبود سرعت:** `{:.2}x` سریع‌تر (`-{:.1}%` زمان اجرا، `-{:.1}%` هزینه، `-{:.1}%` خواندن دیسک)\n",
                bench.speedup.execution_time_speedup,
                bench.speedup.execution_time_reduction_pct,
                bench.speedup.cost_reduction_pct,
                bench.speedup.shared_read_reduction_pct,
            );
        } else {
            let _ = writeln!(out, "## Before vs. After Benchmark\n");
            let _ = writeln!(
                out,
                "**Speedup:** `{:.2}x` faster (`-{:.1}%` execution time, `-{:.1}%` cost, `-{:.1}%` shared reads)\n",
                bench.speedup.execution_time_speedup,
                bench.speedup.execution_time_reduction_pct,
                bench.speedup.cost_reduction_pct,
                bench.speedup.shared_read_reduction_pct,
            );
        }

        let mut headers = if fa {
            vec!["شاخص", "قبل", "بعد (ایندکس‌ها)"]
        } else {
            vec!["Metric", "Before", "After (Indexes)"]
        };
        let mut plans = vec![&bench.before, &bench.after];
        if let Some(after_opt) = &bench.after_optimized {
            headers.push(if fa {
                "بعد (کوئری بازنویسی‌شده)"
            } else {
                "After (Rewritten SQL)"
            });
            plans.push(after_opt);
        }
        write_table(&mut out, &headers, &metrics_rows(lang, &plans));
    } else {
        let (heading, headers) = if fa {
            ("## شاخص‌های پایه (قبل از ایندکس)", vec!["شاخص", "مقدار"])
        } else {
            ("## Baseline Metrics", vec!["Metric", "Value"])
        };
        let _ = writeln!(out, "{heading}\n");
        write_table(
            &mut out,
            &headers,
            &metrics_rows(lang, &[&analysis.baseline]),
        );
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AiRecommendation, SpeedupSummary, SuggestedIndex};
    use serde_json::json;

    fn sample(lang: Lang) -> (AnalysisResult, BenchmarkReport) {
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
                lang,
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
        (analysis, bench)
    }

    #[test]
    fn renders_english_and_persian_reports() {
        let (en_a, en_b) = sample(Lang::En);
        let en = render_markdown_report(&en_a, Some(&en_b), Lang::En);
        assert!(en.contains("# Index Pilot") && en.contains("40.00x"));

        let (fa_a, _) = sample(Lang::Fa);
        let fa = render_markdown_report(&fa_a, None, Lang::Fa);
        assert!(fa.contains("گزارش بهینه‌سازی") && fa.contains("شاخص‌های پایه"));
    }
}
