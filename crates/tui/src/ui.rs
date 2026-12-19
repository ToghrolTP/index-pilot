use index_pilot_core::models::PlanMetrics;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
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
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(28), Constraint::Percentage(72)])
        .split(root[0]);
    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(cols[0]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(28),
            Constraint::Percentage(38),
            Constraint::Percentage(34),
        ])
        .split(cols[1]);

    render_presets(frame, app, left[0]);
    render_tables(frame, app, left[1]);
    render_sql_editor(frame, app, right[0]);
    render_ai_analysis(frame, app, right[1]);
    render_metrics(frame, app, right[2]);
    render_footer(frame, app, root[1]);

    if app.mode == InputMode::ExportPrompt {
        render_export_modal(frame, area);
    }
}

fn pane_block(title: &str, focused: bool) -> Block<'_> {
    let style = if focused {
        theme::bold(theme::ORANGE)
    } else {
        theme::muted()
    };
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border(focused))
        .style(theme::base())
        .title(Span::styled(format!(" {title} "), style))
}

fn compact_rows(rows: i64) -> String {
    let n = rows.max(0);
    if n >= 1_000_000 {
        format!("~{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("~{}k", n / 1_000)
    } else {
        format!("~{n}")
    }
}

fn render_presets(frame: &mut Frame<'_>, app: &mut App<'_>, area: Rect) {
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
        .block(pane_block(
            "Presets [Enter]",
            app.focus == FocusPane::Presets,
        ))
        .highlight_style(theme::selected())
        .highlight_symbol("▶ ");
    frame.render_stateful_widget(list, area, &mut app.preset_state);
}

fn render_tables(frame: &mut Frame<'_>, app: &mut App<'_>, area: Rect) {
    let items: Vec<ListItem<'_>> = if app.schema.tables.is_empty() {
        vec![ListItem::new(Span::styled(
            "No tables. Press 's' to seed.",
            theme::muted(),
        ))]
    } else {
        app.schema
            .tables
            .iter()
            .map(|t| {
                let opt = t.indexes.iter().filter(|i| i.is_optimizer_managed).count();
                let mut spans = vec![
                    Span::styled(t.name.as_str(), theme::bold(theme::BLUE)),
                    Span::styled(
                        format!(
                            " {} [{} idx",
                            compact_rows(t.estimated_rows),
                            t.indexes.len()
                        ),
                        theme::muted(),
                    ),
                ];
                if opt > 0 {
                    spans.push(Span::styled(
                        format!(" +{opt} opt"),
                        theme::bold(theme::GREEN),
                    ));
                }
                spans.push(Span::styled("]", theme::muted()));
                ListItem::new(Line::from(spans))
            })
            .collect()
    };
    let list = List::new(items)
        .block(pane_block("Tables", app.focus == FocusPane::Tables))
        .highlight_style(theme::selected())
        .highlight_symbol("▸ ");
    frame.render_stateful_widget(list, area, &mut app.table_state);
}

