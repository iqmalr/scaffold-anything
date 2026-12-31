use std::collections::BTreeMap;

use sany_core::{Choice, RawConfig, Status};

use super::preview::Preview;

pub const FIELDS: [&str; 16] = [
    "project_name",
    "stack.language",
    "stack.language_version",
    "stack.framework",
    "stack.build_tool",
    "stack.database",
    "stack.data_access",
    "stack.database_name",
    "stack.group_id",
    "project_type",
    "architecture",
    "system_style",
    "communication",
    "example",
    "auth",
    "delivery",
];

pub const CHOICE_FIELDS: [&str; 12] = [
    "stack.language",
    "stack.framework",
    "stack.build_tool",
    "stack.database",
    "stack.data_access",
    "project_type",
    "architecture",
    "system_style",
    "communication",
    "example",
    "auth",
    "delivery",
];

const DEFAULT_NAME: &str = "my-api";
const VERSION: &str = "stack.language_version";

pub struct State {
    answers: BTreeMap<&'static str, Vec<String>>,
    pub preview: Preview,
}

impl State {
    pub fn new(raw: &RawConfig) -> State {
        let mut answers = BTreeMap::new();
        for field in FIELDS {
            if let Some(values) = raw.get(field) {
                answers.insert(field, values);
            }
        }
        answers
            .entry("project_name")
            .or_insert_with(|| vec![DEFAULT_NAME.to_string()]);
        let mut state = State {
            answers,
            preview: Preview::default(),
        };
        state.refresh();
        state
    }

    pub fn raw(&self) -> RawConfig {
        let mut raw = RawConfig::default();
        for (field, values) in &self.answers {
            raw.set(field, values.clone()).ok();
        }
        raw
    }

    pub fn answer(&self, field: &str) -> Option<&[String]> {
        self.answers.get(field).map(Vec::as_slice)
    }

    pub fn choices(&self, field: &str) -> Vec<Choice> {
        let basis = if field == VERSION {
            self.raw()
        } else {
            RawConfig::default()
        };
        sany_core::options(&basis, field)
            .map(|o| o.choices)
            .unwrap_or_default()
    }

