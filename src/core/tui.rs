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
    file::{self, Status},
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

#[derive(Clone, Copy)]
enum Filter {
    All,
    NeedsAttention,
    Different,
    Synced,
}

impl Filter {
    fn next(self) -> Self {
        match self {
            Self::All => Self::NeedsAttention,
            Self::NeedsAttention => Self::Different,
            Self::Different => Self::Synced,
            Self::Synced => Self::All,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => crate::i18n::tr("all", "全部"),
            Self::NeedsAttention => crate::i18n::tr("needs-attention", "待处理"),
            Self::Different => crate::i18n::tr("different", "有差异"),
            Self::Synced => crate::i18n::tr("synced", "已同步"),
        }
    }

    fn accepts(self, status: Result<Status, String>) -> bool {
        match self {
            Self::All => true,
            Self::NeedsAttention => status != Ok(Status::Synced),
            Self::Different => status == Ok(Status::Different),
            Self::Synced => status == Ok(Status::Synced),
        }
    }
}

pub fn run() -> Result<(), DotError> {
    let mut guard = Some(TerminalGuard::enter()?);
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut entries = store::load()?.entry;
    let mut selected = 0usize;
    let mut detail_scroll = 0u16;
    let mut search = String::new();
    let mut searching = false;
    let mut filter = Filter::All;
    let mut message = crate::i18n::tr(
        "/ search  f filter  j/k select  PgUp/PgDn scroll  a apply  e edit  d remove  q quit",
        "/ 搜索  f 筛选  j/k 选择  PgUp/PgDn 滚动  a 应用  e 编辑  d 删除  q 退出",
    )
    .to_string();

    loop {
        let visible = visible_entries(&entries, &search, filter);
        selected = selected.min(visible.len().saturating_sub(1));
        terminal.draw(|frame| {
            let areas = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(4), Constraint::Length(2)])
                .split(frame.area());
            let panes = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
                .split(areas[0]);

            let rows = visible
                .iter()
                .map(|index| entry_line(&entries[*index]))
                .collect::<Vec<_>>();
            let mut state = ListState::default();
            if !visible.is_empty() {
                state.select(Some(selected));
            }
            frame.render_stateful_widget(
                List::new(rows)
                    .block(
                        Block::default()
                            .title(format!(
                                "{} · {} · {}",
                                crate::i18n::tr("Entries", "条目"),
                                filter.label(),
                                visible.len()
                            ))
                            .borders(Borders::ALL),
                    )
                    .highlight_style(
                        Style::default()
                            .bg(Color::DarkGray)
                            .add_modifier(Modifier::BOLD),
                    ),
                panes[0],
                &mut state,
            );
            let detail = visible
                .get(selected)
                .map(|index| detail_text(&entries[*index]))
                .unwrap_or_else(|| {
                    Text::raw(crate::i18n::tr(
                        "No matching entries. Press / to search or f to change filter.",
                        "没有匹配条目。按 / 搜索或按 f 更改筛选。",
                    ))
                });
            frame.render_widget(
                Paragraph::new(detail).scroll((detail_scroll, 0)).block(
                    Block::default()
                        .title(crate::i18n::tr("Details / diff", "详情 / 差异"))
                        .borders(Borders::ALL),
                ),
                panes[1],
            );
            let footer = if searching {
                format!(
                    "{}: {search}_  Enter {}  Esc {}  Backspace {}",
                    crate::i18n::tr("Search", "搜索"),
                    crate::i18n::tr("apply", "确定"),
                    crate::i18n::tr("cancel", "取消"),
                    crate::i18n::tr("erase", "删除字符")
                )
            } else {
                format!(
                    "{message}\n{}: {}  {}: {}",
                    crate::i18n::tr("Filter", "筛选"),
                    filter.label(),
                    crate::i18n::tr("Search", "搜索"),
                    if search.is_empty() {
                        crate::i18n::tr("none", "无")
                    } else {
                        &search
                    }
                )
            };
            frame.render_widget(Paragraph::new(footer), areas[1]);
        })?;

        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if searching {
            match key.code {
                KeyCode::Esc => searching = false,
                KeyCode::Enter => {
                    searching = false;
                    selected = 0;
                    detail_scroll = 0;
                }
                KeyCode::Backspace => {
                    search.pop();
                    selected = 0;
                }
                KeyCode::Char(character) => {
                    search.push(character);
                    selected = 0;
                }
                _ => {}
            }
            continue;
        }

        let visible = visible_entries(&entries, &search, filter);
        match key.code {
            KeyCode::Char('q') => break,
            KeyCode::Char('/') => searching = true,
            KeyCode::Char('f') => {
                filter = filter.next();
                selected = 0;
                detail_scroll = 0;
            }
            KeyCode::Down | KeyCode::Char('j') if !visible.is_empty() => {
                selected = (selected + 1).min(visible.len() - 1);
                detail_scroll = 0;
            }
            KeyCode::Up | KeyCode::Char('k') if !visible.is_empty() => {
                selected = selected.saturating_sub(1);
                detail_scroll = 0;
            }
            KeyCode::PageDown | KeyCode::Char('J') => {
                detail_scroll = detail_scroll.saturating_add(12)
            }
            KeyCode::PageUp | KeyCode::Char('K') => {
                detail_scroll = detail_scroll.saturating_sub(12)
            }
            KeyCode::Char('a') if let Some(index) = visible.get(selected) => {
                let entry = &entries[*index];
                if config::expand(&entry.target)?.exists()
                    && !confirm(
                        &mut terminal,
                        &format!(
                            "{} {}？",
                            crate::i18n::tr("Replace existing target", "替换已有目标文件"),
                            entry.target
                        ),
                    )?
                {
                    message = crate::i18n::tr("Apply cancelled", "已取消应用").to_string();
                    continue;
                }
                match file::apply(entry) {
                    Ok(Some(backup)) => {
                        message = format!(
                            "{} {} · {}: {}",
                            crate::i18n::tr("Applied", "已应用"),
                            entry.name,
                            crate::i18n::tr("backup", "备份"),
                            backup.display()
                        )
                    }
                    Ok(None) => {
                        message = format!("{} {}", crate::i18n::tr("Applied", "已应用"), entry.name)
                    }
                    Err(error) => message = crate::i18n::error_message(&error),
                }
            }
            KeyCode::Char('e') if let Some(index) = visible.get(selected) => {
                let path = file::source_path(&entries[*index].source)?;
                drop(guard.take());
                let edit_result = crate::util::edit(&path);
                guard = Some(TerminalGuard::enter()?);
                terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
                message = match edit_result {
                    Ok(()) => format!(
                        "{} {}",
                        crate::i18n::tr("Edited", "已编辑"),
                        entries[*index].name
                    ),
                    Err(error) => crate::i18n::error_message(&error),
                };
            }
            KeyCode::Char('d') if let Some(index) = visible.get(selected) => {
                let name = entries[*index].name.clone();
                if confirm(
                    &mut terminal,
                    &format!(
                        "{} {name}？{}",
                        crate::i18n::tr("Remove", "删除"),
                        crate::i18n::tr("This deletes the managed copy.", "这会删除托管副本。")
                    ),
                )? {
                    match file::remove(&name) {
                        Ok(_) => {
                            entries.retain(|entry| entry.name != name);
                            selected = selected.min(entries.len().saturating_sub(1));
                            message = format!("{} {name}", crate::i18n::tr("Removed", "已移除"));
                        }
                        Err(error) => message = crate::i18n::error_message(&error),
                    }
                } else {
                    message = crate::i18n::tr("Remove cancelled", "已取消删除").to_string();
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn visible_entries(entries: &[Entry], search: &str, filter: Filter) -> Vec<usize> {
    let query = search.to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            let status = file::status(entry).map_err(|error| crate::i18n::error_message(&error));
            filter.accepts(status)
                && (query.is_empty()
                    || entry.name.to_lowercase().contains(&query)
                    || entry.target.to_lowercase().contains(&query))
        })
        .map(|(index, _)| index)
        .collect()
}

fn confirm(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    prompt: &str,
) -> Result<bool, DotError> {
    terminal.draw(|frame| {
        let area = frame.area();
        frame.render_widget(
            Paragraph::new(format!("{prompt}  [y/N]")).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(crate::i18n::tr("Confirm", "确认")),
            ),
            area,
        );
    })?;
    loop {
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            return Ok(matches!(key.code, KeyCode::Char('y') | KeyCode::Char('Y')));
        }
    }
}

