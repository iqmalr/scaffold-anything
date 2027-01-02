use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::{Position, Rect},
};
use sany_core::{Choice, Config, RawConfig, Status};
use sany_write::write_project;

use super::{
    state::{CHOICE_FIELDS, FIELDS, State},
    tree::{self, TreeRow},
};

pub const LABEL: usize = 24;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    Quit,
    Done,
}

struct Edit {
    text: String,
    cursor: usize,
}

pub struct Item {
    pub value: String,
    pub selected: bool,
    pub planned: bool,
}

pub enum Kind {
    Text { text: String, cursor: usize },
    Scalar { items: Vec<Item> },
    List { items: Vec<Item>, inner: usize },
}

pub struct Row {
    pub field: &'static str,
    pub kind: Kind,
    pub explicit: bool,
    pub focusable: bool,
    pub focused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Form,
    Files,
}

pub enum Viewed<'a> {
    Text(&'a str),
    Binary(usize),
}

pub struct App {
    pub state: State,
    pub focus: usize,
    pub inner: usize,
    pub scroll: usize,
    pub pane: Pane,
    pub selected: usize,
    pub viewing: bool,
    pub view_scroll: usize,
    pub message: String,
    pub outcome: Option<String>,
    pub list_rows: Cell<usize>,
    pub form_area: Cell<Rect>,
    pub files_area: Cell<Rect>,
    pub form_offset: Cell<usize>,
    collapsed: BTreeSet<String>,
    dir: PathBuf,
    edits: BTreeMap<&'static str, Edit>,
    start: RawConfig,
    confirming: bool,
}

fn is_list(field: &str) -> bool {
    matches!(field, "communication" | "delivery")
}

fn resolved(config: &Config, field: &str) -> Vec<String> {
    let stack = &config.stack;
    match field {
        "project_name" => vec![config.project_name.clone()],
        "project_type" => vec![config.project_type.clone()],
        "architecture" => vec![config.architecture.clone()],
        "system_style" => vec![config.system_style.clone()],
        "communication" => config.communication.clone(),
        "example" => vec![config.example.clone()],
        "auth" => vec![config.auth.clone()],
        "delivery" => config.delivery.clone(),
        "stack.language" => vec![stack.language.clone()],
        "stack.language_version" => vec![stack.language_version.clone()],
        "stack.framework" => vec![stack.framework.clone()],
        "stack.database" => vec![stack.database.clone()],
        "stack.database_name" => vec![stack.database_name.clone()],
        "stack.data_access" => vec![stack.data_access.clone()],
        "stack.build_tool" => vec![stack.build_tool.clone()],
        "stack.group_id" => stack.group_id.clone().into_iter().collect(),
        _ => Vec::new(),
    }
}

impl App {
    pub fn new(state: State, dir: PathBuf) -> App {
        let start = state.raw();
        let mut app = App {
            state,
            focus: 0,
            inner: 0,
            scroll: 0,
            pane: Pane::Form,
            selected: 0,
            viewing: false,
            view_scroll: 0,
            message: String::new(),
            outcome: None,
            list_rows: Cell::new(1),
            form_area: Cell::new(Rect::default()),
            files_area: Cell::new(Rect::default()),
            form_offset: Cell::new(0),
            collapsed: BTreeSet::new(),
            dir,
            edits: BTreeMap::new(),
            start,
            confirming: false,
        };
        app.sync_edits();
        app.focus = app.next_focusable(FIELDS.len() - 1, 1);
        app
    }

