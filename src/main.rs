mod app;
mod parser;
mod ui;

use app::{App, InputMode};
use clap::Parser;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use parser::{load_log_file, read_new_entries, LogLevel};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "loglens",
    version,
    about = "Interactive TUI viewer for JSONL and structured log files"
)]
struct Cli {
    /// Path to the JSONL or log file to inspect
    file: PathBuf,

    /// Follow file changes in real time (like `tail -f`)
    #[arg(short, long)]
    follow: bool,

    /// Initial log level filter (error, warn, info, debug, trace)
    #[arg(short, long)]
    level: Option<String>,

    /// Initial search query filter
    #[arg(short, long)]
    search: Option<String>,
}

fn run_tui(app: &mut App, path: &Path, mut offset: u64) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, app, path, &mut offset);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    path: &Path,
    offset: &mut u64,
) -> io::Result<()> {
    let mut next_line_no = app.entries.last().map(|e| e.line_number).unwrap_or(0);

    loop {
        terminal.draw(|f| ui::draw(f, app))?;

        if app.follow {
            if let Ok(new_entries) = read_new_entries(path, offset, &mut next_line_no) {
                app.append_entries(new_entries);
            }
        }

        if !event::poll(Duration::from_millis(250))? {
            continue;
        }

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }

            match app.input_mode {
                InputMode::Searching => match key.code {
                    KeyCode::Enter => {
                        app.input_mode = InputMode::Normal;
                        app.apply_filter();
                    }
                    KeyCode::Esc => {
                        app.input_mode = InputMode::Normal;
                    }
                    KeyCode::Backspace => {
                        app.search_query.pop();
                        app.apply_filter();
                    }
                    KeyCode::Char(c) => {
                        app.search_query.push(c);
                        app.apply_filter();
                    }
                    _ => {}
                },
                InputMode::Normal => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Down | KeyCode::Char('j') => app.next(),
                    KeyCode::Up | KeyCode::Char('k') => app.previous(),
                    KeyCode::PageDown => app.page_down(15),
                    KeyCode::PageUp => app.page_up(15),
                    KeyCode::Char('g') => app.first(),
                    KeyCode::Char('G') => app.last(),
                    KeyCode::Char('/') => app.input_mode = InputMode::Searching,
                    KeyCode::Char('f') => app.cycle_level_filter(),
                    KeyCode::Char('F') => app.follow = !app.follow,
                    KeyCode::Char('m') => app.toggle_bookmark(),
                    KeyCode::Char('b') => app.toggle_bookmarks_only(),
                    KeyCode::Char('e') => {
                        let out = Path::new("loglens-export.jsonl");
                        if let Err(err) = app.export_filtered(out) {
                            app.status_message = Some(err);
                        }
                    }
                    KeyCode::Char('c') => app.clear_filters(),
                    KeyCode::Char('d') => app.show_detail = !app.show_detail,
                    KeyCode::Char('J') => app.detail_scroll = app.detail_scroll.saturating_add(1),
                    KeyCode::Char('K') => app.detail_scroll = app.detail_scroll.saturating_sub(1),
                    _ => {}
                },
            }
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let (entries, offset) = match load_log_file(&cli.file) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::from(2);
        }
    };

    let filename = cli.file.display().to_string();
    let mut app = App::new(filename, entries, cli.follow);

    if let Some(level_str) = cli.level {
        let parsed = LogLevel::from_str_loose(&level_str);
        if parsed != LogLevel::Unknown {
            app.level_filter = Some(parsed);
        }
    }
    if let Some(query) = cli.search {
        app.search_query = query;
    }
    if app.level_filter.is_some() || !app.search_query.is_empty() {
        app.apply_filter();
    }

    if let Err(e) = run_tui(&mut app, &cli.file, offset) {
        eprintln!("terminal error: {}", e);
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}
