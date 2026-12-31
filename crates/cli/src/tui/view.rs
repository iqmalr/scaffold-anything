use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};

use super::app::{App, Item, Kind, LABEL, Pane, Viewed};

const MIN_WIDTH: u16 = 40;
const MIN_HEIGHT: u16 = 10;
const WIDE: u16 = 80;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    app.form_area.set(Rect::default());
    app.files_area.set(Rect::default());
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        frame.render_widget(
            Paragraph::new(format!("terminal too small: need {MIN_WIDTH}x{MIN_HEIGHT}"))
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [main, footer] = Layout::vertical([Constraint::Min(3), Constraint::Length(3)]).areas(area);
    if app.viewing {
        viewer(frame, main, app);
    } else if area.width >= WIDE {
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
        match app.pane {
            Pane::Form => form(frame, top, app),
            Pane::Files => file_list(frame, top, app),
        }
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
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border(app, Pane::Form))
        .title(" Options ");
    let list = List::new(lines)
        .block(block)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    let mut state = ListState::default().with_selected(Some(app.focus));
    frame.render_stateful_widget(list, area, &mut state);
    app.form_area.set(area);
    app.form_offset.set(state.offset());
    if let Some(Kind::Text { cursor, .. }) = rows.get(app.focus).map(|r| &r.kind) {
        let y = area.y + 1 + (app.focus - state.offset()) as u16;
        let x = area.x + 1 + LABEL as u16 + *cursor as u16;
        if x < area.right() && y < area.bottom() {
            frame.set_cursor_position((x, y));
        }
    }
}

fn border(app: &App, pane: Pane) -> Style {
    if app.pane == pane {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    }
}

fn file_list(frame: &mut Frame, area: Rect, app: &App) {
    app.files_area.set(area);
    let stale = app.state.preview.stale;
    let rows = app.tree();
    let count = app
        .state
        .preview
        .ready
        .as_ref()
        .map_or(0, |ready| ready.files.len());
    let title = match (&app.state.preview.ready, stale) {
        (Some(_), true) => format!(" Files ({count}, stale) "),
        (Some(_), false) => format!(" Files ({count}) "),
        (None, _) => " Files ".to_string(),
    };
    let style = if stale {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let inner = area.height.saturating_sub(2) as usize;
    app.list_rows.set(inner);
    let focused = app.pane == Pane::Files;
    let scroll = app.scroll.min(rows.len().saturating_sub(inner));
    let lines: Vec<Line> = rows
        .iter()
        .enumerate()
        .skip(scroll)
        .take(inner)
        .map(|(index, row)| {
            let mut line_style = Style::default();
            if row.dir.is_some() {
                line_style = line_style.add_modifier(Modifier::BOLD);
            }
            if focused && index == app.selected {
                line_style = line_style.add_modifier(Modifier::REVERSED);
            }
            let marker = match (&row.dir, row.open) {
                (Some(_), true) => "\u{25be} ",
                (Some(_), false) => "\u{25b8} ",
                (None, _) => "  ",
            };
            Line::styled(
                format!("{}{marker}{}", "  ".repeat(row.depth), row.name),
                line_style,
            )
        })
        .collect();
    frame.render_widget(
        Paragraph::new(lines).style(style).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border(app, Pane::Files))
                .title(title),
        ),
        area,
    );
}

fn clean(line: &str) -> String {
    line.replace('\t', "    ")
        .chars()
        .map(|c| if c.is_control() { '\u{b7}' } else { c })
        .collect()
}

