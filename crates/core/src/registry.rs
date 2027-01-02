use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::TEMPLATES;

pub(crate) const OPTIONAL_DIMENSION: &str = "delivery";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Supported,
    Planned,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ValueInfo {
    pub status: Status,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub requires: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Values {
    One(String),
    Many(Vec<String>),
}

impl Values {
    pub(crate) fn as_set(&self) -> BTreeSet<&str> {
        match self {
            Values::One(v) => BTreeSet::from([v.as_str()]),
            Values::Many(v) => v.iter().map(String::as_str).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Combination {
    pub id: String,
    pub template: String,
    pub values: BTreeMap<String, Values>,
}

impl Combination {
    pub(crate) fn allows(&self, field: &str, answer: &BTreeSet<&str>) -> bool {
        self.values.get(field).is_some_and(|values| {
            let allowed = values.as_set();
            if field == OPTIONAL_DIMENSION {
                answer.is_subset(&allowed)
            } else {
                *answer == allowed
            }
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Registry {
    pub schema_version: String,
    pub dimensions: BTreeMap<String, BTreeMap<String, ValueInfo>>,
    pub combinations: Vec<Combination>,
}

impl Registry {
    pub fn defaults(&self, field: &str) -> Vec<String> {
        self.dimensions
            .get(field)
            .map(|d| {
                d.iter()
                    .filter(|(_, v)| v.default)
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn values_with(&self, field: &str, status: Status) -> Vec<String> {
        self.dimensions
            .get(field)
            .map(|d| {
                d.iter()
                    .filter(|(_, v)| v.status == status)
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

pub(crate) fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let file = TEMPLATES
            .get_file("registry.yaml")
            .expect("registry.yaml is embedded");
        let text = file.contents_utf8().expect("registry.yaml is UTF-8");
        let registry: Registry = serde_norway::from_str(text).expect("registry.yaml is valid");
        assert_eq!(
            registry.schema_version, "1",
            "registry.yaml has an unsupported schema_version"
        );
        registry
    })
}

pub fn supported() -> Vec<Combination> {
    registry().combinations.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_consistent() {
        let reg = registry();
        assert_eq!(reg.schema_version, "1");
        for (field, values) in &reg.dimensions {
            let defaults = values.values().filter(|v| v.default).count();
            if field != "stack.framework" {
                assert!(defaults <= 1, "{field} has more than one default");
            }
        }
        for (field, values) in &reg.dimensions {
            for (value, info) in values {
                for needed in &info.requires {
                    assert!(
                        values.contains_key(needed),
                        "{field}={value} requires unknown value {needed}"
                    );
                }
            }
        }
        for combo in &reg.combinations {
            assert!(
                TEMPLATES
                    .get_file(format!("{}/template.yaml", combo.template))
                    .is_some(),
                "{}: template {} has no manifest",
                combo.id,
                combo.template
            );
            for (field, values) in &combo.values {
                let known = reg
                    .dimensions
                    .get(field)
                    .unwrap_or_else(|| panic!("{}: unknown field {field}", combo.id));
                for v in values.as_set() {
                    let info = known
                        .get(v)
                        .unwrap_or_else(|| panic!("{}: unknown value {field}={v}", combo.id));
                    assert_eq!(
                        info.status,
                        Status::Supported,
                        "{}: {field}={v} is not supported",
                        combo.id
                    );
                }
            }
        }
    }

    #[test]
    fn every_language_has_exactly_one_default_framework() {
        let reg = registry();
        let mut by_language: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for combo in &reg.combinations {
            let one = |field: &str| match combo.values.get(field) {
                Some(Values::One(v)) => v.clone(),
                other => panic!("{}: {field} is {other:?}", combo.id),
            };
            by_language
                .entry(one("stack.language"))
                .or_default()
                .insert(one("stack.framework"));
        }
        for (language, frameworks) in by_language {
            let defaults: Vec<&String> = frameworks
                .iter()
                .filter(|f| reg.dimensions["stack.framework"][f.as_str()].default)
                .collect();
            assert_eq!(
                defaults.len(),
                1,
                "{language}: {defaults:?} of {frameworks:?}"
            );
        }
    }

    #[test]
    fn every_architecture_offers_what_every_other_offers_for_the_same_language() {
        let mut by_language: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
        for combo in &registry().combinations {
            let one = |field: &str| match combo.values.get(field) {
                Some(Values::One(v)) => v.clone(),
                other => panic!("{}: {field} is {other:?}", combo.id),
            };
            let rest: BTreeMap<&String, &Values> = combo
                .values
                .iter()
                .filter(|(field, _)| field.as_str() != "architecture")
                .collect();
            by_language
                .entry(one("stack.language"))
                .or_default()
                .entry(one("architecture"))
                .or_default()
                .insert(format!("{rest:?}"));
        }
        for (language, architectures) in by_language {
            let every: BTreeSet<&String> = architectures.values().flatten().collect();
            for (architecture, offered) in &architectures {
                let missing: Vec<&&String> =
                    every.iter().filter(|v| !offered.contains(**v)).collect();
                assert!(
                    missing.is_empty(),
                    "{language}: {architecture} lacks {missing:?}"
                );
            }
        }
    }
}
