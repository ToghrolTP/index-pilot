use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use index_pilot_core::models::{
    AnalysisResult, BenchmarkReport, Lang, PresetQuery, SchemaContext, preset_queries,
};
use ratatui::widgets::ListState;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tui_textarea::TextArea;

use crate::theme;
use crate::worker::{WorkerCmd, WorkerEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Presets,
    Tables,
    SqlEditor,
    AiAnalysis,
    Metrics,
}

impl FocusPane {
    pub fn next(self) -> Self {
        match self {
            Self::Presets => Self::Tables,
            Self::Tables => Self::SqlEditor,
            Self::SqlEditor => Self::AiAnalysis,
            Self::AiAnalysis => Self::Metrics,
            Self::Metrics => Self::Presets,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Presets => Self::Metrics,
            Self::Tables => Self::Presets,
            Self::SqlEditor => Self::Tables,
            Self::AiAnalysis => Self::SqlEditor,
            Self::Metrics => Self::AiAnalysis,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Insert,
    ExportPrompt,
}

pub struct App<'a> {
    pub should_quit: bool,
    pub focus: FocusPane,
    pub mode: InputMode,
    pub presets: Vec<PresetQuery>,
    pub preset_state: ListState,
    pub schema: SchemaContext,
    pub table_state: ListState,
    pub sql_editor: TextArea<'a>,
    pub analysis: Option<AnalysisResult>,
    pub benchmark: Option<BenchmarkReport>,
    pub ai_scroll: u16,
    pub db_connected: bool,
    pub db_status: String,
    pub llm_status: String,
    pub busy: Option<String>,
    pub status_message: String,
    pub status_is_error: bool,
    pub spinner_frame: usize,
    cmd_tx: UnboundedSender<WorkerCmd>,
    evt_rx: UnboundedReceiver<WorkerEvent>,
}

impl<'a> App<'a> {
    pub fn new(cmd_tx: UnboundedSender<WorkerCmd>, evt_rx: UnboundedReceiver<WorkerEvent>) -> Self {
        let presets = preset_queries();
        let initial_sql = presets
            .first()
            .map(|p| p.sql.clone())
            .unwrap_or_else(|| "SELECT 1;".to_string());
        let mut preset_state = ListState::default();
        if !presets.is_empty() {
            preset_state.select(Some(0));
        }

        let sql_editor = Self::build_textarea(&initial_sql);

        Self {
            should_quit: false,
            focus: FocusPane::Presets,
            mode: InputMode::Normal,
            presets,
            preset_state,
            schema: SchemaContext::default(),
            table_state: ListState::default(),
            sql_editor,
            analysis: None,
            benchmark: None,
            ai_scroll: 0,
            db_connected: false,
            db_status: "Connecting...".to_string(),
            llm_status: "Initializing...".to_string(),
            busy: Some("Connecting to PostgreSQL...".to_string()),
            status_message: "Press 's' to seed 230k demo rows or 'r' to analyze SQL.".to_string(),
            status_is_error: false,
            spinner_frame: 0,
            cmd_tx,
            evt_rx,
        }
    }

    fn build_textarea(sql: &str) -> TextArea<'a> {
        let lines: Vec<String> = sql.lines().map(ToString::to_string).collect();
        let mut area = TextArea::new(lines);
        area.set_style(theme::base());
        area.set_cursor_line_style(ratatui::style::Style::default().bg(theme::BG1));
        area
    }

    pub fn current_sql(&self) -> String {
        self.sql_editor.lines().join("\n")
    }

    pub fn request_connect(&mut self) {
        let _ = self.cmd_tx.send(WorkerCmd::ConnectAndRefresh);
    }

    pub fn spinner_char(&self) -> char {
        const FRAMES: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
        FRAMES[self.spinner_frame % FRAMES.len()]
    }

    pub fn tick(&mut self) {
        if self.busy.is_some() {
            self.spinner_frame = self.spinner_frame.wrapping_add(1);
        }
        self.drain_events();
    }