    pub fn set(&mut self, field: &str, values: Vec<String>) -> Result<Vec<&'static str>, String> {
        let field = FIELDS
            .iter()
            .copied()
            .find(|f| *f == field)
            .ok_or_else(|| format!("unknown field {field}"))?;
        let values: Vec<String> = values.into_iter().filter(|v| !v.is_empty()).collect();
        if CHOICE_FIELDS.contains(&field) {
            let choices = self.choices(field);
            for value in &values {
                match choices.iter().find(|c| &c.value == value) {
                    Some(c) if c.status == Status::Supported => {}
                    Some(_) => return Err(format!("{value} is planned, not supported yet")),
                    None => return Err(format!("{value} is not a value of {field}")),
                }
            }
        }
        if !CHOICE_FIELDS.contains(&field) && values.len() > 1 {
            return Err(format!("{field} takes one value"));
        }
        let before = self.answers.clone();
        if values.is_empty() {
            self.answers.remove(field);
        } else {
            self.answers.insert(field, values);
        }
        self.settle(field);
        Ok(FIELDS
            .into_iter()
            .filter(|f| *f != field && before.get(f) != self.answers.get(f))
            .collect())
    }

    fn settle(&mut self, keep: &str) {
        for _ in 0..FIELDS.len() {
            let mut moved = false;
            for field in CHOICE_FIELDS.into_iter().filter(|f| *f != keep) {
                let Some(current) = self.answers.get(field) else {
                    continue;
                };
                let allowed: Vec<String> = sany_core::options(&self.raw(), field)
                    .map(|o| o.choices)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|c| c.status == Status::Supported)
                    .map(|c| c.value)
                    .collect();
                if !current.iter().all(|v| allowed.contains(v)) {
                    self.answers.remove(field);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        if keep != VERSION
            && let Err(issues) = sany_core::resolve(self.raw())
            && issues.iter().any(|i| i.field == VERSION)
        {
            self.answers.remove(VERSION);
        }
    }

    pub fn refresh(&mut self) {
        let previous = self.preview.ready.take();
        self.preview = Preview::build(&self.raw(), previous);
    }
}

#[cfg(test)]
mod tests {
    use sany_core::{RawConfig, Status, Values};

    use super::*;

    fn raw(text: &str) -> RawConfig {
        sany_core::parse(text).unwrap()
    }

    fn from_combination(values: &BTreeMap<String, Values>) -> State {
        let mut raw = RawConfig::default();
        for (field, value) in values {
            let list = match value {
                Values::One(v) => vec![v.clone()],
                Values::Many(v) => v.clone(),
            };
            raw.set(field, list).unwrap();
        }
        State::new(&raw)
    }

    fn supported_values(state: &State, field: &str) -> Vec<Vec<String>> {
        let values: Vec<String> = state
            .choices(field)
            .into_iter()
            .filter(|c| c.status == Status::Supported)
            .map(|c| c.value)
            .collect();
        if field == "delivery" {
            return vec![vec![], vec!["docker".into()], values];
        }
        values.into_iter().map(|v| vec![v]).collect()
    }

    #[test]
    fn a_new_state_takes_the_given_answers_and_names_the_project() {
        let state = State::new(&raw("stack:\n  language: go"));
        assert_eq!(
            state.answer("stack.language"),
            Some(&["go".to_string()][..])
        );
        assert_eq!(
            state.answer("project_name"),
            Some(&["my-api".to_string()][..])
        );
        let ready = state.preview.ready.as_ref().unwrap();
        assert_eq!(ready.config.stack.language, "go");
        assert!(!state.preview.stale);
    }

    #[test]
    fn changing_the_language_clears_what_does_not_fit() {
        let mut state = State::new(&raw(
            "project_name: demo\nstack:\n  language: java\n  build_tool: gradle\n  data_access: jpa",
        ));
        let changed = state.set("stack.language", vec!["go".into()]).unwrap();
        state.refresh();
        assert!(changed.contains(&"stack.build_tool"));
        assert!(changed.contains(&"stack.data_access"));
        assert_eq!(state.answer("stack.build_tool"), None);
        let config = &state.preview.ready.as_ref().unwrap().config;
        assert_eq!(config.stack.language, "go");
        assert_eq!(config.stack.data_access, "pgx");
    }

    #[test]
    fn choosing_a_value_of_another_language_moves_the_language() {
        let mut state = State::new(&raw("project_name: demo\nstack:\n  language: go"));
        state.set("stack.data_access", vec!["jpa".into()]).unwrap();
        state.refresh();
        let config = &state.preview.ready.as_ref().unwrap().config;
        assert_eq!(config.stack.language, "java");
        assert_eq!(config.stack.data_access, "jpa");
    }

    #[test]
    fn a_version_that_does_not_fit_the_new_language_is_dropped() {
        let mut state = State::new(&raw(
            "project_name: demo\nstack:\n  language: rust\n  language_version: \"1.94\"",
        ));
        let changed = state.set("stack.language", vec!["java".into()]).unwrap();
        state.refresh();
        assert!(changed.contains(&"stack.language_version"));
        assert!(state.preview.ready.is_some());
    }

    #[test]
    fn every_supported_value_is_reachable_from_every_combination() {
        for combination in sany_core::supported() {
            for field in CHOICE_FIELDS {
                for values in supported_values(&from_combination(&combination.values), field) {
                    let mut state = from_combination(&combination.values);
                    state.set(field, values.clone()).unwrap();
                    let resolved = sany_core::resolve(state.raw());
                    assert!(
                        resolved.is_ok(),
                        "{} then {field}={values:?}: {resolved:?}",
                        combination.id
                    );
                }
            }
        }
    }

    #[test]
    fn a_planned_or_unknown_value_is_refused() {
        let mut state = State::new(&RawConfig::default());
        assert!(
            state
                .set("stack.language", vec!["typescript".into()])
                .unwrap_err()
                .contains("planned")
        );
        assert!(state.set("stack.language", vec!["cobol".into()]).is_err());
        assert!(state.set("nope", vec!["x".into()]).is_err());
        assert_eq!(state.answer("stack.language"), None);
    }

    #[test]
    fn a_refused_name_keeps_the_last_good_files_and_marks_them_stale() {
        let mut state = State::new(&RawConfig::default());
        let good = state.preview.ready.as_ref().unwrap().files.len();
        state.set("project_name", vec!["Bad_Name".into()]).unwrap();
        state.refresh();
        assert!(state.preview.stale);
        assert_eq!(state.preview.issues[0].field, "project_name");
        assert_eq!(state.preview.ready.as_ref().unwrap().files.len(), good);
        state.set("project_name", vec!["good-name".into()]).unwrap();
        state.refresh();
        assert!(!state.preview.stale);
        assert!(state.preview.issues.is_empty());
    }

    #[test]
    fn compose_without_docker_shows_the_issue() {
        let mut state = State::new(&RawConfig::default());
        state.set("delivery", vec!["compose".into()]).unwrap();
        state.refresh();
        assert!(state.preview.issues.iter().any(|i| i.field == "delivery"));
        state
            .set("delivery", vec!["docker".into(), "compose".into()])
            .unwrap();
        state.refresh();
        assert!(state.preview.issues.is_empty());
    }

    #[test]
    fn the_preview_files_equal_what_create_writes() {
        let state = State::new(&raw(
            "project_name: demo\nauth: jwt\nstack:\n  language: go\ndelivery: [docker]",
        ));
        let ready = state.preview.ready.as_ref().unwrap();
        let config = sany_core::resolve(state.raw()).unwrap();
        let files =
            sany_write::with_manifest(&config, sany_core::generate(&config).unwrap()).unwrap();
        assert_eq!(ready.files, files);
        assert!(ready.command.starts_with("sany create demo "));
    }

    #[test]
    fn an_empty_value_unsets_a_field() {
        let mut state = State::new(&raw("stack:\n  language: go"));
        state.set("stack.language", vec![]).unwrap();
        state.refresh();
        assert_eq!(state.answer("stack.language"), None);
        assert_eq!(
            state.preview.ready.as_ref().unwrap().config.stack.language,
            "rust"
        );
    }
}