fn render_sql_editor(frame: &mut Frame<'_>, app: &mut App<'_>, area: Rect) {
    let inserting = app.mode == InputMode::Insert;
    let title = if inserting {
        " SQL Editor [INSERT - Esc] "
    } else {
        " SQL Editor [i to edit] "
    };
    let border = if inserting {
        theme::bold(theme::YELLOW)
    } else {
        theme::border(app.focus == FocusPane::SqlEditor)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .style(theme::base())
        .title(Span::styled(title, border));
    app.sql_editor.set_block(block);
    frame.render_widget(&app.sql_editor, area);
}

fn render_ai_analysis(frame: &mut Frame<'_>, app: &App<'_>, area: Rect) {
    let lines: Vec<Line<'_>> = match &app.analysis {
        None => vec![Line::from(Span::styled(
            "Press 'r' to run EXPLAIN ANALYZE and ask the AI advisor.",
            theme::muted(),
        ))],
        Some(analysis) => {
            let rec = &analysis.recommendation;
            let mut out = vec![
                Line::from(vec![
                    Span::styled("Provider: ", theme::bold(theme::PURPLE)),
                    Span::styled(rec.provider_used.as_str(), Style::default().fg(theme::FG1)),
                ]),
                Line::from(""),
                Line::from(Span::styled("Bottleneck:", theme::bold(theme::YELLOW))),
                Line::from(rec.bottleneck_summary.as_str()),
                Line::from(""),
                Line::from(Span::styled(
                    "Suggested Indexes:",
                    theme::bold(theme::GREEN),
                )),
            ];
            if rec.suggested_indexes.is_empty() {
                out.push(Line::from(Span::styled("  (none)", theme::muted())));
            } else {
                for idx in &rec.suggested_indexes {
                    out.push(Line::from(Span::styled(
                        format!("  {}", idx.ddl),
                        theme::bold(theme::BLUE),
                    )));
                    if !idx.rationale.is_empty() {
                        out.push(Line::from(Span::styled(
                            format!("    -> {}", idx.rationale),
                            theme::muted(),
                        )));
                    }
                }
            }
            if let Some(opt_sql) = &rec.optimized_query {
                out.push(Line::from(""));
                out.push(Line::from(Span::styled(
                    "Rewritten SQL:",
                    theme::bold(theme::ORANGE),
                )));
                out.extend(opt_sql.lines().map(|l| Line::from(format!("  {l}"))));
            }
            out
        }
    };

    let p = Paragraph::new(lines)
        .block(pane_block(
            "AI Analysis [j/k scroll]",
            app.focus == FocusPane::AiAnalysis,
        ))
        .wrap(Wrap { trim: false })
        .scroll((app.ai_scroll, 0));
    frame.render_widget(p, area);
}

fn fmt_opt(plan: Option<&PlanMetrics>, f: fn(&PlanMetrics) -> String) -> String {
    plan.map(f).unwrap_or_else(|| "—".into())
}

fn render_metrics(frame: &mut Frame<'_>, app: &App<'_>, area: Rect) {
    let outer = pane_block("Before vs. After", app.focus == FocusPane::Metrics);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(inner);

    let (before, after, rewritten, summary) = match (&app.benchmark, &app.analysis) {
        (Some(b), _) => (
            Some(&b.before),
            Some(&b.after),
            b.after_optimized.as_ref(),
            Some(format!(
                "Speedup: {:.2}x ({:+.1}% time, {:+.1}% cost)",
                b.speedup.execution_time_speedup,
                -b.speedup.execution_time_reduction_pct,
                -b.speedup.cost_reduction_pct
            )),
        ),
        (None, Some(a)) => (Some(&a.baseline), None, None, None),
        (None, None) => (None, None, None, None),
    };

    let table_split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(1)])
        .split(split[0]);

    let row = |label: &'static str, f: fn(&PlanMetrics) -> String| {
        Row::new([
            Cell::from(label),
            Cell::from(fmt_opt(before, f)),
            Cell::from(fmt_opt(after, f)),
            Cell::from(fmt_opt(rewritten, f)),
        ])
    };
    let rows = vec![
        row("Exec Time", |p| format!("{:.2} ms", p.execution_time_ms)),
        row("Total Cost", |p| format!("{:.1}", p.total_cost)),
        row("Shared Hit", |p| p.shared_hit_blocks.to_string()),
        row("Shared Read", |p| p.shared_read_blocks.to_string()),
        row("Scan Types", |p| p.scan_types.join(", ")),
    ];

    let header = Row::new([
        Cell::from("Metric").style(theme::bold(theme::FG4)),
        Cell::from("Before").style(theme::bold(theme::RED)),
        Cell::from("After").style(theme::bold(theme::GREEN)),
        Cell::from("Rewritten").style(theme::bold(theme::BLUE)),
    ]);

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
    frame.render_widget(table, table_split[0]);

    if let Some(line) = summary {
        frame.render_widget(
            Paragraph::new(Span::styled(line, theme::bold(theme::GREEN))),
            table_split[1],
        );
    }

    let to_bar = |label: &'static str, p: &PlanMetrics, color| {
        let val =
            ((p.execution_time_ms * 10.0).round() as u64).max(u64::from(p.execution_time_ms > 0.0));
        Bar::default()
            .label(Line::from(label))
            .value(val)
            .text_value(format!("{:.1}ms", p.execution_time_ms))
            .style(Style::default().fg(color))
    };

    let mut bars = Vec::new();
    if let Some(p) = before {
        bars.push(to_bar("Before", p, theme::RED));
    }
    if let Some(p) = after {
        bars.push(to_bar("After", p, theme::GREEN));
    }
    if let Some(p) = rewritten {
        bars.push(to_bar("OptSQL", p, theme::BLUE));
    }

    if bars.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "Run 'r' then 'a' to plot timings.",
                theme::muted(),
            )),
            split[1],
        );
    } else {
        let chart = BarChart::default()
            .block(
                Block::default()
                    .borders(Borders::LEFT)
                    .border_style(Style::default().fg(theme::BG2))
                    .title(" Exec Time "),
            )
            .data(BarGroup::default().bars(&bars))
            .bar_width(9)
            .bar_gap(2)
            .value_style(theme::bold(theme::FG1))
            .label_style(theme::muted());
        frame.render_widget(chart, split[1]);
    }
}