    pub fn drain_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::DbStatus { connected, detail } => {
                    self.db_connected = connected;
                    self.db_status = detail;
                    if !connected {
                        self.busy = None;
                    }
                }
                WorkerEvent::LlmStatus(label) => {
                    self.llm_status = label;
                }
                WorkerEvent::SchemaLoaded(schema) => {
                    let count = schema.tables.len();
                    self.schema = schema;
                    if count == 0 {
                        self.table_state.select(None);
                    } else {
                        match self.table_state.selected() {
                            None => self.table_state.select(Some(0)),
                            Some(idx) if idx >= count => self.table_state.select(Some(count - 1)),
                            Some(_) => {}
                        }
                    }
                    if self.busy.as_deref() == Some("Connecting to PostgreSQL...") {
                        self.busy = None;
                    }
                }
                WorkerEvent::AnalysisReady(result) => {
                    self.busy = None;
                    self.ai_scroll = 0;
                    self.benchmark = None;
                    let idx_count = result.recommendation.suggested_indexes.len();
                    self.status_message = format!(
                        "Analysis ready ({:.2} ms baseline, {idx_count} index suggestions). Press 'a' to apply & benchmark.",
                        result.baseline.execution_time_ms
                    );
                    self.status_is_error = false;
                    self.analysis = Some(*result);
                }
                WorkerEvent::BenchmarkReady(report) => {
                    self.busy = None;
                    self.status_message = format!(
                        "Benchmark complete: {:.2}x faster ({:.2} ms -> {:.2} ms).",
                        report.speedup.execution_time_speedup,
                        report.before.execution_time_ms,
                        report.after.execution_time_ms
                    );
                    self.status_is_error = false;
                    self.benchmark = Some(*report);
                }
                WorkerEvent::RollbackDone(dropped) => {
                    self.busy = None;
                    self.benchmark = None;
                    if dropped.is_empty() {
                        self.status_message = "Rollback: no idx_opt_* indexes found.".to_string();
                    } else {
                        self.status_message = format!(
                            "Rolled back {} optimizer index(es): {}",
                            dropped.len(),
                            dropped.join(", ")
                        );
                    }
                    self.status_is_error = false;
                }
                WorkerEvent::SeedDone(stats) => {
                    self.busy = None;
                    self.analysis = None;
                    self.benchmark = None;
                    self.status_message = format!(
                        "Seeded {} rows ({}c/{}p/{}o/{}oi) in {:.2}s.",
                        stats.total_rows,
                        stats.customers,
                        stats.products,
                        stats.orders,
                        stats.order_items,
                        stats.elapsed_ms as f64 / 1000.0
                    );
                    self.status_is_error = false;
                }
                WorkerEvent::ReportExported(path) => {
                    self.busy = None;
                    self.status_message = format!("Exported Markdown report to {}", path.display());
                    self.status_is_error = false;
                }
                WorkerEvent::Error(msg) => {
                    self.busy = None;
                    self.status_message = msg;
                    self.status_is_error = true;
                }
            }
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match self.mode {
            InputMode::Insert => self.handle_insert_key(key),
            InputMode::ExportPrompt => self.handle_export_prompt_key(key),
            InputMode::Normal => self.handle_normal_key(key),
        }
    }

    fn handle_insert_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = InputMode::Normal;
            }
            _ => {
                self.sql_editor.input(key);
            }
        }
    }

    fn handle_export_prompt_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = InputMode::Normal;
            }
            KeyCode::Char('1') | KeyCode::Char('e') | KeyCode::Char('E') => {
                self.mode = InputMode::Normal;
                self.trigger_export(Lang::En);
            }
            KeyCode::Char('2') | KeyCode::Char('f') | KeyCode::Char('F') => {
                self.mode = InputMode::Normal;
                self.trigger_export(Lang::Fa);
            }
            _ => {}
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
            }
            KeyCode::Tab => {
                self.focus = self.focus.next();
            }
            KeyCode::BackTab => {
                self.focus = self.focus.prev();
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            KeyCode::Char('i') => {
                self.focus = FocusPane::SqlEditor;
                self.mode = InputMode::Insert;
            }
            KeyCode::Enter => match self.focus {
                FocusPane::Presets => self.load_selected_preset(),
                FocusPane::SqlEditor => self.mode = InputMode::Insert,
                _ => {}
            },
            KeyCode::Char('r') => self.trigger_analyze(),
            KeyCode::Char('a') => self.trigger_apply_and_benchmark(),
            KeyCode::Char('d') => self.trigger_rollback(),
            KeyCode::Char('s') => self.trigger_seed(),
            KeyCode::Char('e') => {
                if self.analysis.is_none() {
                    self.status_message =
                        "Run an analysis ('r') before exporting a report.".to_string();
                    self.status_is_error = true;
                } else if self.busy.is_none() {
                    self.mode = InputMode::ExportPrompt;
                }
            }
            _ => {}
        }
    }

    fn move_down(&mut self) {
        match self.focus {
            FocusPane::Presets => {
                if !self.presets.is_empty() {
                    let next = self
                        .preset_state
                        .selected()
                        .map(|i| (i + 1) % self.presets.len())
                        .unwrap_or(0);
                    self.preset_state.select(Some(next));
                }
            }
            FocusPane::Tables => {
                let len = self.schema.tables.len();
                if len > 0 {
                    let next = self
                        .table_state
                        .selected()
                        .map(|i| (i + 1) % len)
                        .unwrap_or(0);
                    self.table_state.select(Some(next));
                }
            }
            FocusPane::AiAnalysis => {
                self.ai_scroll = self.ai_scroll.saturating_add(1);
            }
            _ => {}
        }
    }

    fn move_up(&mut self) {
        match self.focus {
            FocusPane::Presets => {
                if !self.presets.is_empty() {
                    let prev = self
                        .preset_state
                        .selected()
                        .map(|i| {
                            if i == 0 {
                                self.presets.len() - 1
                            } else {
                                i - 1
                            }
                        })
                        .unwrap_or(0);
                    self.preset_state.select(Some(prev));
                }
            }
            FocusPane::Tables => {
                let len = self.schema.tables.len();
                if len > 0 {
                    let prev = self
                        .table_state
                        .selected()
                        .map(|i| if i == 0 { len - 1 } else { i - 1 })
                        .unwrap_or(0);
                    self.table_state.select(Some(prev));
                }
            }
            FocusPane::AiAnalysis => {
                self.ai_scroll = self.ai_scroll.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn load_selected_preset(&mut self) {
        if self.busy.is_some() {
            return;
        }
        if let Some(idx) = self.preset_state.selected()
            && let Some(preset) = self.presets.get(idx)
        {
            self.sql_editor = Self::build_textarea(&preset.sql);
            self.analysis = None;
            self.benchmark = None;
            self.ai_scroll = 0;
            self.status_message = format!("Loaded preset: {}", preset.title);
            self.status_is_error = false;
        }
    }

    fn trigger_analyze(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let sql = self.current_sql();
        self.busy = Some("Running EXPLAIN ANALYZE & AI analysis...".to_string());
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::Analyze {
            sql,
            lang: Lang::En,
        });
    }

    fn trigger_apply_and_benchmark(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(analysis) = &self.analysis else {
            self.status_message = "Run analysis ('r') first to get index suggestions.".to_string();
            self.status_is_error = true;
            return;
        };
        if analysis.recommendation.suggested_indexes.is_empty() {
            self.status_message = "AI did not suggest any indexes to apply.".to_string();
            self.status_is_error = true;
            return;
        }

        self.busy = Some("Applying idx_opt_* indexes & benchmarking...".to_string());
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::ApplyAndBenchmark {
            sql: analysis.query.clone(),
            indexes: analysis.recommendation.suggested_indexes.clone(),
            optimized_query: analysis.recommendation.optimized_query.clone(),
        });
    }

    fn trigger_rollback(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some("Dropping idx_opt_* optimizer indexes...".to_string());
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::RollbackIndexes);
    }

    fn trigger_seed(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some("Seeding 230,000 e-commerce rows via COPY...".to_string());
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::SeedDatabase);
    }

    fn trigger_export(&mut self, lang: Lang) {
        if self.busy.is_some() {
            return;
        }
        let Some(analysis) = self.analysis.clone() else {
            return;
        };
        let label = match lang {
            Lang::En => "Exporting English Markdown report...",
            Lang::Fa => "Generating Persian (Fa) summary & exporting report...",
        };
        self.busy = Some(label.to_string());
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::ExportReport {
            analysis: Box::new(analysis),
            benchmark: self.benchmark.clone().map(Box::new),
            lang,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::unbounded_channel;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn tab_and_backtab_should_cycle_focus_panes() {
        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        assert_eq!(app.focus, FocusPane::Presets);
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus, FocusPane::Tables);
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus, FocusPane::SqlEditor);
        app.handle_key(key(KeyCode::BackTab));
        assert_eq!(app.focus, FocusPane::Tables);
    }

    #[test]
    fn insert_mode_should_capture_typing_without_quitting() {
        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;
        app.focus = FocusPane::SqlEditor;

        app.handle_key(key(KeyCode::Char('i')));
        assert_eq!(app.mode, InputMode::Insert);

        app.handle_key(key(KeyCode::Char('q')));
        assert!(!app.should_quit);
        assert!(app.current_sql().contains('q'));

        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.mode, InputMode::Normal);
    }

    #[test]
    fn pressing_r_should_dispatch_analyze_command_in_english() {
        let (cmd_tx, mut cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        app.handle_key(key(KeyCode::Char('r')));
        assert!(app.busy.is_some());
        let cmd = cmd_rx.try_recv().expect("analyze command dispatched");
        assert!(matches!(cmd, WorkerCmd::Analyze { lang: Lang::En, .. }));
    }

    fn sample_plan(ms: f64) -> index_pilot_core::models::PlanMetrics {
        index_pilot_core::models::PlanMetrics {
            execution_time_ms: ms,
            planning_time_ms: 0.2,
            total_cost: 100.0,
            startup_cost: 0.0,
            actual_rows: 42,
            shared_hit_blocks: 10,
            shared_read_blocks: 5,
            scan_types: vec!["Seq Scan".to_string()],
            raw_plan: Default::default(),
        }
    }

    fn sample_analysis(with_index: bool) -> AnalysisResult {
        use index_pilot_core::models::{AiRecommendation, SuggestedIndex};
        AnalysisResult {
            query: "SELECT * FROM orders WHERE customer_id = 1;".to_string(),
            baseline: sample_plan(25.0),
            recommendation: AiRecommendation {
                lang: Lang::En,
                provider_used: "ollama:qwen2.5-coder:7b".to_string(),
                bottleneck_summary: "Seq Scan on orders".to_string(),
                suggested_indexes: if with_index {
                    vec![SuggestedIndex {
                        name: "idx_opt_orders_customer_id".to_string(),
                        table: "orders".to_string(),
                        ddl: "CREATE INDEX idx_opt_orders_customer_id ON orders (customer_id);"
                            .to_string(),
                        rationale: "Avoid seq scan".to_string(),
                    }]
                } else {
                    vec![]
                },
                optimized_query: None,
            },
        }
    }

    #[test]
    fn export_prompt_should_require_analysis_and_dispatch_selected_language() {
        let (cmd_tx, mut cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        app.handle_key(key(KeyCode::Char('e')));
        assert!(app.status_is_error);
        assert_eq!(app.mode, InputMode::Normal);

        app.analysis = Some(sample_analysis(true));
        app.handle_key(key(KeyCode::Char('e')));
        assert_eq!(app.mode, InputMode::ExportPrompt);

        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.mode, InputMode::Normal);

        app.handle_key(key(KeyCode::Char('e')));
        app.handle_key(key(KeyCode::Char('2')));
        assert_eq!(app.mode, InputMode::Normal);
        assert!(app.busy.is_some());
        let cmd = cmd_rx.try_recv().expect("export command dispatched");
        assert!(matches!(
            cmd,
            WorkerCmd::ExportReport { lang: Lang::Fa, .. }
        ));
    }

    #[test]
    fn apply_rollback_seed_and_quit_keys_should_update_state_and_dispatch() {
        let (cmd_tx, mut cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        app.handle_key(key(KeyCode::Char('a')));
        assert!(app.status_is_error);

        app.analysis = Some(sample_analysis(false));
        app.handle_key(key(KeyCode::Char('a')));
        assert!(app.status_is_error);

        app.analysis = Some(sample_analysis(true));
        app.handle_key(key(KeyCode::Char('a')));
        assert!(app.busy.is_some());
        assert!(matches!(
            cmd_rx.try_recv().expect("apply command"),
            WorkerCmd::ApplyAndBenchmark { .. }
        ));

        app.busy = None;
        app.handle_key(key(KeyCode::Char('d')));
        assert!(matches!(
            cmd_rx.try_recv().expect("rollback command"),
            WorkerCmd::RollbackIndexes
        ));

        app.busy = None;
        app.handle_key(key(KeyCode::Char('s')));
        assert!(matches!(
            cmd_rx.try_recv().expect("seed command"),
            WorkerCmd::SeedDatabase
        ));

        app.handle_key(key(KeyCode::Char('q')));
        assert!(app.should_quit);

        app.should_quit = false;
        app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
    }

    #[test]
    fn navigation_and_preset_loading_should_update_selections_and_scroll() {
        use index_pilot_core::models::TableSchema;
        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        app.handle_key(key(KeyCode::Char('k')));
        assert_eq!(app.preset_state.selected(), Some(app.presets.len() - 1));
        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.preset_state.selected(), Some(0));

        app.handle_key(key(KeyCode::Char('j')));
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(app.current_sql(), app.presets[1].sql);

        app.schema = SchemaContext {
            tables: vec![
                TableSchema {
                    name: "customers".to_string(),
                    estimated_rows: 100,
                    columns: vec![],
                    indexes: vec![],
                },
                TableSchema {
                    name: "orders".to_string(),
                    estimated_rows: 200,
                    columns: vec![],
                    indexes: vec![],
                },
            ],
        };
        app.table_state.select(Some(0));
        app.focus = FocusPane::Tables;
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.table_state.selected(), Some(1));
        app.handle_key(key(KeyCode::Up));
        assert_eq!(app.table_state.selected(), Some(0));

        app.focus = FocusPane::AiAnalysis;
        app.handle_key(key(KeyCode::Char('j')));
        app.handle_key(key(KeyCode::Char('j')));
        app.handle_key(key(KeyCode::Char('k')));
        assert_eq!(app.ai_scroll, 1);
    }

    #[test]
    fn pressing_enter_on_presets_while_busy_should_not_overwrite_editor_or_clear_results() {
        use index_pilot_core::models::SpeedupSummary;

        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);

        let initial_sql = app.current_sql();
        app.focus = FocusPane::Presets;
        app.preset_state.select(Some(1));
        app.analysis = Some(sample_analysis(true));
        app.benchmark = Some(BenchmarkReport {
            query: initial_sql.clone(),
            applied_indexes: vec![],
            before: sample_plan(100.0),
            after: sample_plan(5.0),
            speedup: SpeedupSummary {
                execution_time_speedup: 20.0,
                execution_time_reduction_pct: 95.0,
                cost_reduction_pct: 90.0,
                shared_read_reduction_pct: 80.0,
            },
            optimized_query: None,
            after_optimized: None,
            optimized_speedup: None,
        });
        app.ai_scroll = 3;
        app.busy = Some("Applying idx_opt_* indexes & benchmarking...".to_string());

        app.handle_key(key(KeyCode::Enter));

        assert_eq!(app.current_sql(), initial_sql);
        assert!(app.analysis.is_some());
        assert!(app.benchmark.is_some());
        assert_eq!(app.ai_scroll, 3);
    }

    #[test]
    fn tick_and_drain_events_should_process_all_worker_events() {
        use index_pilot_core::models::{SeedStats, SpeedupSummary, TableSchema};
        use std::path::PathBuf;

        let (cmd_tx, mut cmd_rx) = unbounded_channel();
        let (evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);

        app.request_connect();
        assert!(matches!(
            cmd_rx.try_recv().expect("connect cmd"),
            WorkerCmd::ConnectAndRefresh
        ));

        let initial_spinner = app.spinner_char();
        app.tick();
        assert_eq!(app.spinner_frame, 1);
        assert_ne!(app.spinner_char(), initial_spinner);

        let _ = evt_tx.send(WorkerEvent::DbStatus {
            connected: true,
            detail: "Connected".to_string(),
        });
        let _ = evt_tx.send(WorkerEvent::LlmStatus("ollama:qwen".to_string()));
        let _ = evt_tx.send(WorkerEvent::SchemaLoaded(SchemaContext {
            tables: vec![TableSchema {
                name: "orders".to_string(),
                estimated_rows: 10,
                columns: vec![],
                indexes: vec![],
            }],
        }));
        app.tick();
        assert!(app.db_connected);
        assert_eq!(app.llm_status, "ollama:qwen");
        assert_eq!(app.table_state.selected(), Some(0));
        assert!(app.busy.is_none());

        app.busy = Some("working".to_string());
        let _ = evt_tx.send(WorkerEvent::AnalysisReady(Box::new(sample_analysis(true))));
        app.drain_events();
        assert!(app.analysis.is_some());
        assert!(app.busy.is_none());

        let _ = evt_tx.send(WorkerEvent::BenchmarkReady(Box::new(BenchmarkReport {
            query: "SELECT 1".to_string(),
            applied_indexes: vec![],
            before: sample_plan(100.0),
            after: sample_plan(5.0),
            speedup: SpeedupSummary {
                execution_time_speedup: 20.0,
                execution_time_reduction_pct: 95.0,
                cost_reduction_pct: 90.0,
                shared_read_reduction_pct: 80.0,
            },
            optimized_query: None,
            after_optimized: None,
            optimized_speedup: None,
        })));
        app.drain_events();
        assert!(app.benchmark.is_some());

        let _ = evt_tx.send(WorkerEvent::RollbackDone(vec!["idx_opt_1".to_string()]));
        app.drain_events();
        assert!(app.benchmark.is_none());
        assert!(app.status_message.contains("idx_opt_1"));

        let _ = evt_tx.send(WorkerEvent::SeedDone(SeedStats {
            customers: 10,
            products: 5,
            orders: 50,
            order_items: 100,
            total_rows: 165,
            elapsed_ms: 500,
        }));
        app.drain_events();
        assert!(app.status_message.contains("Seeded 165 rows"));

        let _ = evt_tx.send(WorkerEvent::ReportExported(PathBuf::from("reports/r.md")));
        app.drain_events();
        assert!(app.status_message.contains("reports/r.md"));

        let _ = evt_tx.send(WorkerEvent::Error("boom".to_string()));
        app.drain_events();
        assert!(app.status_is_error);
        assert_eq!(app.status_message, "boom");
    }

    #[test]
    fn schema_loaded_should_clamp_table_selection_when_tables_shrink() {
        use index_pilot_core::models::TableSchema;

        let make_table = |name: &str| TableSchema {
            name: name.to_string(),
            estimated_rows: 10,
            columns: vec![],
            indexes: vec![],
        };

        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);

        let _ = evt_tx.send(WorkerEvent::SchemaLoaded(SchemaContext {
            tables: vec![make_table("a"), make_table("b"), make_table("c")],
        }));
        app.drain_events();
        app.table_state.select(Some(2));

        let _ = evt_tx.send(WorkerEvent::SchemaLoaded(SchemaContext {
            tables: vec![make_table("a")],
        }));
        app.drain_events();
        assert_eq!(app.table_state.selected(), Some(0));

        let _ = evt_tx.send(WorkerEvent::SchemaLoaded(SchemaContext { tables: vec![] }));
        app.drain_events();
        assert_eq!(app.table_state.selected(), None);
    }
}
