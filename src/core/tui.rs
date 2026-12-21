use std::io;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum FormKind {
    Import,
    Create,
}

struct EntryForm {
    kind: FormKind,
    fields: Vec<String>,
    active: usize,
}

impl EntryForm {
    fn new(kind: FormKind) -> Self {
        let count = 3;
        Self {
            kind,
            fields: vec![String::new(); count],
            active: 0,
        }
    }

    fn submit(&self) -> Result<Entry, DotError> {
        let (name, path, target) = if self.kind == FormKind::Import {
            let path = self.fields[0].trim();
            let inferred = std::path::Path::new(path)
                .file_name()
                .map(|part| {
                    part.to_string_lossy()
                        .trim_start_matches('.')
                        .replace('.', "-")
                })
                .unwrap_or_default();
            let name = if self.fields[1].trim().is_empty() {
                inferred
            } else {
                self.fields[1].trim().to_string()
            };
            let target = if self.fields[2].trim().is_empty() {
                path
            } else {
                self.fields[2].trim()
            };
            (name, path, target)
        } else {
            (self.fields[0].trim().to_string(), "", self.fields[1].trim())
        };
        if name.is_empty()
            || target.is_empty()
            || (self.kind == FormKind::Import && path.is_empty())
        {
            return Err(DotError::Message(
                crate::i18n::tr(
                    "Source path is required (new files also need a target path)",
                    "来源路径为必填项（新建文件还需填写目标路径）。",
                )
                .into(),
            ));
        }
        match self.kind {
            FormKind::Import => file::add(
                std::path::Path::new(path),
                &name,
                (target != path).then(|| target.to_string()),
            ),
            FormKind::Create => file::create(&name, target, &self.fields[2]),
        }
    }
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
    crate::logging::info("tui started");
    let mut guard = Some(TerminalGuard::enter()?);
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut entries = store::load()?.entry;
    let mut selected = 0usize;
    let mut detail_scroll = 0u16;
    let mut search = String::new();
    let mut searching = false;
    let mut form: Option<EntryForm> = None;
    let mut filter = Filter::All;
    let mut pending_g = false;
    let mut message = crate::i18n::tr(
        "/ search  A add path  n new file  f filter  j/k select  gg/G jump  a apply  s sync  q quit",
"/ 搜索  A 添加路径  n 新建文件  f 筛选  j/k 选择  gg/G 跳转  a 应用  s 同步  q 退出",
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
            if let Some(form) = form.as_ref() {
                render_form(frame, form);
            }
        })?;

        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if let Some(active_form) = form.as_mut() {
            match key.code {
                KeyCode::Esc => {
                    form = None;
                    message = crate::i18n::tr("Cancelled", "已取消").to_string();
                }
                KeyCode::Tab | KeyCode::Down => {
                    active_form.active = (active_form.active + 1) % active_form.fields.len();
                }
                KeyCode::BackTab | KeyCode::Up => {
                    active_form.active = active_form
                        .active
                        .checked_sub(1)
                        .unwrap_or(active_form.fields.len() - 1);
                }
                KeyCode::Backspace => {
                    active_form.fields[active_form.active].pop();
                }
                KeyCode::Enter if active_form.kind == FormKind::Import => {
                    if active_form.active + 1 < active_form.fields.len() {
                        active_form.active += 1;
                    } else {
                        match active_form.submit() {
                            Ok(entry) => {
                                entries.push(entry.clone());
                                selected = entries.len() - 1;
                                search.clear();
                                filter = Filter::All;
                                message = format!(
                                    "{} {}",
                                    crate::i18n::tr("Added", "已添加"),
                                    entry.name
                                );
                            }
                            Err(error) => message = crate::i18n::error_message(&error),
                        }
                        form = None;
                    }
                }
                KeyCode::Enter
                    if active_form.kind == FormKind::Create
                        && key.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    match active_form.submit() {
                        Ok(entry) => {
                            entries.push(entry.clone());
                            selected = entries.len() - 1;
                            search.clear();
                            filter = Filter::All;
                            message =
                                format!("{} {}", crate::i18n::tr("Created", "已创建"), entry.name);
                        }
                        Err(error) => message = crate::i18n::error_message(&error),
                    }
                    form = None;
                }
                KeyCode::Enter
                    if active_form.kind == FormKind::Create && active_form.active < 2 =>
                {
                    active_form.active += 1;
                }
                KeyCode::Enter if active_form.kind == FormKind::Create => {
                    active_form.fields[active_form.active].push('\n');
                }
                KeyCode::Char(character) => active_form.fields[active_form.active].push(character),
                _ => {}
            }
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
        if pending_g && key.code != KeyCode::Char('g') {
            pending_g = false;
        }
        match key.code {
            KeyCode::Char('q') => break,
            KeyCode::Char('g') if pending_g => {
                selected = 0;
                detail_scroll = 0;
                pending_g = false;
            }
            KeyCode::Char('g') => pending_g = true,
            KeyCode::Char('G') => {
                selected = visible.len().saturating_sub(1);
                detail_scroll = 0;
                pending_g = false;
            }
            KeyCode::Char('s') => {
                crate::logging::info("tui action=sync");
                message = crate::i18n::tr("Syncing...", "正在同步...").to_string();
                terminal.draw(|frame| {
                    frame.render_widget(Paragraph::new(message.as_str()), frame.area())
                })?;
                message = match crate::core::git::sync() {
                    Ok(()) => crate::i18n::tr("Sync complete", "同步完成").to_string(),
                    Err(error) => crate::i18n::error_message(&error),
                };
                info(&mut terminal, &message)?;
            }
            KeyCode::Char('/') => searching = true,
            KeyCode::Char('f') => {
                filter = filter.next();
                selected = 0;
                detail_scroll = 0;
            }
            KeyCode::Char('A') => {
                form = Some(EntryForm::new(FormKind::Import));
            }
            KeyCode::Char('n') => {
                form = Some(EntryForm::new(FormKind::Create));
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
                crate::logging::info(&format!("tui action=apply name={}", entry.name));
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
                crate::logging::info(&format!("tui action=edit name={}", entries[*index].name));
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
                match file::status(&entries[*index]) {
                    Ok(status) => crate::logging::info(&format!(
                        "tui edit finished name={} status={status}",
                        entries[*index].name
                    )),
                    Err(error) => crate::logging::error(&format!(
                        "tui edit status refresh failed name={} error={error:?}",
                        entries[*index].name
                    )),
                }
            }
            KeyCode::Char('d') if let Some(index) = visible.get(selected) => {
                let name = entries[*index].name.clone();
                crate::logging::info(&format!("tui action=remove requested name={name}"));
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

fn render_form(frame: &mut Frame<'_>, form: &EntryForm) {
    let area = centered_rect(
        78,
        if form.kind == FormKind::Create {
            62
        } else {
            48
        },
        frame.area(),
    );
    frame.render_widget(Clear, area);
    let title = match form.kind {
        FormKind::Import => crate::i18n::tr("Add file or directory", "添加文件或目录"),
        FormKind::Create => crate::i18n::tr("Create configuration", "新建配置"),
    };
    frame.render_widget(Block::default().borders(Borders::ALL).title(title), area);
    let labels = match form.kind {
        FormKind::Import => [
            crate::i18n::tr("Source path", "来源路径"),
            crate::i18n::tr("Name (optional)", "名称（可选）"),
            crate::i18n::tr("Target path (optional)", "目标路径（可选）"),
        ],
        FormKind::Create => [
            crate::i18n::tr("Entry name", "条目名称"),
            crate::i18n::tr("Target path", "目标路径"),
            crate::i18n::tr("Initial content", "初始内容"),
        ],
    };
    let constraints = if form.kind == FormKind::Create {
        vec![
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ]
    } else {
        vec![
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(2),
        ]
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .margin(1)
        .split(area);
    for (index, row) in rows.iter().take(3).enumerate() {
        let active = index == form.active;
        let label = if active {
            format!("› {}", labels[index])
        } else {
            labels[index].to_string()
        };
        let style = if active {
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        let mut value = form.fields[index].clone();
        if active {
            value.push('▏');
        }
        frame.render_widget(
            Paragraph::new(value)
                .style(style)
                .wrap(ratatui::widgets::Wrap { trim: false })
                .block(Block::default().borders(Borders::ALL).title(label)),
            *row,
        );
    }
    let hint = match form.kind {
        FormKind::Import => crate::i18n::tr(
            "Source required · name/target optional · Enter add · Esc cancel",
            "来源路径必填，名称/目标可选 · Enter 添加 · Esc 取消",
        ),
        FormKind::Create => crate::i18n::tr(
            "Tab next field · Ctrl-Enter create · Esc cancel",
            "Tab 切换字段 · Ctrl-Enter 创建 · Esc 取消",
        ),
    };
    frame.render_widget(Paragraph::new(hint).alignment(Alignment::Center), rows[3]);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(2));
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length((area.width - width) / 2),
            Constraint::Length(width),
            Constraint::Min(0),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length((area.height - height) / 2),
            Constraint::Length(height),
            Constraint::Min(0),
        ])
        .split(horizontal[1])[1]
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

fn info(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    message: &str,
) -> Result<(), DotError> {
    terminal.draw(|frame| {
        let area = centered_rect(80, 7, frame.area());
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(format!(
                "{message}\n\n{}",
                crate::i18n::tr("Enter / Esc to close", "按 Enter / Esc 关闭")
            ))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(crate::i18n::tr("Git sync", "Git 同步")),
            )
            .wrap(ratatui::widgets::Wrap { trim: true }),
            area,
        );
    })?;
    loop {
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && matches!(key.code, KeyCode::Enter | KeyCode::Esc)
        {
            return Ok(());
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
    if let Ok(source) = file::source_path(&entry.source)
        && source.is_dir()
    {
        return Text::raw(directory_detail(entry, &source));
    }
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

fn directory_detail(entry: &Entry, source: &std::path::Path) -> String {
    let status = file::status(entry)
        .map(|status| status.to_string())
        .unwrap_or_else(|error| crate::i18n::error_message(&error));
    let mut output = format!(
        "{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}: {}\n\n",
        crate::i18n::tr("Name", "名称"),
        entry.name,
        crate::i18n::tr("Status", "状态"),
        localized_status(&status),
        crate::i18n::tr("Source directory", "来源目录"),
        entry.source,
        crate::i18n::tr("Target directory", "目标目录"),
        entry.target,
        crate::i18n::tr("Backup", "备份"),
        if entry.backup {
            crate::i18n::tr("enabled", "启用")
        } else {
            crate::i18n::tr("disabled", "关闭")
        }
    );
    let target = match config::expand(&entry.target) {
        Ok(target) => target,
        Err(error) => return format!("{output}{}", crate::i18n::error_message(&error)),
    };
    for item in walkdir::WalkDir::new(source).follow_links(false) {
        let item = match item {
            Ok(item) => item,
            Err(error) => {
                output.push_str(&format!("\n{error}"));
                break;
            }
        };
        if !item.file_type().is_file() {
            continue;
        }
        let relative = match item.path().strip_prefix(source) {
            Ok(relative) => relative,
            Err(error) => {
                output.push_str(&format!("\n{error}"));
                break;
            }
        };
        let target_file = target.join(relative);
        let source_text = match std::fs::read_to_string(item.path()) {
            Ok(text) => text,
            Err(error) => {
                output.push_str(&format!("\n{}: {error}", relative.display()));
                continue;
            }
        };
        let target_text = match std::fs::read_to_string(target_file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                output.push_str(&format!("\n+ {}", relative.display()));
                continue;
            }
            Err(error) => {
                output.push_str(&format!("\n{}: {error}", relative.display()));
                continue;
            }
        };
        let diff = similar::TextDiff::from_lines(&target_text, &source_text);
        let additions = diff
            .iter_all_changes()
            .filter(|change| change.tag() == similar::ChangeTag::Insert)
            .count();
        let deletions = diff
            .iter_all_changes()
            .filter(|change| change.tag() == similar::ChangeTag::Delete)
            .count();
        if additions + deletions > 0 {
            output.push_str(&format!(
                "\n{} {} (+{additions} -{deletions})",
                relative.display(),
                crate::i18n::tr("changed", "已修改")
            ));
            for change in diff.iter_all_changes() {
                if change.tag() != similar::ChangeTag::Equal {
                    let marker = if change.tag() == similar::ChangeTag::Insert {
                        "+"
                    } else {
                        "-"
                    };
                    output.push_str(&format!("\n{marker}{}", change.to_string().trim_end()));
                }
            }
        }
    }
    output
}
