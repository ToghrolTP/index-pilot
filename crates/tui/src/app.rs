use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use index_pilot_core::models::{
    AnalysisResult, BenchmarkReport, Lang, PresetQuery, SchemaContext, preset_queries,
};
use ratatui::style::Style;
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

fn shift_selection(state: &mut ListState, len: usize, delta: isize) {
    if len == 0 {
        state.select(None);
        return;
    }
    let cur = state.selected().unwrap_or(0) as isize;
    let next = (cur + delta).rem_euclid(len as isize) as usize;
    state.select(Some(next));
}

impl<'a> App<'a> {
    pub fn new(cmd_tx: UnboundedSender<WorkerCmd>, evt_rx: UnboundedReceiver<WorkerEvent>) -> Self {
        let presets = preset_queries();
        let initial_sql = presets
            .first()
            .map(|p| p.sql.as_str())
            .unwrap_or("SELECT 1;");
        let mut preset_state = ListState::default();
        if !presets.is_empty() {
            preset_state.select(Some(0));
        }

        Self {
            should_quit: false,
            focus: FocusPane::Presets,
            mode: InputMode::Normal,
            sql_editor: Self::build_textarea(initial_sql),
            presets,
            preset_state,
            schema: SchemaContext::default(),
            table_state: ListState::default(),
            analysis: None,
            benchmark: None,
            ai_scroll: 0,
            db_connected: false,
            db_status: "Connecting...".into(),
            llm_status: "Initializing...".into(),
            busy: Some("Connecting to PostgreSQL...".into()),
            status_message: "Press 's' to seed demo rows or 'r' to analyze SQL.".into(),
            status_is_error: false,
            spinner_frame: 0,
            cmd_tx,
            evt_rx,
        }
    }

