use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Bar, BarChart, BarGroup, Block, Borders, Cell, Clear, List, ListItem, Paragraph, Row, Table,
    Wrap,
};

use crate::app::{App, FocusPane, InputMode};
use crate::theme;

pub fn render(frame: &mut Frame<'_>, app: &mut App<'_>) {
    let area = frame.area();
    frame.render_widget(Block::default().style(theme::base()), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(12), Constraint::Length(2)])
        .split(area);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(28), Constraint::Percentage(72)])
        .split(root[0]);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(columns[0]);

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(28),
            Constraint::Percentage(38),
            Constraint::Percentage(34),
        ])
        .split(columns[1]);

    render_presets(frame, app, left[0]);
    render_tables(frame, app, left[1]);
    render_sql_editor(frame, app, right[0]);
    render_ai_analysis(frame, app, right[1]);
    render_metrics_and_chart(frame, app, right[2]);
    render_footer(frame, app, root[1]);

    if app.mode == InputMode::ExportPrompt {
        render_export_modal(frame, area);
    }
}

fn pane_block(title: &str, focused: bool) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border(focused))
        .style(theme::base())
        .title(Span::styled(format!(" {title} "), theme::title(focused)))
}

fn render_presets(frame: &mut Frame<'_>, app: &mut App<'_>, area: Rect) {
    let focused = app.focus == FocusPane::Presets;
    let items: Vec<ListItem<'_>> = app
        .presets
        .iter()
        .map(|p| {
            ListItem::new(vec![
                Line::from(Span::styled(
                    p.title.as_str(),
                    Style::default().fg(theme::FG1),
                )),
                Line::from(Span::styled(p.description.as_str(), theme::muted())),
            ])
        })
        .collect();

    let list = List::new(items)
        .block(pane_block("Preset Slow Queries [Enter]", focused))
        .highlight_style(theme::selected())
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(list, area, &mut app.preset_state);
}

fn format_compact_rows(rows: i64) -> String {
    let n = rows.max(0);
    if n >= 1_000_000 {
        if n % 1_000_000 == 0 {
            format!("~{}M", n / 1_000_000)
        } else {
            format!("~{:.1}M", n as f64 / 1_000_000.0)
        }
    } else if n >= 1_000 {
        format!("~{}k", n / 1_000)
    } else {
        format!("~{n}")
    }
}

fn render_tables(frame: &mut Frame<'_>, app: &mut App<'_>, area: Rect) {
    let focused = app.focus == FocusPane::Tables;
    let items: Vec<ListItem<'_>> = if app.schema.tables.is_empty() {
        vec![ListItem::new(Span::styled(
            "No tables found. Press 's' to seed DB.",
            theme::muted(),
        ))]
    } else {
        app.schema
            .tables
            .iter()
            .map(|t| {
                let opt_count = t.indexes.iter().filter(|i| i.is_optimizer_managed).count();
                let mut spans = vec![
                    Span::styled(
                        t.name.as_str(),
                        Style::default()
                            .fg(theme::BLUE)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {} ", format_compact_rows(t.estimated_rows)),
                        theme::muted(),
                    ),
                ];
                if opt_count > 0 {
                    spans.push(Span::styled(
                        format!("[{}", t.indexes.len()),
                        Style::default().fg(theme::FG4),
                    ));
                    spans.push(Span::styled(
                        format!(" +{opt_count} opt"),
                        Style::default()
                            .fg(theme::GREEN)
                            .add_modifier(Modifier::BOLD),
                    ));
                    spans.push(Span::styled("]", Style::default().fg(theme::FG4)));
                } else {
                    spans.push(Span::styled(
                        format!("[{} idx]", t.indexes.len()),
                        Style::default().fg(theme::FG4),
                    ));
                }
                ListItem::new(Line::from(spans))
            })
            .collect()
    };

    let list = List::new(items)
        .block(pane_block("DB Tables & Row Counts", focused))
        .highlight_style(theme::selected())
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(list, area, &mut app.table_state);
}