    pub fn field(&self) -> &'static str {
        FIELDS[self.focus]
    }

    fn effective(&self, field: &str) -> Vec<String> {
        match self.state.answer(field) {
            Some(values) => values.to_vec(),
            None => self
                .state
                .preview
                .ready
                .as_ref()
                .map(|r| resolved(&r.config, field))
                .unwrap_or_default(),
        }
    }

    fn supported(&self, field: &str) -> Vec<String> {
        self.choices_for(field)
            .into_iter()
            .filter(|c| c.status == Status::Supported)
            .map(|c| c.value)
            .collect()
    }

    fn choices_for(&self, field: &str) -> Vec<Choice> {
        if field != "stack.language"
            && !is_list(field)
            && let Some(language) = self.effective("stack.language").into_iter().next()
        {
            let mut basis = RawConfig::default();
            basis.set("stack.language", vec![language]).ok();
            if let Ok(options) = sany_core::options(&basis, field) {
                return options.choices;
            }
        }
        self.state.choices(field)
    }

    fn focusable(&self, field: &str) -> bool {
        if CHOICE_FIELDS.contains(&field) {
            return self.supported(field).len() > 1;
        }
        field != "stack.group_id" || self.effective("stack.language") == ["java"]
    }

    fn next_focusable(&self, from: usize, step: isize) -> usize {
        let count = FIELDS.len() as isize;
        let mut at = from as isize;
        for _ in 0..count {
            at = (at + step).rem_euclid(count);
            if self.focusable(FIELDS[at as usize]) {
                return at as usize;
            }
        }
        from
    }

    pub fn rows(&self) -> Vec<Row> {
        FIELDS
            .iter()
            .enumerate()
            .map(|(index, field)| {
                let focused = index == self.focus;
                let explicit = self.state.answer(field).is_some();
                let kind = if CHOICE_FIELDS.contains(field) {
                    let current = self.effective(field);
                    let items = self
                        .state
                        .choices(field)
                        .into_iter()
                        .map(|c| Item {
                            selected: current.contains(&c.value),
                            planned: c.status == Status::Planned,
                            value: c.value,
                        })
                        .collect();
                    if is_list(field) {
                        Kind::List {
                            items,
                            inner: self.inner,
                        }
                    } else {
                        Kind::Scalar { items }
                    }
                } else {
                    match self.edits.get(field) {
                        Some(edit) => Kind::Text {
                            text: edit.text.clone(),
                            cursor: edit.cursor,
                        },
                        None => Kind::Text {
                            text: String::new(),
                            cursor: 0,
                        },
                    }
                };
                Row {
                    field,
                    kind,
                    explicit,
                    focusable: self.focusable(field),
                    focused,
                }
            })
            .collect()
    }

    pub fn placeholder(&self, field: &str) -> String {
        self.effective(field).join(",")
    }

    pub fn tree(&self) -> Vec<TreeRow> {
        match &self.state.preview.ready {
            Some(ready) => tree::rows(&ready.files, &self.collapsed),
            None => Vec::new(),
        }
    }

    fn row_count(&self) -> usize {
        self.tree().len()
    }

    fn max_scroll(&self) -> usize {
        self.row_count().saturating_sub(self.list_rows.get().max(1))
    }

    fn toggle(&mut self, path: &str) {
        if !self.collapsed.remove(path) {
            self.collapsed.insert(path.to_string());
        }
    }

    pub fn viewed(&self) -> Option<(&str, Viewed<'_>)> {
        let index = self.tree().get(self.selected)?.file?;
        let file = self.state.preview.ready.as_ref()?.files.get(index)?;
        let body = match std::str::from_utf8(&file.content) {
            Ok(text) => Viewed::Text(text),
            Err(_) => Viewed::Binary(file.content.len()),
        };
        Some((&file.path, body))
    }

    fn viewed_lines(&self) -> usize {
        match self.viewed() {
            Some((_, Viewed::Text(text))) => text.lines().count(),
            Some(_) => 1,
            None => 0,
        }
    }

    fn dirty(&self) -> bool {
        self.state.raw() != self.start
    }

    pub fn key(&mut self, key: KeyEvent) -> Action {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let quit = (control && key.code == KeyCode::Char('c'))
            || (key.code == KeyCode::Esc && !self.viewing);
        if quit {
            if self.confirming || !self.dirty() {
                return Action::Quit;
            }
            self.confirming = true;
            self.message = "press Esc again to quit".into();
            return Action::Continue;
        }
        if self.confirming {
            self.confirming = false;
            self.message.clear();
        }
        if control && key.code == KeyCode::Char('s') {
            return self.create();
        }
        if control && key.code == KeyCode::Char('f') {
            self.switch_pane();
            return Action::Continue;
        }
        if self.viewing {
            self.viewer_key(key.code);
        } else if self.pane == Pane::Files {
            self.files_key(key.code);
        } else {
            self.form_key(key);
        }
        Action::Continue
    }

    fn form_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Tab | KeyCode::Down => self.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => self.move_focus(-1),
            KeyCode::PageDown => {
                self.scroll = (self.scroll + 10).min(self.max_scroll());
            }
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            _ => self.edit(key),
        }
    }

    fn switch_pane(&mut self) {
        self.viewing = false;
        self.message.clear();
        self.pane = match self.pane {
            Pane::Form => Pane::Files,
            Pane::Files => Pane::Form,
        };
        self.selected = self.selected.min(self.row_count().saturating_sub(1));
        self.follow();
    }

    fn follow(&mut self) {
        let rows = self.list_rows.get().max(1);
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + rows {
            self.scroll = self.selected + 1 - rows;
        }
    }

    fn files_key(&mut self, code: KeyCode) {
        let rows = self.tree();
        let last = rows.len().saturating_sub(1);
        self.selected = self.selected.min(last);
        let Some(row) = rows.get(self.selected) else {
            return;
        };
        match code {
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => self.selected = (self.selected + 1).min(last),
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(10),
            KeyCode::PageDown => self.selected = (self.selected + 10).min(last),
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = last,
            KeyCode::Enter => match &row.dir {
                Some(path) => self.toggle(path),
                None => {
                    self.viewing = true;
                    self.view_scroll = 0;
                }
            },
            KeyCode::Char(' ') => {
                if let Some(path) = &row.dir {
                    self.toggle(path);
                }
            }
            KeyCode::Right => match &row.dir {
                Some(path) if !row.open => self.toggle(path),
                Some(_) => self.selected = (self.selected + 1).min(last),
                None => {}
            },
            KeyCode::Left => match &row.dir {
                Some(path) if row.open => self.toggle(path),
                _ => {
                    if let Some(at) = rows[..self.selected]
                        .iter()
                        .rposition(|r| r.depth < row.depth)
                    {
                        self.selected = at;
                    }
                }
            },
            _ => return,
        }
        self.follow();
    }

    pub fn mouse(&mut self, event: MouseEvent) {
        let acts = matches!(
            event.kind,
            MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        );
        if acts && self.confirming {
            self.confirming = false;
            self.message.clear();
        }
        let at = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::ScrollUp => self.wheel(at, -3),
            MouseEventKind::ScrollDown => self.wheel(at, 3),
            MouseEventKind::Down(MouseButton::Left) if !self.viewing => {
                if self.form_area.get().contains(at) {
                    self.click_form(at);
                } else if self.files_area.get().contains(at) {
                    self.click_files(at);
                }
            }
            _ => {}
        }
    }

    fn wheel(&mut self, at: Position, step: isize) {
        if self.viewing {
            let last = self.viewed_lines().saturating_sub(1);
            self.view_scroll = self.view_scroll.saturating_add_signed(step).min(last);
        } else if self.files_area.get().contains(at) {
            self.scroll = self
                .scroll
                .saturating_add_signed(step)
                .min(self.max_scroll());
        }
    }

    fn click_files(&mut self, at: Position) {
        let area = self.files_area.get();
        if at.y <= area.y || at.y + 1 >= area.bottom() {
            return;
        }
        let row = self.scroll + (at.y - area.y - 1) as usize;
        let rows = self.tree();
        let Some(entry) = rows.get(row) else {
            return;
        };
        let again = self.pane == Pane::Files && self.selected == row;
        self.pane = Pane::Files;
        self.selected = row;
        self.message.clear();
        match &entry.dir {
            Some(path) => self.toggle(path),
            None if again => {
                self.viewing = true;
                self.view_scroll = 0;
            }
            None => {}
        }
    }

    fn click_form(&mut self, at: Position) {
        let area = self.form_area.get();
        if at.y <= area.y || at.y + 1 >= area.bottom() || at.x <= area.x || at.x + 1 >= area.right()
        {
            return;
        }
        let index = self.form_offset.get() + (at.y - area.y - 1) as usize;
        let Some(&field) = FIELDS.get(index) else {
            return;
        };
        if !self.focusable(field) {
            return;
        }
        self.pane = Pane::Form;
        self.focus = index;
        self.inner = 0;
        self.message.clear();
        let col = ((at.x - area.x - 1) as usize).saturating_sub(LABEL);
        if !CHOICE_FIELDS.contains(&field) {
            if let Some(edit) = self.edits.get_mut(field) {
                edit.cursor = col.min(edit.text.chars().count());
            }
        } else if is_list(field) {
            let supported = self.supported(field);
            let mut start = 0;
            for choice in self.state.choices(field) {
                let width = 4 + choice.value.chars().count() + 2;
                if col < start + width {
                    if choice.status == Status::Supported
                        && let Some(at) = supported.iter().position(|v| *v == choice.value)
                    {
                        self.inner = at;
                        self.choose(field, KeyCode::Char(' '));
                    }
                    return;
                }
                start += width;
            }
        } else {
            let width = self
                .effective(field)
                .first()
                .map_or(0, |v| v.chars().count());
            if col < 2 {
                self.choose(field, KeyCode::Left);
            } else if (width + 2..width + 4).contains(&col) {
                self.choose(field, KeyCode::Right);
            }
        }
    }

    fn viewer_key(&mut self, code: KeyCode) {
        let last = self.viewed_lines().saturating_sub(1);
        match code {
            KeyCode::Esc => self.viewing = false,
            KeyCode::Up => self.view_scroll = self.view_scroll.saturating_sub(1),
            KeyCode::Down => self.view_scroll = (self.view_scroll + 1).min(last),
            KeyCode::PageUp => self.view_scroll = self.view_scroll.saturating_sub(10),
            KeyCode::PageDown => self.view_scroll = (self.view_scroll + 10).min(last),
            KeyCode::Home => self.view_scroll = 0,
            KeyCode::End => self.view_scroll = last,
            _ => {}
        }
    }

    fn move_focus(&mut self, step: isize) {
        self.focus = self.next_focusable(self.focus, step);
        self.inner = 0;
        self.message.clear();
    }

    fn edit(&mut self, key: KeyEvent) {
        let field = self.field();
        if CHOICE_FIELDS.contains(&field) {
            self.choose(field, key.code);
        } else if !key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT)
        {
            self.type_into(field, key.code);
        }
    }

    fn choose(&mut self, field: &'static str, code: KeyCode) {
        let supported = self.supported(field);
        let multi = is_list(field);
        let step = match code {
            KeyCode::Left => -1,
            KeyCode::Right => 1,
            KeyCode::Char(' ') | KeyCode::Enter if multi => {
                if let Some(value) = supported.get(self.inner) {
                    let mut now = self.effective(field);
                    match now.iter().position(|v| v == value) {
                        Some(at) => {
                            now.remove(at);
                        }
                        None => now.push(value.clone()),
                    }
                    self.apply(field, now);
                }
                return;
            }
            _ => return,
        };
        if multi {
            let count = supported.len() as isize;
            self.inner = (self.inner as isize + step).rem_euclid(count) as usize;
            return;
        }
        let current = self.effective(field);
        let at = supported
            .iter()
            .position(|v| current.contains(v))
            .unwrap_or(0) as isize;
        let next = (at + step).rem_euclid(supported.len() as isize) as usize;
        self.apply(field, vec![supported[next].clone()]);
    }

    fn type_into(&mut self, field: &'static str, code: KeyCode) {
        let edit = self.edits.entry(field).or_insert(Edit {
            text: String::new(),
            cursor: 0,
        });
        let chars = edit.text.chars().count();
        let byte =
            |text: &str, at: usize| text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
        match code {
            KeyCode::Char(c) => {
                let at = byte(&edit.text, edit.cursor);
                edit.text.insert(at, c);
                edit.cursor += 1;
            }
            KeyCode::Backspace if edit.cursor > 0 => {
                edit.cursor -= 1;
                let at = byte(&edit.text, edit.cursor);
                edit.text.remove(at);
            }
            KeyCode::Delete if edit.cursor < chars => {
                let at = byte(&edit.text, edit.cursor);
                edit.text.remove(at);
            }
            KeyCode::Left => edit.cursor = edit.cursor.saturating_sub(1),
            KeyCode::Right => edit.cursor = (edit.cursor + 1).min(chars),
            KeyCode::Home => edit.cursor = 0,
            KeyCode::End => edit.cursor = chars,
            _ => return,
        }
        let (text, cursor) = (edit.text.clone(), edit.cursor);
        self.apply(field, vec![text]);
        if let Some(edit) = self.edits.get_mut(field) {
            edit.cursor = cursor.min(edit.text.chars().count());
        }
    }

    fn apply(&mut self, field: &'static str, values: Vec<String>) {
        match self.state.set(field, values) {
            Ok(changed) => {
                self.message = if changed.is_empty() {
                    String::new()
                } else {
                    format!("also changed: {}", changed.join(", "))
                };
            }
            Err(message) => self.message = message,
        }
        self.state.refresh();
        self.sync_edits();
    }

    fn sync_edits(&mut self) {
        for field in FIELDS.into_iter().filter(|f| !CHOICE_FIELDS.contains(f)) {
            let want = self
                .state
                .answer(field)
                .map(|v| v.concat())
                .unwrap_or_default();
            let have = self.edits.get(field).map(|e| e.text.as_str()).unwrap_or("");
            if want != have {
                let cursor = want.chars().count();
                self.edits.insert(field, Edit { text: want, cursor });
            }
        }
    }

    fn create(&mut self) -> Action {
        let preview = &self.state.preview;
        if let Some(issue) = preview.issues.first() {
            self.message = format!("fix first: {}: {}", issue.field, issue.message);
            return Action::Continue;
        }
        if let Some(error) = &preview.error {
            self.message = error.clone();
            return Action::Continue;
        }
        let Some(ready) = preview.ready.as_ref().filter(|_| !preview.stale) else {
            self.message = "nothing to create yet".into();
            return Action::Continue;
        };
        let target = self.dir.join(&ready.config.project_name);
        match write_project(&target, &ready.files) {
            Ok(()) => {
                self.outcome = Some(format!(
                    "created {} files in {}",
                    ready.files.len(),
                    target.display()
                ));
                Action::Done
            }
            Err(error) => {
                self.message = error.to_string();
                Action::Continue
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use ratatui::crossterm::event::KeyEvent;
    use sany_core::RawConfig;

    use super::*;

    fn app() -> App {
        App::new(State::new(&RawConfig::default()), PathBuf::from("."))
    }

    fn press(app: &mut App, code: KeyCode) -> Action {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn ctrl(app: &mut App, c: char) -> Action {
        app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL))
    }

    fn focus_on(app: &mut App, field: &str) {
        for _ in 0..FIELDS.len() {
            if app.field() == field {
                return;
            }
            press(app, KeyCode::Tab);
        }
        panic!("{field} never got the focus");
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sany-tui-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    #[test]
    fn the_first_field_has_the_focus_and_single_choice_fields_are_skipped() {
        let mut app = app();
        assert_eq!(app.field(), "project_name");
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..FIELDS.len() * 2 {
            press(&mut app, KeyCode::Tab);
            seen.insert(app.field());
        }
        assert!(seen.contains("stack.language"));
        assert!(!seen.contains("stack.database"));
        assert!(!seen.contains("project_type"));
        assert!(!seen.contains("stack.group_id"));
    }

    #[test]
    fn arrows_cycle_a_choice_and_the_preview_follows() {
        let mut app = app();
        focus_on(&mut app, "stack.language");
        press(&mut app, KeyCode::Right);
        let ready = app.state.preview.ready.as_ref().unwrap();
        assert_eq!(ready.config.stack.language, "go");
        assert!(app.message.is_empty() || app.message.starts_with("also changed"));
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Left);
        let ready = app.state.preview.ready.as_ref().unwrap();
        assert_eq!(ready.config.stack.language, "java");
    }

    #[test]
    fn a_choice_cycles_only_inside_the_current_language() {
        let mut app = app();
        focus_on(&mut app, "stack.language");
        press(&mut app, KeyCode::Left);
        focus_on(&mut app, "stack.build_tool");
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..6 {
            press(&mut app, KeyCode::Right);
            let ready = app.state.preview.ready.as_ref().unwrap();
            assert_eq!(ready.config.stack.language, "java");
            seen.insert(ready.config.stack.build_tool.clone());
        }
        assert_eq!(seen, ["gradle".to_string(), "maven".to_string()].into());
        assert_eq!(app.state.answer("stack.language").unwrap(), ["java"]);
    }

    #[test]
    fn a_field_with_one_value_for_the_language_is_not_focusable() {
        let mut app = app();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..FIELDS.len() * 2 {
            press(&mut app, KeyCode::Tab);
            seen.insert(app.field());
        }
        assert!(!seen.contains("stack.framework"));
        assert!(!seen.contains("stack.build_tool"));
        assert!(!seen.contains("stack.data_access"));
        assert!(seen.contains("stack.language"));
        assert!(seen.contains("example"));
    }

    #[test]
    fn group_id_gets_the_focus_only_for_java() {
        let mut app = app();
        focus_on(&mut app, "stack.language");
        press(&mut app, KeyCode::Left);
        assert_eq!(
            app.state.answer("stack.language"),
            Some(&["java".to_string()][..])
        );
        focus_on(&mut app, "stack.group_id");
    }

    #[test]
    fn typing_edits_the_name_and_an_empty_name_blocks_create() {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(
            app.state.answer("project_name"),
            Some(&["my-api2".to_string()][..])
        );
        for _ in 0.."my-api2".len() {
            press(&mut app, KeyCode::Backspace);
        }
        assert_eq!(app.state.answer("project_name"), None);
        assert_eq!(ctrl(&mut app, 's'), Action::Continue);
        assert!(app.message.starts_with("fix first: project_name"));
        assert!(app.outcome.is_none());
    }

    #[test]
    fn the_cursor_moves_inside_the_text() {
        let mut app = app();
        press(&mut app, KeyCode::Home);
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::End);
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Delete);
        press(&mut app, KeyCode::Right);
        assert_eq!(
            app.state.answer("project_name"),
            Some(&["xmy-ap".to_string()][..])
        );
    }

    #[test]
    fn space_toggles_the_delivery_items() {
        let mut app = app();
        focus_on(&mut app, "delivery");
        press(&mut app, KeyCode::Char(' '));
        assert!(
            app.state
                .preview
                .issues
                .iter()
                .any(|i| i.field == "delivery")
        );
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Char(' '));
        assert!(app.state.preview.issues.is_empty());
        let mut now = app.state.answer("delivery").unwrap().to_vec();
        now.sort();
        assert_eq!(now, ["compose", "docker"]);
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(app.state.answer("delivery").unwrap().len(), 1);
    }

    fn open_files(app: &mut App) {
        ctrl(app, 'f');
        assert_eq!(app.pane, Pane::Files);
    }

    fn select(app: &mut App, path: &str) {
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

    fn names(app: &App) -> Vec<String> {
        app.tree().into_iter().map(|row| row.name).collect()
    }

    #[test]
    fn control_f_switches_the_pane_and_arrows_pick_a_file() {
        let mut app = app();
        assert_eq!(app.pane, Pane::Form);
        open_files(&mut app);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.selected, 1);
        press(&mut app, KeyCode::Up);
        press(&mut app, KeyCode::Up);
        assert_eq!(app.selected, 0);
        press(&mut app, KeyCode::End);
        assert_eq!(app.selected, app.row_count() - 1);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.selected, app.row_count() - 1);
        press(&mut app, KeyCode::Home);
        assert_eq!(app.selected, 0);
        ctrl(&mut app, 'f');
        assert_eq!(app.pane, Pane::Form);
        let before = app.state.answer("project_name").map(|v| v.to_vec());
        press(&mut app, KeyCode::Char('x'));
        assert_ne!(app.state.answer("project_name").map(|v| v.to_vec()), before);
    }

    #[test]
    fn keys_in_the_file_pane_do_not_edit_the_form() {
        let mut app = app();
        open_files(&mut app);
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.state.answer("project_name").unwrap(), ["my-api"]);
    }

    #[test]
    fn the_file_list_is_a_tree_with_folders_that_fold() {
        let mut app = app();
        open_files(&mut app);
        let rows = names(&app);
        assert_eq!(rows[0], "migrations");
        assert!(rows.contains(&"item_service.rs".to_string()));
        let full = rows.len();
        press(&mut app, KeyCode::Enter);
        assert!(!app.viewing);
        assert_eq!(names(&app).len(), full - 1);
        press(&mut app, KeyCode::Right);
        assert_eq!(names(&app).len(), full);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.selected, 1);
        press(&mut app, KeyCode::Left);
        assert_eq!(app.selected, 0);
        press(&mut app, KeyCode::Left);
        assert_eq!(names(&app).len(), full - 1);
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(names(&app).len(), full);
    }

    #[test]
    fn left_on_a_file_goes_to_its_folder_and_a_folded_folder_keeps_its_state() {
        let mut app = app();
        open_files(&mut app);
        select(&mut app, "src/domain/item.rs");
        press(&mut app, KeyCode::Left);
        assert!(app.tree()[app.selected].dir.is_some());
        assert_eq!(app.tree()[app.selected].name, "domain");
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Char('x'));
        assert!(!names(&app).contains(&"item.rs".to_string()));
        ctrl(&mut app, 'f');
        ctrl(&mut app, 'f');
        assert!(!names(&app).contains(&"item.rs".to_string()));
    }

    #[test]
    fn the_viewer_opens_scrolls_within_bounds_and_closes_on_escape() {
        let mut app = app();
        open_files(&mut app);
        select(&mut app, "Cargo.toml");
        press(&mut app, KeyCode::Enter);
        assert!(app.viewing);
        let lines = app.viewed_lines();
        assert!(lines > 1);
        press(&mut app, KeyCode::Up);
        assert_eq!(app.view_scroll, 0);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.view_scroll, 1);
        press(&mut app, KeyCode::End);
        assert_eq!(app.view_scroll, lines - 1);
        for _ in 0..5 {
            press(&mut app, KeyCode::PageDown);
        }
        assert_eq!(app.view_scroll, lines - 1);
        press(&mut app, KeyCode::PageUp);
        assert_eq!(app.view_scroll, (lines - 1).saturating_sub(10));
        press(&mut app, KeyCode::Home);
        assert_eq!(app.view_scroll, 0);
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Continue);
        assert!(!app.viewing);
        assert_eq!(app.pane, Pane::Files);
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Quit);
    }

    #[test]
    fn a_binary_file_shows_its_size() {
        let mut app = app();
        focus_on(&mut app, "stack.language");
        press(&mut app, KeyCode::Left);
        focus_on(&mut app, "stack.build_tool");
        while app.state.answer("stack.build_tool") != Some(&["gradle".to_string()][..]) {
            press(&mut app, KeyCode::Right);
        }
        open_files(&mut app);
        select(&mut app, "gradle/wrapper/gradle-wrapper.jar");
        press(&mut app, KeyCode::Enter);
        let size = app
            .state
            .preview
            .ready
            .as_ref()
            .unwrap()
            .files
            .iter()
            .find(|f| f.path == "gradle/wrapper/gradle-wrapper.jar")
            .unwrap()
            .content
            .len();
        match app.viewed() {
            Some((path, Viewed::Binary(n))) => {
                assert_eq!(path, "gradle/wrapper/gradle-wrapper.jar");
                assert_eq!(n, size);
            }
            _ => panic!("expected a binary file"),
        }
        press(&mut app, KeyCode::End);
        assert_eq!(app.view_scroll, 0);
    }

    #[test]
    fn page_down_in_the_form_stops_at_the_file_count() {
        let mut app = app();
        for _ in 0..100 {
            press(&mut app, KeyCode::PageDown);
        }
        assert_eq!(app.scroll, app.row_count() - 1);
        press(&mut app, KeyCode::PageUp);
        assert_eq!(app.scroll, app.row_count() - 11);
    }

    #[test]
    fn a_clean_form_quits_at_once() {
        let mut app = app();
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Quit);
        assert_eq!(ctrl(&mut app, 'c'), Action::Quit);
    }

    #[test]
    fn a_changed_form_asks_before_quitting() {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Continue);
        assert_eq!(app.message, "press Esc again to quit");
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Quit);

        let mut app = self::app();
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(ctrl(&mut app, 'c'), Action::Continue);
        assert_eq!(ctrl(&mut app, 'c'), Action::Quit);

        let mut app = self::app();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Tab);
        assert!(app.message.is_empty());
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Continue);
    }

    #[test]
    fn changing_a_value_back_is_not_a_change() {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Backspace);
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Quit);
    }

    #[test]
    fn a_prefilled_form_is_clean_until_changed() {
        let mut raw = RawConfig::default();
        raw.set("project_name", vec!["demo".into()]).unwrap();
        let mut app = App::new(State::new(&raw), PathBuf::from("."));
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Quit);
    }

    #[test]
    fn escape_inside_the_viewer_never_quits_even_when_changed() {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        open_files(&mut app);
        select(&mut app, "Cargo.toml");
        press(&mut app, KeyCode::Enter);
        assert!(app.viewing);
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Continue);
        assert!(!app.viewing);
        assert!(app.message.is_empty());
    }

    #[test]
    fn escape_and_control_c_quit_without_writing() {
        let mut app = app();
        assert_eq!(press(&mut app, KeyCode::Esc), Action::Quit);
        assert_eq!(ctrl(&mut app, 'c'), Action::Quit);
        assert!(app.outcome.is_none());
    }

    #[test]
    fn control_s_writes_the_previewed_files() {
        let dir = scratch("write");
        let mut app = App::new(State::new(&RawConfig::default()), dir.clone());
        let files = app.state.preview.ready.as_ref().unwrap().files.clone();
        assert_eq!(ctrl(&mut app, 's'), Action::Done);
        assert_eq!(
            app.outcome.as_deref(),
            Some(
                format!(
                    "created {} files in {}",
                    files.len(),
                    dir.join("my-api").display()
                )
                .as_str()
            )
        );
        for file in files {
            let written = std::fs::read(dir.join("my-api").join(&file.path)).unwrap();
            assert_eq!(written, file.content, "{}", file.path);
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_refuses_a_non_empty_target_and_keeps_it() {
        let dir = scratch("busy");
        std::fs::create_dir_all(dir.join("my-api")).unwrap();
        std::fs::write(dir.join("my-api/keep.txt"), "mine").unwrap();
        let mut app = App::new(State::new(&RawConfig::default()), dir.clone());
        assert_eq!(ctrl(&mut app, 's'), Action::Continue);
        assert!(!app.message.is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join("my-api/keep.txt")).unwrap(),
            "mine"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_printed_command_gives_the_same_files() {
        let mut app = app();
        focus_on(&mut app, "stack.language");
        press(&mut app, KeyCode::Left);
        focus_on(&mut app, "auth");
        press(&mut app, KeyCode::Right);
        focus_on(&mut app, "delivery");
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Char(' '));
        let ready = app.state.preview.ready.as_ref().unwrap();
        assert!(app.state.preview.issues.is_empty());
        assert!(ready.command.contains("--delivery \"compose,docker\""));
        let words: Vec<String> = ready
            .command
            .replace('"', "")
            .split_whitespace()
            .map(String::from)
            .collect();
        let crate::Command::Create { fields, .. } =
            crate::Cli::try_parse_from(words).unwrap().command
        else {
            panic!("not a create command");
        };
        let (config, files) = crate::plan(fields.into_raw().ok().unwrap()).ok().unwrap();
        let files = sany_write::with_manifest(&config, files).unwrap();
        assert_eq!(files, ready.files);
    }

    fn files_of_printed_command(command: &str) -> Vec<sany_core::File> {
        let words: Vec<String> = command
            .replace(" \"\"", "=")
            .replace('"', "")
            .replace("--delivery =", "--delivery=")
            .split_whitespace()
            .map(String::from)
            .collect();
        let crate::Command::Create { fields, .. } =
            crate::Cli::try_parse_from(words).unwrap().command
        else {
            panic!("not a create command");
        };
        let (config, files) = crate::plan(fields.into_raw().ok().unwrap()).ok().unwrap();
        sany_write::with_manifest(&config, files).unwrap()
    }

    #[test]
    fn every_language_offers_mvc_and_the_command_gives_the_same_files() {
        for language in ["rust", "go", "java"] {
            let mut app = App::new(
                State::new(&RawConfig {
                    stack: Some(sany_core::RawStack {
                        language: Some(language.into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                PathBuf::from("."),
            );
            focus_on(&mut app, "architecture");
            press(&mut app, KeyCode::Right);
            let ready = app.state.preview.ready.as_ref().unwrap();
            assert!(app.state.preview.issues.is_empty(), "{language}");
            assert!(ready.command.contains("--architecture mvc"), "{language}");
            assert_eq!(files_of_printed_command(&ready.command), ready.files);
        }
    }

    #[test]
    fn every_language_offers_the_catalog_example_for_both_architectures_and_the_command_gives_the_same_files()
     {
        for (language, architecture) in [
            ("rust", "clean"),
            ("rust", "mvc"),
            ("go", "clean"),
            ("go", "mvc"),
            ("java", "clean"),
            ("java", "mvc"),
        ] {
            let mut app = App::new(
                State::new(&RawConfig {
                    architecture: Some(architecture.into()),
                    stack: Some(sany_core::RawStack {
                        language: Some(language.into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                PathBuf::from("."),
            );
            focus_on(&mut app, "example");
            press(&mut app, KeyCode::Right);
            let ready = app.state.preview.ready.as_ref().unwrap();
            assert!(
                app.state.preview.issues.is_empty(),
                "{language} {architecture}"
            );
            assert!(
                ready.command.contains("--example catalog"),
                "{language} {architecture}: {}",
                ready.command
            );
            assert!(
                ready
                    .files
                    .iter()
                    .any(|f| f.path.to_lowercase().contains("product")),
                "{language} {architecture}"
            );
            assert_eq!(files_of_printed_command(&ready.command), ready.files);
        }
    }

    #[test]
    fn go_offers_the_echo_framework_for_both_architectures_and_the_command_gives_the_same_files() {
        for architecture in ["clean", "mvc"] {
            let mut app = App::new(
                State::new(&RawConfig {
                    architecture: Some(architecture.into()),
                    stack: Some(sany_core::RawStack {
                        language: Some("go".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                PathBuf::from("."),
            );
            focus_on(&mut app, "stack.framework");
            press(&mut app, KeyCode::Right);
            let ready = app.state.preview.ready.as_ref().unwrap();
            assert!(app.state.preview.issues.is_empty(), "{architecture}");
            assert!(
                ready.command.contains("--framework echo"),
                "{architecture}: {}",
                ready.command
            );
            assert_eq!(files_of_printed_command(&ready.command), ready.files);
        }
    }

    #[test]
    fn every_language_offers_mvc_with_jwt_and_the_command_gives_the_same_files() {
        for language in ["rust", "go", "java"] {
            let mut app = App::new(
                State::new(&RawConfig {
                    stack: Some(sany_core::RawStack {
                        language: Some(language.into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                PathBuf::from("."),
            );
            focus_on(&mut app, "architecture");
            press(&mut app, KeyCode::Right);
            focus_on(&mut app, "auth");
            press(&mut app, KeyCode::Right);
            let ready = app.state.preview.ready.as_ref().unwrap();
            assert!(app.state.preview.issues.is_empty(), "{language}");
            assert!(ready.command.contains("--architecture mvc"), "{language}");
            assert!(ready.command.contains("--auth jwt"), "{language}");
            assert!(
                ready
                    .files
                    .iter()
                    .any(|f| f.path.contains("auth_controller")
                        || f.path.ends_with("AuthController.java")),
                "{language}"
            );
            assert_eq!(files_of_printed_command(&ready.command), ready.files);
        }
    }
}
