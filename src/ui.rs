use crate::app::{App, InputMode};
use crate::parser::LogLevel;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
    Frame,
};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(frame.area());

    draw_header(frame, app, chunks[0]);

    if app.show_detail {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(chunks[1]);
        draw_table(frame, app, main_chunks[0]);
        draw_detail(frame, app, main_chunks[1]);
    } else {
        draw_table(frame, app, chunks[1]);
    }

    draw_footer(frame, app, chunks[2]);
}

fn draw_header(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let level_label = app.level_filter.map(|l| l.as_str()).unwrap_or("ALL");

    let title_line = Line::from(vec![
        Span::styled(
            " loglens ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("  {}  |  ", app.filename)),
        Span::styled(
            format!("Shown: {}/{}", app.filtered.len(), app.entries.len()),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  |  "),
        Span::styled(
            format!("ERR:{} ", app.counts.error),
            Style::default().fg(Color::Red),
        ),
        Span::styled(
            format!("WRN:{} ", app.counts.warn),
            Style::default().fg(Color::Yellow),
        ),
        Span::styled(
            format!("INF:{} ", app.counts.info),
            Style::default().fg(Color::Green),
        ),
        Span::styled(
            format!("DBG:{} ", app.counts.debug),
            Style::default().fg(Color::Cyan),
        ),
        Span::raw(" |  Filter: "),
        Span::styled(
            level_label,
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(if app.follow { "  |  " } else { "" }),
        Span::styled(
            if app.follow { "FOLLOW" } else { "" },
            Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let header =
        Paragraph::new(title_line).block(Block::default().borders(Borders::ALL).title("Overview"));
    frame.render_widget(header, area);
}

fn draw_table(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    let header_cells = ["#", "Time", "Level", "Source", "Message"].iter().map(|h| {
        Cell::from(*h).style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
    });
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    let rows = app.filtered.iter().map(|&idx| {
        let entry = &app.entries[idx];
        let level_style = match entry.level {
            LogLevel::Error => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            LogLevel::Warn => Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
            LogLevel::Info => Style::default().fg(Color::Green),
            LogLevel::Debug => Style::default().fg(Color::Cyan),
            LogLevel::Trace => Style::default().fg(Color::DarkGray),
            LogLevel::Unknown => Style::default().fg(Color::Gray),
        };

        let marker = if app.bookmarks.contains(&idx) {
            format!("★{}", entry.line_number)
        } else {
            entry.line_number.to_string()
        };

        Row::new(vec![
            Cell::from(marker).style(if app.bookmarks.contains(&idx) {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::DarkGray)
            }),
            Cell::from(entry.timestamp.clone()).style(Style::default().fg(Color::Gray)),
            Cell::from(entry.level.as_str()).style(level_style),
            Cell::from(entry.source.clone()).style(Style::default().fg(Color::Blue)),
            Cell::from(entry.message.clone()),
        ])
    });

    let widths = [
        Constraint::Length(5),
        Constraint::Length(20),
        Constraint::Length(7),
        Constraint::Length(14),
        Constraint::Min(20),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::default().borders(Borders::ALL).title("Log Entries"))
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn draw_detail(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let content = match app.selected_entry() {
        Some(entry) => entry.pretty.as_str(),
        None => "No matching log entries.",
    };

    let detail = Paragraph::new(content)
        .wrap(Wrap { trim: false })
        .scroll((app.detail_scroll, 0))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Inspector (J/K scroll, d toggle)"),
        );
    frame.render_widget(detail, area);
}

fn draw_footer(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let (title, line) = match app.input_mode {
        InputMode::Searching => (
            "Search (Enter to apply, Esc to cancel)",
            Line::from(vec![
                Span::styled(
                    "/",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(&app.search_query),
                Span::styled("█", Style::default().fg(Color::Yellow)),
            ]),
        ),
        InputMode::Normal => {
            let search_badge = if app.search_query.is_empty() {
                String::new()
            } else {
                format!("  |  Search: \"{}\"", app.search_query)
            };
            let status_badge = app
                .status_message
                .as_ref()
                .map(|m| format!("  |  {}", m))
                .unwrap_or_default();
            (
                "Keybindings",
                Line::from(vec![
                    Span::styled("j/k", Style::default().fg(Color::Cyan)),
                    Span::raw(" move "),
                    Span::styled("/", Style::default().fg(Color::Cyan)),
                    Span::raw(" search "),
                    Span::styled("f", Style::default().fg(Color::Cyan)),
                    Span::raw(" level "),
                    Span::styled("m/b", Style::default().fg(Color::Cyan)),
                    Span::raw(" mark/only "),
                    Span::styled("e", Style::default().fg(Color::Cyan)),
                    Span::raw(" export "),
                    Span::styled("F", Style::default().fg(Color::Cyan)),
                    Span::raw(" follow "),
                    Span::styled("d", Style::default().fg(Color::Cyan)),
                    Span::raw(" detail "),
                    Span::styled("q", Style::default().fg(Color::Cyan)),
                    Span::raw(" quit"),
                    Span::styled(search_badge, Style::default().fg(Color::Yellow)),
                    Span::styled(status_badge, Style::default().fg(Color::Green)),
                ]),
            )
        }
    };

    let footer = Paragraph::new(line).block(Block::default().borders(Borders::ALL).title(title));
    frame.render_widget(footer, area);
}