fn viewer(frame: &mut Frame, area: Rect, app: &App) {
    let Some((path, body)) = app.viewed() else {
        return;
    };
    let rows = area.height.saturating_sub(2) as usize;
    let (total, lines): (usize, Vec<Line>) = match body {
        Viewed::Text(text) => (
            text.lines().count(),
            text.lines()
                .skip(app.view_scroll)
                .take(rows)
                .map(|l| Line::raw(clean(l)))
                .collect(),
        ),
        Viewed::Binary(size) => (1, vec![Line::raw(format!("binary file, {size} bytes"))]),
    };
    let at = if total == 0 { 0 } else { app.view_scroll + 1 };
    let mark = if app.state.preview.stale {
        ", stale"
    } else {
        ""
    };
    let title = format!(" {path} (line {at} of {total}{mark}) ");
    let style = if app.state.preview.stale {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    frame.render_widget(
        Paragraph::new(lines)
            .style(style)
            .block(Block::default().borders(Borders::ALL).title(title)),
        area,
    );
}

fn summary(frame: &mut Frame, area: Rect, app: &App) {
    let preview = &app.state.preview;
    let mut lines: Vec<Line> = Vec::new();
    if preview.stale {
        lines.push(Line::styled(
            "showing the last valid files",
            Style::default().fg(Color::Yellow),
        ));
    }
    lines.extend(preview.issues.iter().map(|i| {
        Line::styled(
            format!("{}: {}", i.field, i.message),
            Style::default().fg(Color::Red),
        )
    }));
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
    let keys = if app.viewing {
        "Up/Down PgUp/PgDn Home/End scroll  Esc back  Ctrl-S create  Ctrl-C quit"
    } else if app.pane == Pane::Files {
        "Up/Down pick  Enter open  Left/Right fold  Ctrl-F form  Ctrl-S create  Esc quit"
    } else {
        "Tab field  Left/Right choose  Space toggle  Ctrl-F files  Ctrl-S create  Esc quit"
    };
    let [message, keys_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(area);
    frame.render_widget(
        Paragraph::new(Line::styled(
            app.message.clone(),
            Style::default().fg(Color::Yellow),
        )),
        message,
    );
    frame.render_widget(
        Paragraph::new(keys)
            .style(Style::default().fg(Color::DarkGray))
            .wrap(Wrap { trim: true }),
        keys_area,
    );
}

#[cfg(test)]
mod tests {
    use ratatui::{
        Terminal,
        backend::TestBackend,
        crossterm::event::{MouseButton, MouseEvent, MouseEventKind},
    };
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
        assert!(text.contains("\u{25be} src"));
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

    fn key(app: &mut App, code: ratatui::crossterm::event::KeyCode) {
        app.key(ratatui::crossterm::event::KeyEvent::new(
            code,
            ratatui::crossterm::event::KeyModifiers::NONE,
        ));
    }

    fn pick(app: &mut App, path: &str) {
        let index = app
            .state
            .preview
            .ready
            .as_ref()
            .unwrap()
            .files
            .iter()
            .position(|f| f.path == path)
            .unwrap();
        app.selected = app
            .tree()
            .iter()
            .position(|row| row.file == Some(index))
            .unwrap();
    }

    fn pane_key(app: &mut App) {
        app.key(ratatui::crossterm::event::KeyEvent::new(
            ratatui::crossterm::event::KeyCode::Char('f'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ));
    }

    #[test]
    fn the_pane_key_shows_the_file_list_on_a_narrow_screen() {
        let mut app = app();
        pane_key(&mut app);
        let text = screen(&app, 60, 24);
        assert!(text.contains("Files (26"));
        assert!(text.contains("\u{25b8} ") || text.contains("\u{25be} "));
        assert!(!text.contains("Options"));
        assert!(text.contains("sany create my-api"));
        pane_key(&mut app);
        let text = screen(&app, 60, 24);
        assert!(text.contains("Options"));
        assert!(!text.contains("Files ("));
    }

    #[test]
    fn the_viewer_shows_the_file_content_and_scrolls() {
        let mut app = app();
        pane_key(&mut app);
        pick(&mut app, "Cargo.toml");
        key(&mut app, ratatui::crossterm::event::KeyCode::Enter);
        let text = screen(&app, 100, 30);
        assert!(text.contains(" Cargo.toml (line 1 of"));
        assert!(text.contains("[package]"));
        assert!(!text.contains("Options"));
        assert!(text.contains("Esc back"));
        key(&mut app, ratatui::crossterm::event::KeyCode::Down);
        assert!(screen(&app, 100, 30).contains("(line 2 of"));
    }

    #[test]
    fn the_viewer_shows_the_size_of_a_binary_file() {
        let mut app = app();
        let focus = |app: &mut App, field: &str| {
            while app.field() != field {
                key(app, ratatui::crossterm::event::KeyCode::Tab);
            }
        };
        focus(&mut app, "stack.language");
        key(&mut app, ratatui::crossterm::event::KeyCode::Left);
        focus(&mut app, "stack.build_tool");
        while app.state.answer("stack.build_tool") != Some(&["gradle".to_string()][..]) {
            key(&mut app, ratatui::crossterm::event::KeyCode::Right);
        }
        pane_key(&mut app);
        let files = &app.state.preview.ready.as_ref().unwrap().files;
        let path = "gradle/wrapper/gradle-wrapper.jar";
        let size = files.iter().find(|f| f.path == path).unwrap().content.len();
        pick(&mut app, path);
        key(&mut app, ratatui::crossterm::event::KeyCode::Enter);
        let text = screen(&app, 100, 30);
        assert!(text.contains(&format!("binary file, {size} bytes")));
    }

    #[test]
    fn a_stale_preview_says_so_in_the_command_box_and_the_viewer() {
        let mut app = app();
        for c in "_X".chars() {
            key(&mut app, ratatui::crossterm::event::KeyCode::Char(c));
        }
        assert!(screen(&app, 100, 30).contains("showing the last valid files"));
        pane_key(&mut app);
        pick(&mut app, "Cargo.toml");
        key(&mut app, ratatui::crossterm::event::KeyCode::Enter);
        assert!(screen(&app, 100, 30).contains(", stale) "));
    }

    fn mouse(app: &mut App, kind: MouseEventKind, x: u16, y: u16) {
        app.mouse(MouseEvent {
            kind,
            column: x,
            row: y,
            modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
        });
    }

    fn click(app: &mut App, x: u16, y: u16) {
        mouse(app, MouseEventKind::Down(MouseButton::Left), x, y);
    }

    fn find(text: &str, needle: &str) -> (u16, u16) {
        for (y, line) in text.lines().enumerate() {
            if let Some(byte) = line.find(needle) {
                return (line[..byte].chars().count() as u16, y as u16);
            }
        }
        panic!("{needle} is not on the screen");
    }

    #[test]
    fn clicking_the_value_of_a_choice_only_focuses_it() {
        let mut app = app();
        let text = screen(&app, 100, 30);
        let (x, y) = find(&text, "example");
        click(&mut app, x + 24 + 3, y);
        assert_eq!(app.field(), "example");
        assert!(app.state.answer("example").is_none());
    }

    #[test]
    fn clicking_the_arrows_of_a_choice_changes_it() {
        let mut app = app();
        let text = screen(&app, 100, 30);
        let (x, y) = find(&text, "stack.language");
        click(&mut app, x + 24 + 7, y);
        assert_eq!(app.field(), "stack.language");
        let ready = app.state.preview.ready.as_ref().unwrap();
        assert_eq!(ready.config.stack.language, "go");
        let text = screen(&app, 100, 30);
        let (x, y) = find(&text, "stack.language");
        click(&mut app, x + 24, y);
        let ready = app.state.preview.ready.as_ref().unwrap();
        assert_eq!(ready.config.stack.language, "rust");
    }

    #[test]
    fn clicking_a_delivery_item_toggles_it() {
        let mut app = app();
        let text = screen(&app, 100, 30);
        let (x, y) = find(&text, "[ ] compose");
        click(&mut app, x + 2, y);
        assert_eq!(app.field(), "delivery");
        assert_eq!(app.state.answer("delivery").unwrap(), ["compose"]);
        click(&mut app, x + 2, y);
        assert!(app.state.answer("delivery").is_none_or(|v| v.is_empty()));
    }

    #[test]
    fn clicking_in_a_text_field_moves_the_cursor() {
        let mut app = app();
        let text = screen(&app, 100, 30);
        let (x, y) = find(&text, "project_name");
        click(&mut app, x + 24 + 2, y);
        key(&mut app, ratatui::crossterm::event::KeyCode::Char('Z'));
        assert_eq!(app.state.answer("project_name").unwrap(), ["myZ-api"]);
    }

    #[test]
    fn clicking_a_folder_folds_it_and_a_second_click_on_a_file_opens_it() {
        let mut app = app();
        let text = screen(&app, 100, 30);
        let (x, y) = find(&text, "\u{25be} migrations");
        let before = app.tree().len();
        click(&mut app, x + 3, y);
        assert_eq!(app.pane, Pane::Files);
        assert_eq!(app.tree().len(), before - 1);
        let text = screen(&app, 100, 30);
        assert!(text.contains("\u{25b8} migrations"));
        click(&mut app, x + 3, y);
        assert_eq!(app.tree().len(), before);
        let text = screen(&app, 100, 30);
        let (fx, fy) = find(&text, "  0001_create_items.sql");
        click(&mut app, fx + 4, fy);
        assert!(!app.viewing);
        click(&mut app, fx + 4, fy);
        assert!(app.viewing);
        let text = screen(&app, 100, 30);
        assert!(text.contains("0001_create_items.sql (line 1 of"));
    }

    #[test]
    fn the_wheel_scrolls_the_file_list_and_the_viewer() {
        let mut app = app();
        let text = screen(&app, 100, 14);
        let (x, y) = find(&text, "Files (");
        mouse(&mut app, MouseEventKind::ScrollDown, x + 2, y + 2);
        assert_eq!(app.scroll, 3);
        mouse(&mut app, MouseEventKind::ScrollDown, x + 2, y + 2);
        for _ in 0..50 {
            mouse(&mut app, MouseEventKind::ScrollDown, x + 2, y + 2);
        }
        assert_eq!(app.scroll, app.tree().len() - app.list_rows.get());
        mouse(&mut app, MouseEventKind::ScrollUp, x + 2, y + 2);
        assert_eq!(app.scroll, app.tree().len() - app.list_rows.get() - 3);
        pane_key(&mut app);
        pick(&mut app, "Cargo.toml");
        key(&mut app, ratatui::crossterm::event::KeyCode::Enter);
        screen(&app, 100, 14);
        mouse(&mut app, MouseEventKind::ScrollDown, 5, 5);
        assert_eq!(app.view_scroll, 3);
        mouse(&mut app, MouseEventKind::ScrollUp, 5, 5);
        mouse(&mut app, MouseEventKind::ScrollUp, 5, 5);
        assert_eq!(app.view_scroll, 0);
    }

    #[test]
    fn a_click_outside_the_panes_does_nothing() {
        let mut app = app();
        screen(&app, 100, 30);
        click(&mut app, 0, 0);
        click(&mut app, 99, 29);
        assert_eq!(app.field(), "project_name");
        assert!(!app.viewing);
    }

    #[test]
    fn a_click_cancels_the_quit_question() {
        let mut app = app();
        key(&mut app, ratatui::crossterm::event::KeyCode::Char('2'));
        key(&mut app, ratatui::crossterm::event::KeyCode::Esc);
        assert!(!app.message.is_empty());
        screen(&app, 100, 30);
        click(&mut app, 0, 0);
        assert!(app.message.is_empty());
    }

    #[test]
    fn a_valid_preview_has_no_stale_line() {
        assert!(!screen(&app(), 100, 30).contains("showing the last valid files"));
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