    fn build_textarea(sql: &str) -> TextArea<'a> {
        let mut area = TextArea::new(sql.lines().map(ToString::to_string).collect());
        area.set_style(theme::base());
        area.set_cursor_line_style(Style::default().bg(theme::BG1));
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
        while let Ok(evt) = self.evt_rx.try_recv() {
            self.apply_event(evt);
        }
    }

    fn set_status(&mut self, msg: String, is_error: bool) {
        self.busy = None;
        self.status_message = msg;
        self.status_is_error = is_error;
    }

    fn apply_event(&mut self, evt: WorkerEvent) {
        match evt {
            WorkerEvent::DbStatus { connected, detail } => {
                self.db_connected = connected;
                self.db_status = detail;
                if !connected {
                    self.busy = None;
                }
            }
            WorkerEvent::LlmStatus(label) => self.llm_status = label,
            WorkerEvent::SchemaLoaded(schema) => {
                let count = schema.tables.len();
                self.schema = schema;
                if count == 0 {
                    self.table_state.select(None);
                } else {
                    let next = self.table_state.selected().unwrap_or(0).min(count - 1);
                    self.table_state.select(Some(next));
                }
                if self.busy.as_deref() == Some("Connecting to PostgreSQL...") {
                    self.busy = None;
                }
            }
            WorkerEvent::AnalysisReady(result) => {
                self.ai_scroll = 0;
                self.benchmark = None;
                let msg = format!(
                    "Analysis ready ({:.2} ms, {} suggestions). Press 'a' to benchmark.",
                    result.baseline.execution_time_ms,
                    result.recommendation.suggested_indexes.len()
                );
                self.analysis = Some(*result);
                self.set_status(msg, false);
            }
            WorkerEvent::BenchmarkReady(report) => {
                let msg = format!(
                    "Benchmark: {:.2}x faster ({:.2} ms -> {:.2} ms).",
                    report.speedup.execution_time_speedup,
                    report.before.execution_time_ms,
                    report.after.execution_time_ms
                );
                self.benchmark = Some(*report);
                self.set_status(msg, false);
            }
            WorkerEvent::RollbackDone(dropped) => {
                self.benchmark = None;
                let msg = if dropped.is_empty() {
                    "No idx_opt_* indexes found.".into()
                } else {
                    format!(
                        "Dropped {} index(es): {}",
                        dropped.len(),
                        dropped.join(", ")
                    )
                };
                self.set_status(msg, false);
            }
            WorkerEvent::SeedDone(stats) => {
                self.analysis = None;
                self.benchmark = None;
                self.set_status(
                    format!(
                        "Seeded {} rows in {:.2}s.",
                        stats.total_rows,
                        stats.elapsed_ms as f64 / 1000.0
                    ),
                    false,
                );
            }
            WorkerEvent::ReportExported(path) => {
                self.set_status(format!("Exported report to {}", path.display()), false);
            }
            WorkerEvent::Error(msg) => self.set_status(msg, true),
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match self.mode {
            InputMode::Insert => match key.code {
                KeyCode::Esc => self.mode = InputMode::Normal,
                _ => {
                    self.sql_editor.input(key);
                }
            },
            InputMode::ExportPrompt => match key.code {
                KeyCode::Esc => self.mode = InputMode::Normal,
                KeyCode::Char('1' | 'e' | 'E') => {
                    self.mode = InputMode::Normal;
                    self.send_export(Lang::En);
                }
                KeyCode::Char('2' | 'f' | 'F') => {
                    self.mode = InputMode::Normal;
                    self.send_export(Lang::Fa);
                }
                _ => {}
            },
            InputMode::Normal => self.handle_normal_key(key),
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::BackTab => self.focus = self.focus.prev(),
            KeyCode::Char('j') | KeyCode::Down => self.move_focus(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_focus(-1),
            KeyCode::Char('i') => {
                self.focus = FocusPane::SqlEditor;
                self.mode = InputMode::Insert;
            }
            KeyCode::Enter if self.focus == FocusPane::SqlEditor => self.mode = InputMode::Insert,
            KeyCode::Enter if self.focus == FocusPane::Presets && self.busy.is_none() => {
                if let Some(preset) = self
                    .preset_state
                    .selected()
                    .and_then(|i| self.presets.get(i))
                {
                    self.sql_editor = Self::build_textarea(&preset.sql);
                    self.analysis = None;
                    self.benchmark = None;
                    self.ai_scroll = 0;
                    self.status_message = format!("Loaded preset: {}", preset.title);
                    self.status_is_error = false;
                }
            }
            KeyCode::Char('r') if self.busy.is_none() => {
                self.busy = Some("Running EXPLAIN ANALYZE & AI analysis...".into());
                self.status_is_error = false;
                let _ = self.cmd_tx.send(WorkerCmd::Analyze {
                    sql: self.current_sql(),
                    lang: Lang::En,
                });
            }
            KeyCode::Char('a') if self.busy.is_none() => {
                let Some(analysis) = &self.analysis else {
                    self.set_status("Run analysis ('r') first.".into(), true);
                    return;
                };
                if analysis.recommendation.suggested_indexes.is_empty() {
                    self.set_status("No indexes suggested to apply.".into(), true);
                    return;
                }
                self.busy = Some("Applying indexes & benchmarking...".into());
                self.status_is_error = false;
                let _ = self.cmd_tx.send(WorkerCmd::ApplyAndBenchmark {
                    sql: analysis.query.clone(),
                    indexes: analysis.recommendation.suggested_indexes.clone(),
                    optimized_query: analysis.recommendation.optimized_query.clone(),
                });
            }
            KeyCode::Char('d') if self.busy.is_none() => {
                self.busy = Some("Dropping idx_opt_* indexes...".into());
                self.status_is_error = false;
                let _ = self.cmd_tx.send(WorkerCmd::RollbackIndexes);
            }
            KeyCode::Char('s') if self.busy.is_none() => {
                self.busy = Some("Seeding 230k demo rows...".into());
                self.status_is_error = false;
                let _ = self.cmd_tx.send(WorkerCmd::SeedDatabase);
            }
            KeyCode::Char('e') => {
                if self.analysis.is_none() {
                    self.set_status("Run an analysis ('r') before exporting.".into(), true);
                } else if self.busy.is_none() {
                    self.mode = InputMode::ExportPrompt;
                }
            }
            _ => {}
        }
    }

    fn move_focus(&mut self, delta: isize) {
        match self.focus {
            FocusPane::Presets => {
                shift_selection(&mut self.preset_state, self.presets.len(), delta)
            }
            FocusPane::Tables => {
                shift_selection(&mut self.table_state, self.schema.tables.len(), delta);
            }
            FocusPane::AiAnalysis => {
                self.ai_scroll = if delta > 0 {
                    self.ai_scroll.saturating_add(1)
                } else {
                    self.ai_scroll.saturating_sub(1)
                };
            }
            _ => {}
        }
    }

    fn send_export(&mut self, lang: Lang) {
        let Some(analysis) = self.analysis.clone() else {
            return;
        };
        let label = match lang {
            Lang::En => "Exporting English report...",
            Lang::Fa => "Generating Persian report...",
        };
        self.busy = Some(label.into());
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
    fn cycles_focus_and_loads_preset() {
        let (cmd_tx, _cmd_rx) = unbounded_channel();
        let (_evt_tx, evt_rx) = unbounded_channel();
        let mut app = App::new(cmd_tx, evt_rx);
        app.busy = None;

        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.preset_state.selected(), Some(1));
        app.handle_key(key(KeyCode::Enter));
        assert!(app.current_sql().contains("order_items"));

        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus, FocusPane::Tables);
        app.handle_key(key(KeyCode::Char('q')));
        assert!(app.should_quit);
    }
}
