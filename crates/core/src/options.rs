use std::collections::BTreeSet;

use serde::Serialize;

use crate::TEMPLATES;
use crate::config::{LIST_DIMENSIONS, RawConfig, SCALAR_DIMENSIONS};
use crate::error::Error;
use crate::registry::{Status, registry};
use crate::render::manifest;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    pub value: String,
    pub status: Status,
    pub default: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Options {
    pub field: String,
    pub choices: Vec<Choice>,
    pub multi: bool,
    pub free_input: bool,
}

pub fn options(partial: &RawConfig, field: &str) -> Result<Options, Error> {
    let reg = registry();
    let multi = LIST_DIMENSIONS.contains(&field);
    let is_version = field == "stack.language_version";
    if !multi && !is_version && !SCALAR_DIMENSIONS.contains(&field) {
        return Err(Error::field(
            field,
            "is not a field with a fixed list of choices",
        ));
    }

    let consistent: Vec<_> = reg
        .combinations
        .iter()
        .filter(|combo| {
            SCALAR_DIMENSIONS
                .iter()
                .chain(LIST_DIMENSIONS.iter())
                .filter(|f| **f != field)
                .all(|f| match partial.get(f) {
                    Some(answer) => combo.allows(f, &answer.iter().map(String::as_str).collect()),
                    None => true,
                })
        })
        .collect();

    if is_version {
        let mut mins = BTreeSet::new();
        for combo in &consistent {
            if let Ok(m) = manifest(&TEMPLATES, &combo.template) {
                mins.insert(m.language_min_version);
            }
        }
        let mut choices = vec![Choice {
            value: "latest".into(),
            status: Status::Supported,
            default: true,
        }];
        choices.extend(mins.into_iter().map(|v| Choice {
            value: v,
            status: Status::Supported,
            default: false,
        }));
        return Ok(Options {
            field: field.into(),
            choices,
            multi: false,
            free_input: true,
        });
    }

    let selectable: BTreeSet<&str> = consistent
        .iter()
        .filter_map(|c| c.values.get(field))
        .flat_map(|v| v.as_set())
        .collect();
    let mut choices: Vec<Choice> = Vec::new();
    if let Some(known) = reg.dimensions.get(field) {
        for (value, info) in known {
            match info.status {
                Status::Supported if selectable.contains(value.as_str()) => choices.push(Choice {
                    value: value.clone(),
                    status: Status::Supported,
                    default: info.default,
                }),
                Status::Planned => choices.push(Choice {
                    value: value.clone(),
                    status: Status::Planned,
                    default: false,
                }),
                Status::Supported => {}
            }
        }
    }
    if !multi
        && !choices.iter().any(|c| c.default)
        && let Some(first) = choices.iter_mut().find(|c| c.status == Status::Supported)
    {
        first.default = true;
    }
    Ok(Options {
        field: field.into(),
        choices,
        multi,
        free_input: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(o: &Options) -> Vec<(&str, Status, bool)> {
        o.choices
            .iter()
            .map(|c| (c.value.as_str(), c.status, c.default))
            .collect()
    }

    #[test]
    fn language_step() {
        let o = options(&RawConfig::default(), "stack.language").unwrap();
        assert_eq!(
            values(&o),
            [
                ("go", Status::Supported, false),
                ("java", Status::Supported, false),
                ("rust", Status::Supported, true),
                ("typescript", Status::Planned, false)
            ]
        );
        assert!(!o.multi && !o.free_input);
    }

    #[test]
    fn every_scalar_step_offers_its_supported_default() {
        for field in SCALAR_DIMENSIONS {
            let o = options(&RawConfig::default(), field).unwrap();
            assert!(
                o.choices
                    .iter()
                    .any(|c| c.status == Status::Supported && c.default),
                "{field}"
            );
        }
    }

    #[test]
    fn language_version_step_offers_latest_and_the_minimum() {
        let o = options(&RawConfig::default(), "stack.language_version").unwrap();
        assert_eq!(
            values(&o),
            [
                ("latest", Status::Supported, true),
                ("1.25", Status::Supported, false),
                ("1.94", Status::Supported, false),
                ("21", Status::Supported, false)
            ]
        );
        assert!(o.free_input);

        let mut go = RawConfig::default();
        go.set("stack.language", vec!["go".into()]).unwrap();
        let o = options(&go, "stack.language_version").unwrap();
        assert_eq!(
            values(&o),
            [
                ("latest", Status::Supported, true),
                ("1.25", Status::Supported, false)
            ]
        );
    }

    #[test]
    fn list_steps_are_multi_select() {
        let comm = options(&RawConfig::default(), "communication").unwrap();
        assert!(comm.multi);
        assert_eq!(values(&comm), [("rest", Status::Supported, true)]);
        let delivery = options(&RawConfig::default(), "delivery").unwrap();
        assert_eq!(
            values(&delivery),
            [
                ("compose", Status::Supported, false),
                ("docker", Status::Supported, false)
            ]
        );
    }

    #[test]
    fn a_delivery_answer_keeps_the_later_steps_open() {
        let mut partial = RawConfig::default();
        partial
            .set("delivery", vec!["docker".into(), "compose".into()])
            .unwrap();
        let auth = options(&partial, "auth").unwrap();
        assert_eq!(
            values(&auth),
            [
                ("jwt", Status::Supported, false),
                ("none", Status::Supported, true)
            ]
        );
    }

    #[test]
    fn earlier_answers_filter_later_choices() {
        let mut partial = RawConfig::default();
        partial.set("stack.language", vec!["rust".into()]).unwrap();
        let o = options(&partial, "stack.framework").unwrap();
        assert!(
            o.choices
                .iter()
                .any(|c| c.value == "axum" && c.status == Status::Supported)
        );

        partial.set("stack.language", vec!["go".into()]).unwrap();
        let o = options(&partial, "stack.framework").unwrap();
        assert_eq!(
            values(&o),
            [
                ("echo", Status::Supported, false),
                ("gin", Status::Supported, true)
            ]
        );
        let o = options(&partial, "stack.data_access").unwrap();
        assert_eq!(values(&o), [("pgx", Status::Supported, true)]);
    }

    #[test]
    fn free_text_fields_have_no_choices() {
        assert!(options(&RawConfig::default(), "project_name").is_err());
        assert!(options(&RawConfig::default(), "nope").is_err());
    }
}