fn entry_line(entry: &Entry) -> ListItem<'static> {
    let status = file::status(entry)
        .map(|status| status.to_string())
        .unwrap_or_else(|error| crate::i18n::error_message(&error));
    let color = match status.as_str() {
        "synced" => Color::Green,
        "different" => Color::Yellow,
        _ => Color::Red,
    };
    ListItem::new(Line::from(vec![
        Span::styled(
            entry.name.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {}", localized_status(&status)),
            Style::default().fg(color),
        ),
    ]))
}

fn localized_status(status: &str) -> &str {
    match status {
        "synced" => crate::i18n::tr("synced", "已同步"),
        "different" => crate::i18n::tr("different", "有差异"),
        "source-missing" => crate::i18n::tr("source missing", "来源缺失"),
        "target-missing" => crate::i18n::tr("target missing", "目标缺失"),
        other => other,
    }
}

fn detail_text(entry: &Entry) -> Text<'static> {
    let status = file::status(entry)
        .map(|status| status.to_string())
        .unwrap_or_else(|error| crate::i18n::error_message(&error));
    let mut lines = vec![
        Line::raw(format!(
            "{}: {}",
            crate::i18n::tr("Name", "名称"),
            entry.name
        )),
        Line::raw(format!(
            "{}: {}",
            crate::i18n::tr("Status", "状态"),
            localized_status(&status)
        )),
        Line::raw(format!(
            "{}: {}",
            crate::i18n::tr("Source", "来源"),
            entry.source
        )),
        Line::raw(format!(
            "{}: {}",
            crate::i18n::tr("Target", "目标"),
            entry.target
        )),
        Line::raw(format!(
            "{}: {}",
            crate::i18n::tr("Backup", "备份"),
            if entry.backup {
                crate::i18n::tr("enabled", "启用")
            } else {
                crate::i18n::tr("disabled", "关闭")
            }
        )),
        Line::raw(""),
        Line::raw(crate::i18n::tr(
            "Diff (target -> stored source):",
            "差异（目标 -> 托管来源）：",
        )),
    ];
    let source_path = match file::source_path(&entry.source) {
        Ok(path) => path,
        Err(error) => {
            lines.push(Line::raw(crate::i18n::error_message(&error)));
            return Text::from(lines);
        }
    };
    let source = match std::fs::read_to_string(source_path) {
        Ok(text) => text,
        Err(error) => {
            lines.push(Line::raw(format!(
                "{}: {error}",
                crate::i18n::tr("Cannot read source", "无法读取来源文件")
            )));
            return Text::from(lines);
        }
    };
    let target_path = match config::expand(&entry.target) {
        Ok(path) => path,
        Err(error) => {
            lines.push(Line::raw(crate::i18n::error_message(&error)));
            return Text::from(lines);
        }
    };
    let target = match std::fs::read_to_string(target_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            lines.push(Line::raw(crate::i18n::tr(
                "Target does not exist",
                "目标文件不存在",
            )));
            return Text::from(lines);
        }
        Err(error) => {
            lines.push(Line::raw(format!(
                "{}: {error}",
                crate::i18n::tr("Cannot read target", "无法读取目标文件")
            )));
            return Text::from(lines);
        }
    };
    let diff = similar::TextDiff::from_lines(&target, &source);
    let additions = diff
        .iter_all_changes()
        .filter(|change| change.tag() == similar::ChangeTag::Insert)
        .count();
    let deletions = diff
        .iter_all_changes()
        .filter(|change| change.tag() == similar::ChangeTag::Delete)
        .count();
    let summary = if crate::i18n::is_chinese() {
        format!("新增 {additions} 行，删除 {deletions} 行")
    } else {
        format!("{additions} additions, {deletions} deletions")
    };
    lines.push(Line::raw(summary));
    lines.extend(diff.iter_all_changes().map(|change| {
        let style = match change.tag() {
            similar::ChangeTag::Delete => Style::default()
                .fg(Color::LightRed)
                .bg(Color::Rgb(48, 24, 24))
                .add_modifier(Modifier::BOLD),
            similar::ChangeTag::Insert => Style::default()
                .fg(Color::LightGreen)
                .bg(Color::Rgb(24, 48, 32))
                .add_modifier(Modifier::BOLD),
            similar::ChangeTag::Equal => Style::default().fg(Color::DarkGray),
        };
        let marker = match change.tag() {
            similar::ChangeTag::Delete => "-",
            similar::ChangeTag::Insert => "+",
            similar::ChangeTag::Equal => " ",
        };
        Line::from(vec![
            Span::styled(marker, style),
            Span::styled(change.to_string(), style),
        ])
    }));
    Text::from(lines)
}
