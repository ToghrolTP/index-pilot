mod app;
mod theme;
mod ui;
mod worker;

use std::io;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use index_pilot_core::CoreConfig;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tokio::sync::mpsc::unbounded_channel;

use crate::app::App;
use crate::worker::spawn_worker;

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
}

struct TerminalGuard {
    restore: fn(),
}

impl TerminalGuard {
    fn new(restore: fn()) -> Self {
        Self { restore }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        (self.restore)();
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = CoreConfig::from_env()?;

    // Ensure panic always restores the user's terminal cleanly.
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        original_hook(info);
    }));

    enable_raw_mode()?;
    let _terminal_guard = TerminalGuard::new(restore_terminal);
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let (cmd_tx, cmd_rx) = unbounded_channel();
    let (evt_tx, evt_rx) = unbounded_channel();
    let worker_handle = spawn_worker(config, cmd_rx, evt_tx);

    let mut app = App::new(cmd_tx, evt_rx);
    app.request_connect();

    let run_result = run_event_loop(&mut terminal, &mut app).await;

    worker_handle.abort();
    drop(_terminal_guard);

    run_result
}

async fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App<'_>,
) -> Result<()> {
    while !app.should_quit {
        app.tick();
        terminal.draw(|frame| ui::render(frame, app))?;

        if event::poll(Duration::from_millis(80))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.handle_key(key);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RESTORE_CALLS: AtomicUsize = AtomicUsize::new(0);

    fn record_restore() {
        RESTORE_CALLS.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn terminal_guard_should_restore_on_early_error_and_scope_exit() {
        RESTORE_CALLS.store(0, Ordering::SeqCst);

        let startup_failure = || -> Result<()> {
            let _guard = TerminalGuard::new(record_restore);
            anyhow::bail!("simulated alternate screen failure");
        };
        assert!(startup_failure().is_err());
        assert_eq!(RESTORE_CALLS.load(Ordering::SeqCst), 1);

        {
            let _guard = TerminalGuard::new(record_restore);
        }
        assert_eq!(RESTORE_CALLS.load(Ordering::SeqCst), 2);
    }
}
