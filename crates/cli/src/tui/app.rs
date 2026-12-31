use std::{collections::BTreeMap, path::PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use sany_core::{Config, Status};
use sany_write::write_project;

use super::state::{CHOICE_FIELDS, FIELDS, State};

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

pub struct App {
    pub state: State,
    pub focus: usize,
    pub inner: usize,
    pub scroll: usize,
    pub message: String,
    pub outcome: Option<String>,
    dir: PathBuf,
    edits: BTreeMap<&'static str, Edit>,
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
        let mut app = App {
            state,
            focus: 0,
            inner: 0,
            scroll: 0,
            message: String::new(),
            outcome: None,
            dir,
            edits: BTreeMap::new(),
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
        self.state
            .choices(field)
            .into_iter()
            .filter(|c| c.status == Status::Supported)
            .map(|c| c.value)
            .collect()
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

    pub fn key(&mut self, key: KeyEvent) -> Action {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return Action::Quit,
            KeyCode::Char('c') if control => return Action::Quit,
            KeyCode::Char('s') if control => return self.create(),
            KeyCode::Tab | KeyCode::Down => self.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => self.move_focus(-1),
            KeyCode::PageDown => self.scroll += 10,
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            _ => self.edit(key),
        }
        Action::Continue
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
}
