//! LibreRadio TUI entry point: terminal setup/teardown and the event loop.

use std::io::{self, Stdout};
use std::time::Duration;

use anyhow::Result;
use crossterm::cursor::Show;
use crossterm::event::{Event, EventStream};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio_stream::StreamExt;

use libreradio_tui::app::App;
use libreradio_tui::models::{AppError, Station};
use libreradio_tui::services::RadioBrowserService;
use libreradio_tui::{events, ui};

/// Redraw heartbeat: guarantees the screen refreshes even with no input or
/// network activity (and is where a future loading spinner would advance).
const REDRAW_INTERVAL: Duration = Duration::from_millis(250);
/// How many top stations to request for the Home screen.
const TOP_STATIONS_LIMIT: usize = 50;

/// Result delivered from the async fetch task to the UI thread.
type HomeResult = Result<Vec<Station>, AppError>;

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();
    install_panic_hook();

    let mut terminal = setup_terminal()?;
    let outcome = run(&mut terminal).await;
    restore_terminal(&mut terminal)?;
    outcome
}

/// The main event loop: an async `select!` over terminal input, async network
/// results, and a redraw heartbeat. Returns when the user quits.
async fn run(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    let mut app = App::new();
    let (tx, mut rx) = mpsc::unbounded_channel::<HomeResult>();
    spawn_top_fetch(tx.clone());

    let mut event_stream = EventStream::new();
    let mut redraw = tokio::time::interval(REDRAW_INTERVAL);

    loop {
        terminal.draw(|frame| ui::render(frame, &app))?;

        tokio::select! {
            maybe_event = event_stream.next() => match maybe_event {
                Some(Ok(Event::Key(key))) => {
                    if let Some(app_event) = events::map_key(key) {
                        app.handle_event(app_event);
                    }
                }
                // Resize/mouse/focus events: a redraw on the next loop suffices.
                Some(Ok(_)) => {}
                // Transient read error: ignore and keep going.
                Some(Err(_)) => {}
                // Input stream closed (e.g. EOF): quit.
                None => app.should_quit = true,
            },
            Some(result) = rx.recv() => app.set_home_result(result),
            _ = redraw.tick() => {}
        }

        // A retry request re-spawns the fetch task.
        if app.take_pending_fetch() {
            spawn_top_fetch(tx.clone());
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

/// Discover servers and fetch top stations off the UI thread; send the result.
fn spawn_top_fetch(tx: UnboundedSender<HomeResult>) {
    tokio::spawn(async move {
        let result = match RadioBrowserService::new().await {
            Ok(service) => service.fetch_top_by_clicks(TOP_STATIONS_LIMIT).await,
            Err(error) => Err(error),
        };
        // The receiver only drops when the app is quitting; ignore the error.
        let _ = tx.send(result);
    });
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Ok(Terminal::new(CrosstermBackend::new(stdout))?)
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, Show)?;
    terminal.show_cursor()?;
    Ok(())
}

/// Restore the terminal on panic so the user isn't left in a broken state,
/// then run the default panic handler (which prints to the now-visible stderr).
fn install_panic_hook() {
    let original = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, Show);
        original(info);
    }));
}

/// Initialize file-based logging. The terminal is the UI, so logs never go to
/// stderr. Failures here are non-fatal — the app runs without logging.
fn init_tracing() {
    let Some(dir) = dirs::data_dir().map(|d| d.join("libreradio-tui")) else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("libreradio-tui.log"))
    else {
        return;
    };
    // The fmt subscriber clones the file handle per write; verify cloning works
    // before installing, so the writer closure can't panic at runtime.
    if file.try_clone().is_err() {
        return;
    }
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_writer(move || file.try_clone().expect("log file handle clone"))
        .with_ansi(false)
        .with_env_filter(filter)
        .try_init();
}
