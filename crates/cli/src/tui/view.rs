use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};

use super::app::{App, Item, Kind};

const LABEL: usize = 24;
const MIN_WIDTH: u16 = 40;
const MIN_HEIGHT: u16 = 10;
const WIDE: u16 = 80;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        frame.render_widget(
            Paragraph::new(format!("terminal too small: need {MIN_WIDTH}x{MIN_HEIGHT}"))
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [main, footer] = Layout::vertical([Constraint::Min(3), Constraint::Length(2)]).areas(area);
    if area.width >= WIDE {
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)])
                .areas(main);
        let [files, command] =
            Layout::vertical([Constraint::Min(3), Constraint::Length(7)]).areas(right);
        form(frame, left, app);
        file_list(frame, files, app);
        summary(frame, command, app);
    } else {
        let [top, bottom] =
            Layout::vertical([Constraint::Min(3), Constraint::Length(7)]).areas(main);
        form(frame, top, app);
        summary(frame, bottom, app);
    }
    help(frame, footer, app);
}

fn items(list: &[Item], inner: Option<usize>) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for (index, item) in list.iter().enumerate() {
        let mark = if item.selected { "x" } else { " " };
        let mut style = Style::default();
        if item.planned {
            style = style.fg(Color::DarkGray);
        }
        if inner == Some(index) {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        spans.push(Span::styled(format!("[{mark}] {}  ", item.value), style));
    }
    spans
}

fn form(frame: &mut Frame, area: Rect, app: &App) {
    let rows = app.rows();
    let lines: Vec<ListItem> = rows
        .iter()
        .map(|row| {
            let mut spans = vec![Span::raw(format!("{:<LABEL$}", row.field))];
            let dim = Style::default().fg(Color::DarkGray);
            match &row.kind {
                Kind::Text { text, .. } if text.is_empty() => {
                    spans.push(Span::styled(app.placeholder(row.field), dim));
                }
                Kind::Text { text, .. } => spans.push(Span::raw(text.clone())),
                Kind::Scalar { items: list } => {
                    let shown = list.iter().find(|i| i.selected);
                    let value = shown.map_or(String::new(), |i| i.value.clone());
                    if row.focusable {
                        spans.push(Span::raw(format!("< {value} >")));
                    } else {
                        spans.push(Span::styled(value, dim));
                    }
                    if !row.explicit && row.focusable {
                        spans.push(Span::styled(" (default)", dim));
                    }
                }
                Kind::List { items: list, inner } => {
                    spans.extend(items(list, (row.focused).then_some(*inner)));
                }
            }
            let mut item = ListItem::new(Line::from(spans));
            if !row.focusable {
                item = item.style(Style::default().fg(Color::DarkGray));
            }
            item
        })
        .collect();
    let block = Block::default().borders(Borders::ALL).title(" Options ");
    let list = List::new(lines)
        .block(block)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    let mut state = ListState::default().with_selected(Some(app.focus));
    frame.render_stateful_widget(list, area, &mut state);
    if let Some(Kind::Text { cursor, .. }) = rows.get(app.focus).map(|r| &r.kind) {
        let y = area.y + 1 + (app.focus - state.offset()) as u16;
        let x = area.x + 1 + LABEL as u16 + *cursor as u16;
        if x < area.right() && y < area.bottom() {
            frame.set_cursor_position((x, y));
        }
    }
}

fn file_list(frame: &mut Frame, area: Rect, app: &App) {
    let (title, lines): (String, Vec<Line>) = match &app.state.preview.ready {
        Some(ready) => {
            let stale = if app.state.preview.stale {
                ", stale"
            } else {
                ""
            };
            (
                format!(" Files ({}{stale}) ", ready.files.len()),
                ready
                    .files
                    .iter()
                    .map(|f| Line::raw(f.path.clone()))
                    .collect(),
            )
        }
        None => (" Files ".into(), Vec::new()),
    };
    let style = if app.state.preview.stale {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let inner = area.height.saturating_sub(2) as usize;
    let scroll = app.scroll.min(lines.len().saturating_sub(inner));
    frame.render_widget(
        Paragraph::new(lines)
            .style(style)
            .scroll((scroll as u16, 0))
            .block(Block::default().borders(Borders::ALL).title(title)),
        area,
    );
}

fn summary(frame: &mut Frame, area: Rect, app: &App) {
    let preview = &app.state.preview;
    let mut lines: Vec<Line> = preview
        .issues
        .iter()
        .map(|i| {
            Line::styled(
                format!("{}: {}", i.field, i.message),
                Style::default().fg(Color::Red),
            )
        })
        .collect();
    if let Some(error) = &preview.error {
        lines.push(Line::styled(error.clone(), Style::default().fg(Color::Red)));
    }
    if lines.is_empty()
        && let Some(ready) = &preview.ready
    {
        lines.push(Line::raw(ready.command.clone()));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::ALL).title(" Command ")),
        area,
    );
}

fn help(frame: &mut Frame, area: Rect, app: &App) {
    let keys = "Tab/Up/Down field  Left/Right choose  Space toggle  Ctrl-S create  Esc quit";
    let lines = vec![
        Line::styled(app.message.clone(), Style::default().fg(Color::Yellow)),
        Line::styled(keys, Style::default().fg(Color::DarkGray)),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};
    use sany_core::RawConfig;

    use super::*;
    use crate::tui::state::State;

    fn screen(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn app() -> App {
        App::new(State::new(&RawConfig::default()), ".".into())
    }

    #[test]
    fn a_wide_screen_shows_the_form_the_files_and_the_command() {
        let text = screen(&app(), 100, 30);
        assert!(text.contains("Options"));
        assert!(text.contains("stack.language"));
        assert!(text.contains("Files (26"));
        assert!(text.contains("Cargo.toml"));
        assert!(text.contains("sany create my-api"));
        assert!(text.contains("Ctrl-S create"));
    }

    #[test]
    fn a_narrow_screen_drops_the_file_list_but_keeps_the_command() {
        let text = screen(&app(), 60, 24);
        assert!(text.contains("Options"));
        assert!(!text.contains("Files ("));
        assert!(text.contains("sany create my-api"));
    }

    #[test]
    fn a_tiny_screen_asks_for_more_room() {
        let text = screen(&app(), 30, 8);
        assert!(text.contains("terminal too small"));
        assert!(!text.contains("Options"));
    }

    #[test]
    fn an_invalid_name_shows_the_issue_and_marks_the_files_stale() {
        let mut app = app();
        for c in "_X".chars() {
            app.key(ratatui::crossterm::event::KeyEvent::new(
                ratatui::crossterm::event::KeyCode::Char(c),
                ratatui::crossterm::event::KeyModifiers::NONE,
            ));
        }
        let text = screen(&app, 100, 30);
        assert!(text.contains("stale"));
        assert!(text.contains("project_name:"));
    }

    #[test]
    fn a_short_screen_scrolls_the_form_to_the_focused_row() {
        let mut app = app();
        for _ in 0..8 {
            app.key(ratatui::crossterm::event::KeyEvent::new(
                ratatui::crossterm::event::KeyCode::Tab,
                ratatui::crossterm::event::KeyModifiers::NONE,
            ));
        }
        let text = screen(&app, 100, 12);
        assert!(text.contains(app.field()));
    }
}
