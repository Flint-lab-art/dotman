use std::io;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};

use crate::core::{
    config,
    error::DotError,
    file,
    store::{self, Entry},
};

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Self, DotError> {
        enable_raw_mode()?;
        if let Err(error) = execute!(io::stdout(), EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(error.into());
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

pub fn run() -> Result<(), DotError> {
    let mut guard = Some(TerminalGuard::enter()?);
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut entries = store::load()?.entry;
    let mut selected = 0usize;
    let mut message = String::from("j/k move  a apply  e edit  d remove  q quit");

    loop {
        terminal.draw(|frame| {
            let areas = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(3), Constraint::Length(1)])
                .split(frame.area());
            let panes = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(34), Constraint::Percentage(66)])
                .split(areas[0]);
            let rows = entries.iter().map(entry_line).collect::<Vec<_>>();
            let mut state = ListState::default();
            if !entries.is_empty() {
                state.select(Some(selected));
            }
            frame.render_stateful_widget(
                List::new(rows)
                    .block(Block::default().title("Entries").borders(Borders::ALL))
                    .highlight_style(
                        Style::default()
                            .bg(Color::DarkGray)
                            .add_modifier(Modifier::BOLD),
                    ),
                panes[0],
                &mut state,
            );
            let detail = entries
                .get(selected)
                .map(detail_text)
                .unwrap_or_else(|| Text::raw("No managed entries"));
            frame.render_widget(
                Paragraph::new(detail).block(
                    Block::default()
                        .title("Details / diff")
                        .borders(Borders::ALL),
                ),
                panes[1],
            );
            frame.render_widget(Paragraph::new(message.as_str()), areas[1]);
        })?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Char('q') => break,
                KeyCode::Down | KeyCode::Char('j') if !entries.is_empty() => {
                    selected = (selected + 1).min(entries.len() - 1);
                }
                KeyCode::Up | KeyCode::Char('k') if !entries.is_empty() => {
                    selected = selected.saturating_sub(1);
                }
                KeyCode::Char('a') if !entries.is_empty() => {
                    match file::apply(&entries[selected]) {
                        Ok(()) => message = format!("Applied {}", entries[selected].name),
                        Err(error) => message = error.to_string(),
                    }
                }
                KeyCode::Char('e') if !entries.is_empty() => {
                    let path = file::source_path(&entries[selected].source)?;
                    drop(guard.take());
                    let edit_result = crate::util::edit(&path);
                    guard = Some(TerminalGuard::enter()?);
                    terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
                    if let Err(error) = edit_result {
                        message = error.to_string();
                    }
                }
                KeyCode::Char('d') if !entries.is_empty() => {
                    let name = entries[selected].name.clone();
                    message = format!("Remove {name}? press y to confirm, any other key to cancel");
                    terminal.draw(|frame| {
                        frame.render_widget(Paragraph::new(message.as_str()), frame.area())
                    })?;
                    if let Event::Key(confirm) = event::read()? {
                        if confirm.code == KeyCode::Char('y') {
                            match file::remove(&name) {
                                Ok(_) => {
                                    entries.remove(selected);
                                    selected = selected.min(entries.len().saturating_sub(1));
                                    message = format!("Removed {name}");
                                }
                                Err(error) => message = error.to_string(),
                            }
                        } else {
                            message = String::from("Removal cancelled");
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn entry_line(entry: &Entry) -> ListItem<'static> {
    let status = file::status(entry)
        .map(|status| format!("{status:?}"))
        .unwrap_or_else(|error| error.to_string());
    ListItem::new(Line::from(vec![
        Span::styled(
            entry.name.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("  {status}  {}", entry.target)),
    ]))
}

fn detail_text(entry: &Entry) -> Text<'static> {
    let source_path = match file::source_path(&entry.source) {
        Ok(path) => path,
        Err(error) => return Text::raw(error.to_string()),
    };
    let source = match std::fs::read_to_string(source_path) {
        Ok(text) => text,
        Err(error) => return Text::raw(error.to_string()),
    };
    let target_path = match config::expand(&entry.target) {
        Ok(path) => path,
        Err(error) => return Text::raw(error.to_string()),
    };
    let target = match std::fs::read_to_string(target_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Text::raw(format!(
                "Name: {}\nSource: {}\nTarget: {}\n\nTarget does not exist",
                entry.name, entry.source, entry.target
            ));
        }
        Err(error) => return Text::raw(error.to_string()),
    };
    let status = file::status(entry)
        .map(|status| format!("{status:?}"))
        .unwrap_or_else(|error| error.to_string());
    let mut lines = vec![
        Line::raw(format!("Name: {}", entry.name)),
        Line::raw(format!("Status: {status}")),
        Line::raw(format!("Source: {}", entry.source)),
        Line::raw(format!("Target: {}", entry.target)),
        Line::raw(""),
        Line::raw("Diff (target -> stored source):"),
    ];
    lines.extend(
        similar::TextDiff::from_lines(&target, &source)
            .iter_all_changes()
            .map(|change| {
                let color = match change.tag() {
                    similar::ChangeTag::Delete => Color::Red,
                    similar::ChangeTag::Insert => Color::Green,
                    similar::ChangeTag::Equal => Color::Reset,
                };
                Line::from(Span::styled(change.to_string(), Style::default().fg(color)))
            }),
    );
    Text::from(lines)
}