fn render_sql_editor(frame: &mut Frame<'_>, app: &mut App<'_>, area: Rect) {
    let focused = app.focus == FocusPane::SqlEditor;
    let mode_tag = match app.mode {
        InputMode::Insert => "[INSERT - Esc to exit]",
        _ => "[NORMAL - i to edit]",
    };
    let border_style = if app.mode == InputMode::Insert {
        Style::default()
            .fg(theme::YELLOW)
            .add_modifier(Modifier::BOLD)
    } else {
        theme::border(focused)
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .style(theme::base())
        .title(Span::styled(
            format!(" SQL Editor {mode_tag} "),
            if app.mode == InputMode::Insert {
                Style::default()
                    .fg(theme::YELLOW)
                    .add_modifier(Modifier::BOLD)
            } else {
                theme::title(focused)
            },
        ));

    app.sql_editor.set_block(block);
    frame.render_widget(&app.sql_editor, area);
}

fn render_ai_analysis(frame: &mut Frame<'_>, app: &App<'_>, area: Rect) {
    let focused = app.focus == FocusPane::AiAnalysis;
    let lines: Vec<Line<'_>> = match &app.analysis {
        None => vec![
            Line::from(Span::styled(
                "No analysis yet.",
                Style::default().fg(theme::FG4),
            )),
            Line::from(Span::styled(
                "Select a preset (Enter) or edit SQL ('i'), then press 'r' to run EXPLAIN ANALYZE + AI Index Advisor.",
                theme::muted(),
            )),
        ],
        Some(analysis) => {
            let rec = &analysis.recommendation;
            let mut out = vec![
                Line::from(vec![
                    Span::styled(
                        "Provider: ",
                        Style::default()
                            .fg(theme::PURPLE)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(rec.provider_used.as_str(), Style::default().fg(theme::FG1)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "Bottleneck Summary:",
                    Style::default()
                        .fg(theme::YELLOW)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    rec.bottleneck_summary.as_str(),
                    Style::default().fg(theme::FG1),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Suggested Indexes:",
                    Style::default()
                        .fg(theme::GREEN)
                        .add_modifier(Modifier::BOLD),
                )),
            ];

            if rec.suggested_indexes.is_empty() {
                out.push(Line::from(Span::styled(
                    "  (No additional indexes recommended)",
                    theme::muted(),
                )));
            } else {
                for idx in &rec.suggested_indexes {
                    out.push(Line::from(Span::styled(
                        format!("  {}", idx.ddl),
                        Style::default()
                            .fg(theme::BLUE)
                            .add_modifier(Modifier::BOLD),
                    )));
                    if !idx.rationale.is_empty() {
                        out.push(Line::from(Span::styled(
                            format!("    → {}", idx.rationale),
                            theme::muted(),
                        )));
                    }
                }
            }

            if let Some(opt_sql) = &rec.optimized_query {
                out.push(Line::from(""));
                out.push(Line::from(Span::styled(
                    "Rewritten SQL:",
                    Style::default()
                        .fg(theme::ORANGE)
                        .add_modifier(Modifier::BOLD),
                )));
                for line in opt_sql.lines() {
                    out.push(Line::from(Span::styled(
                        format!("  {line}"),
                        Style::default().fg(theme::FG1),
                    )));
                }
            }

            out
        }
    };

    let paragraph = Paragraph::new(lines)
        .block(pane_block(
            "AI Analysis & Suggestions [j/k scroll]",
            focused,
        ))
        .wrap(Wrap { trim: false })
        .scroll((app.ai_scroll, 0));

    frame.render_widget(paragraph, area);
}

fn render_metrics_and_chart(frame: &mut Frame<'_>, app: &App<'_>, area: Rect) {
    let focused = app.focus == FocusPane::Metrics;
    let outer = pane_block("Before vs. After Metrics", focused);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(inner);

    // Left: Metrics Table
    let (before_opt, after_opt, rewritten_opt, speedup_line) = match (&app.benchmark, &app.analysis)
    {
        (Some(bench), _) => {
            let line = format!(
                "Speedup: {:.2}x ({:+.1}% time, {:+.1}% cost)",
                bench.speedup.execution_time_speedup,
                -bench.speedup.execution_time_reduction_pct,
                -bench.speedup.cost_reduction_pct
            );
            (
                Some(&bench.before),
                Some(&bench.after),
                bench.after_optimized.as_ref(),
                Some(line),
            )
        }
        (None, Some(analysis)) => (Some(&analysis.baseline), None, None, None),
        (None, None) => (None, None, None, None),
    };

    let fmt_ms = |m: Option<&index_pilot_core::models::PlanMetrics>| {
        m.map(|v| format!("{:.2} ms", v.execution_time_ms))
            .unwrap_or_else(|| "—".to_string())
    };
    let fmt_cost = |m: Option<&index_pilot_core::models::PlanMetrics>| {
        m.map(|v| format!("{:.1}", v.total_cost))
            .unwrap_or_else(|| "—".to_string())
    };
    let fmt_hit = |m: Option<&index_pilot_core::models::PlanMetrics>| {
        m.map(|v| v.shared_hit_blocks.to_string())
            .unwrap_or_else(|| "—".to_string())
    };
    let fmt_read = |m: Option<&index_pilot_core::models::PlanMetrics>| {
        m.map(|v| v.shared_read_blocks.to_string())
            .unwrap_or_else(|| "—".to_string())
    };
    let fmt_scans = |m: Option<&index_pilot_core::models::PlanMetrics>| {
        m.map(|v| {
            if v.scan_types.is_empty() {
                "—".to_string()
            } else {
                v.scan_types.join(", ")
            }
        })
        .unwrap_or_else(|| "—".to_string())
    };

    let table_areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(1)])
        .split(split[0]);

    let header = Row::new(vec![
        Cell::from("Metric").style(Style::default().fg(theme::FG4).add_modifier(Modifier::BOLD)),
        Cell::from("Before").style(Style::default().fg(theme::RED).add_modifier(Modifier::BOLD)),
        Cell::from("After").style(
            Style::default()
                .fg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Cell::from("Rewritten").style(
            Style::default()
                .fg(theme::BLUE)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let rows = vec![
        Row::new(vec![
            Cell::from("Exec Time"),
            Cell::from(fmt_ms(before_opt)),
            Cell::from(fmt_ms(after_opt)),
            Cell::from(fmt_ms(rewritten_opt)),
        ]),
        Row::new(vec![
            Cell::from("Total Cost"),
            Cell::from(fmt_cost(before_opt)),
            Cell::from(fmt_cost(after_opt)),
            Cell::from(fmt_cost(rewritten_opt)),
        ]),
        Row::new(vec![
            Cell::from("Shared Hit"),
            Cell::from(fmt_hit(before_opt)),
            Cell::from(fmt_hit(after_opt)),
            Cell::from(fmt_hit(rewritten_opt)),
        ]),
        Row::new(vec![
            Cell::from("Shared Read"),
            Cell::from(fmt_read(before_opt)),
            Cell::from(fmt_read(after_opt)),
            Cell::from(fmt_read(rewritten_opt)),
        ]),
        Row::new(vec![
            Cell::from("Scan Types"),
            Cell::from(fmt_scans(before_opt)),
            Cell::from(fmt_scans(after_opt)),
            Cell::from(fmt_scans(rewritten_opt)),
        ]),
    ];

    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Min(10),
            Constraint::Min(10),
            Constraint::Min(10),
        ],
    )
    .header(header)
    .style(theme::base());

    frame.render_widget(table, table_areas[0]);

    if let Some(summary) = speedup_line {
        let banner = Paragraph::new(Span::styled(
            summary,
            Style::default()
                .fg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        ));
        frame.render_widget(banner, table_areas[1]);
    }

    // Right: BarChart (values in 0.1ms units so sub-ms post-index runs stay visible)
    let to_tenth_ms =
        |ms: f64| -> u64 { ((ms * 10.0).round() as u64).max(if ms > 0.0 { 1 } else { 0 }) };
    let mut bars = Vec::new();
    if let Some(b) = before_opt {
        bars.push(
            Bar::default()
                .label(Line::from("Before"))
                .value(to_tenth_ms(b.execution_time_ms))
                .text_value(format!("{:.1}ms", b.execution_time_ms))
                .style(Style::default().fg(theme::RED)),
        );
    }
    if let Some(a) = after_opt {
        bars.push(
            Bar::default()
                .label(Line::from("After"))
                .value(to_tenth_ms(a.execution_time_ms))
                .text_value(format!("{:.1}ms", a.execution_time_ms))
                .style(Style::default().fg(theme::GREEN)),
        );
    }
    if let Some(o) = rewritten_opt {
        bars.push(
            Bar::default()
                .label(Line::from("OptSQL"))
                .value(to_tenth_ms(o.execution_time_ms))
                .text_value(format!("{:.1}ms", o.execution_time_ms))
                .style(Style::default().fg(theme::BLUE)),
        );
    }

    if bars.is_empty() {
        let placeholder = Paragraph::new(Span::styled(
            "Run 'r' then 'a' to plot Before vs. After execution time.",
            theme::muted(),
        ))
        .wrap(Wrap { trim: true });
        frame.render_widget(placeholder, split[1]);
    } else {
        let chart = BarChart::default()
            .block(
                Block::default()
                    .borders(Borders::LEFT)
                    .border_style(Style::default().fg(theme::BG2))
                    .title(Span::styled(" Exec Time (ms) ", theme::muted())),
            )
            .data(BarGroup::default().bars(&bars))
            .bar_width(9)
            .bar_gap(2)
            .value_style(Style::default().fg(theme::FG1).add_modifier(Modifier::BOLD))
            .label_style(Style::default().fg(theme::FG4));
        frame.render_widget(chart, split[1]);
    }
}

fn render_footer(frame: &mut Frame<'_>, app: &App<'_>, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let db_style = if app.db_connected {
        Style::default()
            .fg(theme::GREEN)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::RED).add_modifier(Modifier::BOLD)
    };

    let mut status_spans = vec![
        Span::styled(" DB: ", theme::muted()),
        Span::styled(app.db_status.as_str(), db_style),
        Span::styled(" │ LLM: ", theme::muted()),
        Span::styled(
            app.llm_status.as_str(),
            Style::default()
                .fg(theme::PURPLE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", theme::muted()),
    ];

    if let Some(busy) = &app.busy {
        status_spans.push(Span::styled(
            format!("{} {busy}", app.spinner_char()),
            Style::default()
                .fg(theme::YELLOW)
                .add_modifier(Modifier::BOLD),
        ));
    } else {
        let msg_style = if app.status_is_error {
            Style::default().fg(theme::RED)
        } else {
            Style::default().fg(theme::FG1)
        };
        status_spans.push(Span::styled(app.status_message.as_str(), msg_style));
    }

    frame.render_widget(
        Paragraph::new(Line::from(status_spans)).style(Style::default().bg(theme::BG1)),
        rows[0],
    );

    let keys = Line::from(vec![
        Span::styled(
            " Tab",
            Style::default()
                .fg(theme::ORANGE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Pane ", theme::muted()),
        Span::styled(
            "j/k",
            Style::default()
                .fg(theme::ORANGE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Nav ", theme::muted()),
        Span::styled(
            "i/Esc",
            Style::default()
                .fg(theme::ORANGE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Edit SQL ", theme::muted()),
        Span::styled(
            "r",
            Style::default()
                .fg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Analyze ", theme::muted()),
        Span::styled(
            "a",
            Style::default()
                .fg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Apply&Bench ", theme::muted()),
        Span::styled(
            "d",
            Style::default().fg(theme::RED).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Rollback ", theme::muted()),
        Span::styled(
            "s",
            Style::default()
                .fg(theme::BLUE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Seed DB ", theme::muted()),
        Span::styled(
            "e",
            Style::default()
                .fg(theme::PURPLE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Export MD ", theme::muted()),
        Span::styled(
            "q",
            Style::default().fg(theme::RED).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Quit", theme::muted()),
    ]);
    frame.render_widget(Paragraph::new(keys).style(theme::base()), rows[1]);
}

fn render_export_modal(frame: &mut Frame<'_>, area: Rect) {
    let width = 62.min(area.width.saturating_sub(4));
    let height = 7.min(area.height.saturating_sub(2));
    let popup = Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    };

    frame.render_widget(Clear, popup);
    let text = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  [1 / e] ",
                Style::default()
                    .fg(theme::GREEN)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("English (instant from current analysis)", theme::base()),
        ]),
        Line::from(vec![
            Span::styled(
                "  [2 / f] ",
                Style::default()
                    .fg(theme::PURPLE)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("Persian / Fa (requests Persian AI summary)", theme::base()),
        ]),
        Line::from(""),
        Line::from(Span::styled("  [Esc] Cancel", theme::muted())),
    ];

    let modal = Paragraph::new(text).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(
                Style::default()
                    .fg(theme::YELLOW)
                    .add_modifier(Modifier::BOLD),
            )
            .style(Style::default().bg(theme::BG1).fg(theme::FG1))
            .title(Span::styled(
                " Export Markdown Report ",
                Style::default()
                    .fg(theme::YELLOW)
                    .add_modifier(Modifier::BOLD),
            )),
    );
    frame.render_widget(modal, popup);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::{WorkerCmd, WorkerEvent};
    use index_pilot_core::models::{
        AiRecommendation, AnalysisResult, BenchmarkReport, IndexInfo, Lang, PlanMetrics,
        SchemaContext, SpeedupSummary, SuggestedIndex, TableSchema,
    };
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use tokio::sync::mpsc::unbounded_channel;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buf = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                text.push_str(buf[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    #[test]
    fn render_should_draw_all_panes_and_export_modal_without_panicking() {
        let (cmd_tx, _cmd_rx) = unbounded_channel::<WorkerCmd>();
        let (_evt_tx, evt_rx) = unbounded_channel::<WorkerEvent>();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        let before = PlanMetrics {
            execution_time_ms: 120.0,
            planning_time_ms: 0.4,
            total_cost: 3000.0,
            startup_cost: 0.0,
            actual_rows: 50,
            shared_hit_blocks: 100,
            shared_read_blocks: 850,
            scan_types: vec!["Seq Scan".to_string()],
            raw_plan: Default::default(),
        };
        let after = PlanMetrics {
            execution_time_ms: 3.0,
            planning_time_ms: 0.2,
            total_cost: 120.0,
            startup_cost: 0.3,
            actual_rows: 50,
            shared_hit_blocks: 20,
            shared_read_blocks: 4,
            scan_types: vec!["Index Scan".to_string()],
            raw_plan: Default::default(),
        };
        app.analysis = Some(AnalysisResult {
            query: app.current_sql(),
            baseline: before.clone(),
            recommendation: AiRecommendation {
                lang: Lang::En,
                provider_used: "ollama (qwen2.5-coder:7b)".to_string(),
                bottleneck_summary: "Seq scan bottleneck".to_string(),
                suggested_indexes: vec![SuggestedIndex {
                    name: "idx_opt_orders_status".to_string(),
                    table: "orders".to_string(),
                    ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);"
                        .to_string(),
                    rationale: "Avoids seq scan".to_string(),
                }],
                optimized_query: None,
            },
        });
        app.benchmark = Some(BenchmarkReport {
            query: app.current_sql(),
            applied_indexes: vec![],
            before,
            after,
            speedup: SpeedupSummary {
                execution_time_speedup: 40.0,
                execution_time_reduction_pct: 97.5,
                cost_reduction_pct: 96.0,
                shared_read_reduction_pct: 99.5,
            },
            optimized_query: None,
            after_optimized: None,
            optimized_speedup: None,
        });

        app.schema = SchemaContext {
            tables: vec![
                TableSchema {
                    name: "orders".to_string(),
                    estimated_rows: 80_000,
                    columns: vec![],
                    indexes: vec![IndexInfo {
                        table_name: "orders".to_string(),
                        index_name: "idx_opt_orders_status".to_string(),
                        definition: "CREATE INDEX ...".to_string(),
                        is_optimizer_managed: true,
                    }],
                },
                TableSchema {
                    name: "order_items".to_string(),
                    estimated_rows: 120_000,
                    columns: vec![],
                    indexes: vec![
                        IndexInfo {
                            table_name: "order_items".to_string(),
                            index_name: "order_items_pkey".to_string(),
                            definition: "CREATE UNIQUE INDEX ...".to_string(),
                            is_optimizer_managed: false,
                        },
                        IndexInfo {
                            table_name: "order_items".to_string(),
                            index_name: "idx_opt_order_items_order_id".to_string(),
                            definition: "CREATE INDEX ...".to_string(),
                            is_optimizer_managed: true,
                        },
                        IndexInfo {
                            table_name: "order_items".to_string(),
                            index_name: "idx_opt_order_items_product_id".to_string(),
                            definition: "CREATE INDEX ...".to_string(),
                            is_optimizer_managed: true,
                        },
                    ],
                },
                TableSchema {
                    name: "products".to_string(),
                    estimated_rows: 5_000,
                    columns: vec![],
                    indexes: vec![IndexInfo {
                        table_name: "products".to_string(),
                        index_name: "products_pkey".to_string(),
                        definition: "CREATE UNIQUE INDEX ...".to_string(),
                        is_optimizer_managed: false,
                    }],
                },
            ],
        };

        let backend = TestBackend::new(140, 42);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal.draw(|f| render(f, &mut app)).expect("draw main");
        let screen = buffer_text(&terminal);
        assert!(screen.contains("Preset Slow Queries"));
        assert!(screen.contains("SQL Editor"));
        assert!(screen.contains("AI Analysis"));
        assert!(screen.contains("Before vs. After"));
        assert!(screen.contains("Speedup: 40.00x"));
        assert!(screen.contains("orders ~80k [1 +1 opt]"));
        assert!(screen.contains("order_items ~120k [3 +2 opt]"));
        assert!(screen.contains("products ~5k [1 idx]"));
        assert!(screen.contains("+1 opt"));

        app.mode = InputMode::ExportPrompt;
        terminal.draw(|f| render(f, &mut app)).expect("draw modal");
        let modal_screen = buffer_text(&terminal);
        assert!(modal_screen.contains("Export Markdown Report"));

        let narrow_backend = TestBackend::new(120, 42);
        let mut narrow_terminal = Terminal::new(narrow_backend).expect("narrow terminal");
        app.mode = InputMode::Normal;
        narrow_terminal
            .draw(|f| render(f, &mut app))
            .expect("draw narrow");
        let narrow_screen = buffer_text(&narrow_terminal);
        assert!(narrow_screen.contains("orders ~80k [1 +1 opt]"));
        assert!(narrow_screen.contains("order_items ~120k [3 +2 opt]"));
    }

    #[test]
    fn render_should_handle_empty_state_insert_mode_and_rewritten_sql_without_panicking() {
        let (cmd_tx, _cmd_rx) = unbounded_channel::<WorkerCmd>();
        let (_evt_tx, evt_rx) = unbounded_channel::<WorkerEvent>();
        let mut app = App::new(cmd_tx, evt_rx);

        let backend = TestBackend::new(180, 42);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal.draw(|f| render(f, &mut app)).expect("draw empty");
        let empty_screen = buffer_text(&terminal);
        assert!(empty_screen.contains("No tables found."));
        assert!(empty_screen.contains("No analysis yet."));
        assert!(empty_screen.contains("Connecting to PostgreSQL..."));

        app.busy = None;
        app.db_connected = true;
        app.db_status = "Connected".to_string();
        app.mode = InputMode::Insert;
        app.focus = FocusPane::SqlEditor;
        app.schema = SchemaContext {
            tables: vec![TableSchema {
                name: "orders".to_string(),
                estimated_rows: 150_000,
                columns: vec![],
                indexes: vec![IndexInfo {
                    table_name: "orders".to_string(),
                    index_name: "idx_opt_orders_status".to_string(),
                    definition: "CREATE INDEX ...".to_string(),
                    is_optimizer_managed: true,
                }],
            }],
        };

        let before = PlanMetrics {
            execution_time_ms: 80.0,
            planning_time_ms: 0.3,
            total_cost: 2000.0,
            startup_cost: 0.0,
            actual_rows: 10,
            shared_hit_blocks: 50,
            shared_read_blocks: 400,
            scan_types: vec![],
            raw_plan: Default::default(),
        };
        let after = PlanMetrics {
            execution_time_ms: 2.0,
            planning_time_ms: 0.1,
            total_cost: 50.0,
            startup_cost: 0.1,
            actual_rows: 10,
            shared_hit_blocks: 10,
            shared_read_blocks: 0,
            scan_types: vec!["Index Scan".to_string()],
            raw_plan: Default::default(),
        };
        let opt = PlanMetrics {
            execution_time_ms: 0.4,
            planning_time_ms: 0.1,
            total_cost: 12.0,
            startup_cost: 0.1,
            actual_rows: 10,
            shared_hit_blocks: 5,
            shared_read_blocks: 0,
            scan_types: vec!["Index Only Scan".to_string()],
            raw_plan: Default::default(),
        };

        app.analysis = Some(AnalysisResult {
            query: app.current_sql(),
            baseline: before.clone(),
            recommendation: AiRecommendation {
                lang: Lang::En,
                provider_used: "openai (gpt-4o-mini)".to_string(),
                bottleneck_summary: "Unindexed predicate".to_string(),
                suggested_indexes: vec![],
                optimized_query: Some("SELECT id FROM orders WHERE status = 'paid';".to_string()),
            },
        });
        app.benchmark = Some(BenchmarkReport {
            query: app.current_sql(),
            applied_indexes: vec![],
            before,
            after,
            speedup: SpeedupSummary {
                execution_time_speedup: 40.0,
                execution_time_reduction_pct: 97.5,
                cost_reduction_pct: 97.5,
                shared_read_reduction_pct: 100.0,
            },
            optimized_query: Some("SELECT id FROM orders WHERE status = 'paid';".to_string()),
            after_optimized: Some(opt),
            optimized_speedup: None,
        });

        terminal
            .draw(|f| render(f, &mut app))
            .expect("draw populated");
        let populated = buffer_text(&terminal);
        assert!(populated.contains("[INSERT - Esc to exit]"));
        assert!(populated.contains("+1 opt"));
        assert!(populated.contains("Rewritten SQL:"));
        assert!(populated.contains("OptSQL"));
    }

    #[test]
    fn format_compact_rows_should_format_small_thousands_and_millions_compactly() {
        assert_eq!(format_compact_rows(-1), "~0");
        assert_eq!(format_compact_rows(0), "~0");
        assert_eq!(format_compact_rows(42), "~42");
        assert_eq!(format_compact_rows(999), "~999");
        assert_eq!(format_compact_rows(5_000), "~5k");
        assert_eq!(format_compact_rows(25_000), "~25k");
        assert_eq!(format_compact_rows(80_000), "~80k");
        assert_eq!(format_compact_rows(120_000), "~120k");
        assert_eq!(format_compact_rows(1_000_000), "~1M");
        assert_eq!(format_compact_rows(1_500_000), "~1.5M");
    }
}