fn render_footer(frame: &mut Frame<'_>, app: &App<'_>, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let db_style = if app.db_connected {
        theme::bold(theme::GREEN)
    } else {
        theme::bold(theme::RED)
    };
    let msg_span = match &app.busy {
        Some(busy) => Span::styled(
            format!("{} {busy}", app.spinner_char()),
            theme::bold(theme::YELLOW),
        ),
        None => Span::styled(
            app.status_message.as_str(),
            Style::default().fg(if app.status_is_error {
                theme::RED
            } else {
                theme::FG1
            }),
        ),
    };

    let status = Line::from(vec![
        Span::styled(" DB: ", theme::muted()),
        Span::styled(app.db_status.as_str(), db_style),
        Span::styled(" | LLM: ", theme::muted()),
        Span::styled(app.llm_status.as_str(), theme::bold(theme::PURPLE)),
        Span::styled(" | ", theme::muted()),
        msg_span,
    ]);
    frame.render_widget(
        Paragraph::new(status).style(Style::default().bg(theme::BG1)),
        rows[0],
    );

    let keys = Line::from(vec![
        Span::styled(" Tab", theme::bold(theme::ORANGE)),
        Span::styled(" Pane ", theme::muted()),
        Span::styled("j/k", theme::bold(theme::ORANGE)),
        Span::styled(" Move ", theme::muted()),
        Span::styled("i/Esc", theme::bold(theme::ORANGE)),
        Span::styled(" Edit ", theme::muted()),
        Span::styled("r", theme::bold(theme::GREEN)),
        Span::styled(" Analyze ", theme::muted()),
        Span::styled("a", theme::bold(theme::GREEN)),
        Span::styled(" Bench ", theme::muted()),
        Span::styled("d", theme::bold(theme::RED)),
        Span::styled(" Rollback ", theme::muted()),
        Span::styled("s", theme::bold(theme::BLUE)),
        Span::styled(" Seed ", theme::muted()),
        Span::styled("e", theme::bold(theme::PURPLE)),
        Span::styled(" Export ", theme::muted()),
        Span::styled("q", theme::bold(theme::RED)),
        Span::styled(" Quit", theme::muted()),
    ]);
    frame.render_widget(Paragraph::new(keys).style(theme::base()), rows[1]);
}

fn render_export_modal(frame: &mut Frame<'_>, area: Rect) {
    let w = 52.min(area.width.saturating_sub(4));
    let h = 7.min(area.height.saturating_sub(2));
    let popup = Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    };
    frame.render_widget(Clear, popup);
    let modal = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  [1 / e] ", theme::bold(theme::GREEN)),
            Span::raw("English report"),
        ]),
        Line::from(vec![
            Span::styled("  [2 / f] ", theme::bold(theme::PURPLE)),
            Span::raw("Persian (Fa) report"),
        ]),
        Line::from(""),
        Line::from(Span::styled("  [Esc] Cancel", theme::muted())),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme::bold(theme::YELLOW))
            .style(Style::default().bg(theme::BG1).fg(theme::FG1))
            .title(Span::styled(
                " Export Markdown ",
                theme::bold(theme::YELLOW),
            )),
    );
    frame.render_widget(modal, popup);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use tokio::sync::mpsc::unbounded_channel;

    #[test]
    fn renders_without_panicking() {
        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|f| render(f, &mut app)).unwrap();
    }
}
