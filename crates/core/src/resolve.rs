use std::collections::BTreeSet;

use crate::TEMPLATES;
use crate::config::{
    Code, Config, DEFAULT_GROUP_ID, Issue, LIST_DIMENSIONS, RawConfig, SCALAR_DIMENSIONS, Stack,
};
use crate::options::options;
use crate::registry::{Registry, Status, registry};
use crate::render::manifest;

const RESERVED_NAMES: [&str; 5] = ["core", "std", "alloc", "test", "proc_macro"];
const RUST_KEYWORDS: [&str; 51] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "abstract", "become", "box", "do", "final", "gen", "macro", "override",
    "priv", "try", "typeof", "unsized", "virtual", "yield",
];

const JAVA_KEYWORDS: [&str; 53] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
    "true",
    "false",
    "null",
];

pub fn parse(text: &str) -> Result<RawConfig, Vec<Issue>> {
    if text.trim().is_empty() {
        return Ok(RawConfig::default());
    }
    let de = serde_norway::Deserializer::from_str(text);
    serde_path_to_error::deserialize(de).map_err(|e| {
        let parent = e.path().to_string();
        let parent = if parent == "." { String::new() } else { parent };
        let message = e.inner().to_string();
        let message = match message.split_once(": ") {
            Some((prefix, rest)) if !prefix.contains(' ') && parent.starts_with(prefix) => {
                rest.to_string()
            }
            _ => message,
        };
        if message.starts_with("unknown field `") {
            let allowed: Vec<String> = message
                .split_once("expected one of ")
                .map(|(_, list)| {
                    list.split('`')
                        .skip(1)
                        .step_by(2)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            return vec![Issue::new(&parent, Code::UnknownField, message).allowed(allowed)];
        }
        vec![Issue::new(&parent, Code::InvalidFormat, message)]
    })
}

pub fn resolve(raw: RawConfig) -> Result<Config, Vec<Issue>> {
    let reg = registry();
    let mut issues = Vec::new();

    let schema_version = match raw.schema_version.as_deref() {
        None | Some("1") => "1".to_string(),
        Some(other) => {
            issues.push(
                Issue::new(
                    "schema_version",
                    Code::UnknownValue,
                    format!("unsupported schema_version \"{other}\""),
                )
                .allowed(["1"]),
            );
            "1".to_string()
        }
    };

    let project_name = match raw.project_name.as_deref() {
        None => {
            issues.push(Issue::new(
                "project_name",
                Code::Required,
                "a project name is required",
            ));
            String::new()
        }
        Some(name) => {
            if let Some(problem) = project_name_problem(name) {
                issues.push(Issue::new("project_name", Code::InvalidFormat, problem));
            }
            name.to_string()
        }
    };

    let mut partial = raw.clone();
    let mut scalar = |field: &str, issues: &mut Vec<Issue>| -> String {
        match raw.get(field) {
            Some(values) => {
                let value = values.into_iter().next().unwrap_or_default();
                issues.extend(check_value(reg, field, &value));
                value
            }
            None => match default_for(reg, &partial, field) {
                Some(default) => {
                    let _ = partial.set(field, vec![default.clone()]);
                    default
                }
                None => {
                    issues.push(Issue::new(field, Code::Required, "a value is required"));
                    String::new()
                }
            },
        }
    };
    let project_type = scalar("project_type", &mut issues);
    let architecture = scalar("architecture", &mut issues);
    let system_style = scalar("system_style", &mut issues);
    let language = scalar("stack.language", &mut issues);
    let framework = scalar("stack.framework", &mut issues);
    let database = scalar("stack.database", &mut issues);
    let data_access = scalar("stack.data_access", &mut issues);
    let build_tool = scalar("stack.build_tool", &mut issues);
    let example = scalar("example", &mut issues);
    let auth = scalar("auth", &mut issues);

    let list = |field: &str, issues: &mut Vec<Issue>| -> Vec<String> {
        let mut values = raw.get(field).unwrap_or_else(|| reg.defaults(field));
        for value in &values {
            issues.extend(check_value(reg, field, value));
        }
        values.sort();
        values.dedup();
        issues.extend(missing_requirements(reg, field, &values));
        values
    };
    let communication = list("communication", &mut issues);
    let delivery = list("delivery", &mut issues);

    let language_version = raw
        .get("stack.language_version")
        .and_then(|v| v.into_iter().next())
        .unwrap_or_else(|| "latest".into());
    let version_ok = language_version == "latest" || parse_version(&language_version).is_some();
    if !version_ok {
        issues.push(Issue::new(
            "stack.language_version",
            Code::InvalidFormat,
            format!("\"{language_version}\" is not `latest` or a MAJOR or MAJOR.MINOR version such as 1.94"),
        ));
    }

    if language == "rust"
        && project_name_problem(&project_name).is_none()
        && let Some(problem) = rust_name_problem(&project_name)
    {
        issues.push(Issue::new("project_name", Code::InvalidFormat, problem));
    }

    let java = language == "java";
    if java && version_ok && language_version.contains('.') {
        issues.push(Issue::new(
            "stack.language_version",
            Code::InvalidFormat,
            format!("\"{language_version}\" is not a JDK major version such as 21"),
        ));
    }

    let group_id = raw
        .get("stack.group_id")
        .and_then(|v| v.into_iter().next())
        .or_else(|| java.then(|| DEFAULT_GROUP_ID.to_string()));
    if let Some(group) = &group_id
        && !group.split('.').all(is_package_segment)
    {
        issues.push(Issue::new(
            "stack.group_id",
            Code::InvalidFormat,
            "must be dot-separated lowercase Java identifiers such as com.example",
        ));
    }
    let package_segment = project_name.replace('-', "");
    if java && JAVA_KEYWORDS.contains(&package_segment.as_str()) {
        issues.push(Issue::new(
            "project_name",
            Code::InvalidFormat,
            format!(
                "\"{project_name}\" gives the Java keyword \"{package_segment}\" as a package name"
            ),
        ));
    }

    let database_name = match raw
        .get("stack.database_name")
        .and_then(|v| v.into_iter().next())
    {
        Some(name) => name,
        None => project_name.replace('-', "_"),
    };
    if let Some(problem) = database_name_problem(&database_name)
        && !(raw.get("stack.database_name").is_none()
            && project_name_problem(&project_name).is_some())
    {
        issues.push(Issue::new(
            "stack.database_name",
            Code::InvalidFormat,
            problem,
        ));
    }

    let mut config = Config {
        schema_version,
        project_name,
        project_type,
        architecture,
        system_style,
        communication,
        example,
        auth,
        stack: Stack {
            language,
            language_version,
            framework,
            database,
            database_name,
            data_access,
            build_tool,
            group_id,
        },
        delivery,
        template: String::new(),
        combination: String::new(),
    };

    if issues.is_empty() {
        match find_combination(reg, &config) {
            Some(combo) => {
                config.template = combo.template.clone();
                config.combination = combo.id.clone();
                if config.stack.language_version != "latest"
                    && let Ok(manifest) = manifest(&TEMPLATES, &config.template)
                {
                    let min = parse_version(&manifest.language_min_version);
                    if parse_version(&config.stack.language_version) < min {
                        issues.push(
                            Issue::new(
                                "stack.language_version",
                                Code::BelowMinimum,
                                format!(
                                    "{} is below the minimum {} for template {}",
                                    config.stack.language_version,
                                    manifest.language_min_version,
                                    config.template
                                ),
                            )
                            .allowed([manifest.language_min_version.clone()]),
                        );
                    }
                }
            }
            None => issues.push(
                Issue::new(
                    "",
                    Code::UnsupportedCombination,
                    "these choices do not form a supported combination",
                )
                .allowed(reg.combinations.iter().map(|c| c.id.clone())),
            ),
        }
    }

    if issues.is_empty() {
        Ok(config)
    } else {
        Err(issues)
    }
}

fn default_for(reg: &Registry, partial: &RawConfig, field: &str) -> Option<String> {
    options(partial, field)
        .ok()
        .and_then(|o| {
            o.choices
                .into_iter()
                .find(|c| c.status == Status::Supported && c.default)
        })
        .map(|c| c.value)
        .or_else(|| reg.defaults(field).into_iter().next())
}

fn missing_requirements(reg: &Registry, field: &str, chosen: &[String]) -> Vec<Issue> {
    let Some(known) = reg.dimensions.get(field) else {
        return Vec::new();
    };
    chosen
        .iter()
        .filter_map(|value| known.get(value).map(|info| (value, info)))
        .flat_map(|(value, info)| {
            info.requires
                .iter()
                .filter(|needed| !chosen.contains(needed))
                .map(move |needed| {
                    Issue::new(
                        field,
                        Code::UnsupportedCombination,
                        format!("\"{value}\" needs \"{needed}\" as well"),
                    )
                })
        })
        .collect()
}

fn check_value(reg: &Registry, field: &str, value: &str) -> Option<Issue> {
    let known = reg.dimensions.get(field)?;
    let supported = reg.values_with(field, Status::Supported);
    match known.get(value).map(|v| v.status) {
        Some(Status::Supported) => None,
        Some(Status::Planned) => Some(
            Issue::new(
                field,
                Code::NotSupportedYet,
                format!("\"{value}\" is planned but not supported yet"),
            )
            .allowed(supported),
        ),
        None => Some(
            Issue::new(
                field,
                Code::UnknownValue,
                format!("unknown value \"{value}\""),
            )
            .allowed(supported),
        ),
    }
}

fn find_combination<'a>(
    reg: &'a Registry,
    config: &Config,
) -> Option<&'a crate::registry::Combination> {
    let wanted = |field: &str| -> BTreeSet<&str> {
        match field {
            "project_type" => BTreeSet::from([config.project_type.as_str()]),
            "architecture" => BTreeSet::from([config.architecture.as_str()]),
            "system_style" => BTreeSet::from([config.system_style.as_str()]),
            "stack.language" => BTreeSet::from([config.stack.language.as_str()]),
            "stack.framework" => BTreeSet::from([config.stack.framework.as_str()]),
            "stack.database" => BTreeSet::from([config.stack.database.as_str()]),
            "stack.data_access" => BTreeSet::from([config.stack.data_access.as_str()]),
            "stack.build_tool" => BTreeSet::from([config.stack.build_tool.as_str()]),
            "example" => BTreeSet::from([config.example.as_str()]),
            "auth" => BTreeSet::from([config.auth.as_str()]),
            "communication" => config.communication.iter().map(String::as_str).collect(),
            "delivery" => config.delivery.iter().map(String::as_str).collect(),
            _ => BTreeSet::new(),
        }
    };
    reg.combinations.iter().find(|combo| {
        SCALAR_DIMENSIONS
            .iter()
            .chain(LIST_DIMENSIONS.iter())
            .all(|field| combo.allows(field, &wanted(field)))
    })
}

fn project_name_problem(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let shape_ok = name.len() <= 63
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !shape_ok {
        return Some(
            "must start with a lowercase letter and contain only lowercase letters, digits and \"-\" (at most 63 characters)"
                .into(),
        );
    }
    None
}

fn rust_name_problem(name: &str) -> Option<String> {
    let crate_name = name.replace('-', "_");
    (RESERVED_NAMES.contains(&name) || RUST_KEYWORDS.contains(&crate_name.as_str()))
        .then(|| format!("\"{name}\" is reserved by Rust or Cargo"))
}

fn is_package_segment(segment: &str) -> bool {
    let mut chars = segment.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && segment != "_"
        && !JAVA_KEYWORDS.contains(&segment)
}

fn database_name_problem(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let ok = name.len() <= 63
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    (!ok).then(|| {
        "must start with a lowercase letter and contain only lowercase letters, digits and \"_\" (at most 63 characters)"
            .into()
    })
}

pub(crate) fn parse_version(v: &str) -> Option<(u32, u32)> {
    let (major, minor) = v.split_once('.').unwrap_or((v, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(major) && digits(minor)).then_some(())?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(text: &str) -> RawConfig {
        parse(text).unwrap()
    }

    fn codes(result: Result<Config, Vec<Issue>>) -> Vec<(String, Code)> {
        result
            .unwrap_err()
            .into_iter()
            .map(|i| (i.field, i.code))
            .collect()
    }

    #[test]
    fn yaml_and_json_parse_the_same() {
        let yaml = raw("project_name: my-api\nstack:\n  language: rust\n");
        let json = raw(r#"{"project_name": "my-api", "stack": {"language": "rust"}}"#);
        assert_eq!(yaml, json);
    }

    #[test]
    fn schema_version_may_be_a_number() {
        assert_eq!(
            raw("schema_version: 1").schema_version.as_deref(),
            Some("1")
        );
    }

    #[test]
    fn parse_reports_unknown_fields_with_their_path() {
        let top = parse("project_nam: x").unwrap_err();
        assert_eq!(
            (top[0].field.as_str(), top[0].code),
            ("project_nam", Code::UnknownField)
        );
        let nested = parse("stack:\n  langauge: rust").unwrap_err();
        assert_eq!(
            (nested[0].field.as_str(), nested[0].code),
            ("stack.langauge", Code::UnknownField)
        );
        assert!(nested[0].allowed.contains(&"language".to_string()));
        assert!(!nested[0].message.starts_with("stack:"));
    }

    #[test]
    fn parse_reports_wrong_types() {
        let wrong = parse("communication: rest").unwrap_err();
        assert_eq!(
            (wrong[0].field.as_str(), wrong[0].code),
            ("communication", Code::InvalidFormat)
        );
    }

    #[test]
    fn unquoted_versions_keep_their_text() {
        for v in ["1.94", "1.100", "1.10"] {
            let c = raw(&format!("stack:\n  language_version: {v}"));
            assert_eq!(c.stack.unwrap().language_version.as_deref(), Some(v));
        }
    }

    #[test]
    fn empty_text_is_an_empty_config() {
        assert_eq!(parse("  \n").unwrap(), RawConfig::default());
    }

    #[test]
    fn only_a_name_resolves_to_the_full_combination() {
        let c = resolve(raw("project_name: payment-service")).unwrap();
        assert_eq!(c.combination, "rust-axum-postgres-sqlx-clean-minimal");
        assert_eq!(c.template, "rust/axum");
        assert_eq!(c.crate_name(), "payment_service");
        assert_eq!(c.stack.database_name, "payment_service");
        assert_eq!(c.stack.language_version, "latest");
        assert_eq!(c.communication, ["rest"]);
        assert!(c.delivery.is_empty());
    }

    #[test]
    fn choosing_go_fills_in_the_go_defaults() {
        let c = resolve(raw("project_name: a\nstack:\n  language: go")).unwrap();
        assert_eq!(c.combination, "go-gin-postgres-pgx-clean-minimal");
        assert_eq!(c.template, "go/gin");
        assert_eq!(c.stack.framework, "gin");
        assert_eq!(c.stack.data_access, "pgx");
    }

    #[test]
    fn choosing_gin_alone_selects_go() {
        let c = resolve(raw("project_name: a\nstack:\n  framework: gin")).unwrap();
        assert_eq!(c.stack.language, "go");
        assert_eq!(c.stack.data_access, "pgx");
    }

    #[test]
    fn mixed_languages_are_not_a_supported_combination() {
        let found = codes(resolve(raw(
            "project_name: a\nstack:\n  language: go\n  framework: axum",
        )));
        assert_eq!(found, [(String::new(), Code::UnsupportedCombination)]);
    }

    #[test]
    fn rust_reserved_names_apply_to_rust_only() {
        for name in ["fn", "test", "core"] {
            let rust = resolve(raw(&format!("project_name: {name}"))).unwrap_err();
            assert_eq!(rust[0].field, "project_name");
            assert_eq!(rust[0].code, Code::InvalidFormat);
            assert!(rust[0].message.contains("reserved by Rust or Cargo"));
            for language in ["go", "java"] {
                let text = format!("project_name: {name}\nstack:\n  language: {language}");
                assert!(resolve(raw(&text)).is_ok(), "{language} {name}");
            }
            let inferred = format!("project_name: {name}\nstack:\n  framework: gin");
            assert!(resolve(raw(&inferred)).is_ok(), "gin {name}");
        }
    }

    #[test]
    fn missing_name_and_unknown_schema_version_are_reported_together() {
        let found = codes(resolve(raw("schema_version: 2")));
        assert!(found.contains(&("schema_version".into(), Code::UnknownValue)));
        assert!(found.contains(&("project_name".into(), Code::Required)));
    }

    #[test]
    fn planned_and_unknown_values_are_told_apart() {
        let planned = resolve(raw("project_name: a\nstack:\n  language: typescript")).unwrap_err();
        assert_eq!(planned[0].code, Code::NotSupportedYet);
        assert_eq!(planned[0].allowed, ["go", "java", "rust"]);
        let unknown = resolve(raw("project_name: a\nstack:\n  language: rus")).unwrap_err();
        assert_eq!(unknown[0].code, Code::UnknownValue);
        assert_eq!(unknown[0].allowed, ["go", "java", "rust"]);
    }

    #[test]
    fn example_defaults_to_minimal_and_accepts_crud() {
        let default = resolve(raw("project_name: a")).unwrap();
        assert_eq!(default.example, "minimal");
        assert_eq!(default.combination, "rust-axum-postgres-sqlx-clean-minimal");
        for (language, id) in [
            ("rust", "rust-axum-postgres-sqlx-clean-crud"),
            ("go", "go-gin-postgres-pgx-clean-crud"),
        ] {
            let c = resolve(raw(&format!(
                "project_name: a\nexample: crud\nstack:\n  language: {language}"
            )))
            .unwrap();
            assert_eq!((c.example.as_str(), c.combination.as_str()), ("crud", id));
        }
    }

    #[test]
    fn unknown_example_lists_the_allowed_values() {
        let found = resolve(raw("project_name: a\nexample: nope")).unwrap_err();
        assert_eq!(found[0].field, "example");
        assert_eq!(found[0].code, Code::UnknownValue);
        assert_eq!(found[0].allowed, ["catalog", "crud", "minimal"]);
    }

    #[test]
    fn auth_defaults_to_none() {
        let c = resolve(raw("project_name: a")).unwrap();
        assert_eq!(c.auth, "none");
    }

    #[test]
    fn auth_jwt_alone_keeps_the_default_language_and_follows_the_example() {
        let minimal = resolve(raw("project_name: a\nauth: jwt")).unwrap();
        assert_eq!(minimal.stack.language, "rust");
        assert_eq!(
            minimal.combination,
            "rust-axum-postgres-sqlx-clean-minimal-jwt"
        );
        let crud = resolve(raw("project_name: a\nauth: jwt\nexample: crud")).unwrap();
        assert_eq!(crud.combination, "rust-axum-postgres-sqlx-clean-crud-jwt");
        assert_eq!(crud.template, "rust/axum");
    }

    #[test]
    fn auth_jwt_with_go_selects_the_go_combinations() {
        let go = "project_name: a\nauth: jwt\nstack:\n  language: go";
        let minimal = resolve(raw(go)).unwrap();
        assert_eq!(minimal.combination, "go-gin-postgres-pgx-clean-minimal-jwt");
        let crud = resolve(raw(&format!("{go}\nexample: crud"))).unwrap();
        assert_eq!(crud.combination, "go-gin-postgres-pgx-clean-crud-jwt");
        assert_eq!(crud.template, "go/gin");
    }

    #[test]
    fn unknown_auth_lists_the_allowed_values() {
        let found = resolve(raw("project_name: a\nauth: nope")).unwrap_err();
        assert_eq!(found[0].field, "auth");
        assert_eq!(found[0].code, Code::UnknownValue);
        assert_eq!(found[0].allowed, ["jwt", "none"]);
    }

    #[test]
    fn delivery_does_not_change_the_combination() {
        for delivery in ["[]", "[docker]", "[docker, compose]"] {
            let c = resolve(raw(&format!(
                "project_name: a\nexample: crud\ndelivery: {delivery}"
            )))
            .unwrap();
            assert_eq!(c.combination, "rust-axum-postgres-sqlx-clean-crud");
        }
    }

    #[test]
    fn compose_needs_docker() {
        let found = codes(resolve(raw("project_name: a\ndelivery: [compose]")));
        assert_eq!(
            found,
            [("delivery".to_string(), Code::UnsupportedCombination)]
        );
        let ok = resolve(raw("project_name: a\ndelivery: [compose, docker]")).unwrap();
        assert_eq!(ok.delivery, ["compose", "docker"]);
    }

    #[test]
    fn empty_communication_is_not_a_supported_combination() {
        let found = codes(resolve(raw("project_name: a\ncommunication: []")));
        assert_eq!(found, [(String::new(), Code::UnsupportedCombination)]);
    }

    #[test]
    fn lists_compare_as_sets() {
        let c = resolve(raw("project_name: a\ncommunication: [rest, rest]")).unwrap();
        assert_eq!(c.communication, ["rest"]);
    }

    #[test]
    fn project_names_are_checked() {
        for bad in [
            "",
            "Api",
            "1api",
            "my_api",
            "a b",
            "core",
            "fn",
            "self",
            &"a".repeat(64),
        ] {
            let found = resolve(RawConfig {
                project_name: Some(bad.into()),
                ..Default::default()
            });
            assert!(
                found
                    .unwrap_err()
                    .iter()
                    .any(|i| i.field == "project_name" && i.code == Code::InvalidFormat),
                "{bad:?} should be rejected"
            );
        }
        for good in ["a", "my-api", "api2", &"a".repeat(63)] {
            assert!(
                resolve(RawConfig {
                    project_name: Some(good.into()),
                    ..Default::default()
                })
                .is_ok(),
                "{good:?}"
            );
        }
    }

    #[test]
    fn database_name_is_checked() {
        let found = codes(resolve(raw(
            "project_name: a\nstack:\n  database_name: My-DB",
        )));
        assert_eq!(
            found,
            [("stack.database_name".to_string(), Code::InvalidFormat)]
        );
        assert!(resolve(raw("project_name: a\nstack:\n  database_name: payments")).is_ok());
    }

    #[test]
    fn language_version_rules() {
        let with = |v: &str| {
            resolve(raw(&format!(
                "project_name: a\nstack:\n  language_version: \"{v}\""
            )))
        };
        assert_eq!(with("latest").unwrap().stack.language_version, "latest");
        assert!(with("1.94").is_ok());
        assert!(
            with("1.100").is_ok(),
            "numbers compare as numbers, not text"
        );
        assert!(with("2.0").is_ok());
        let go = |v: &str| {
            resolve(raw(&format!(
                "project_name: a\nstack:\n  language: go\n  language_version: \"{v}\""
            )))
        };
        assert!(go("1.25").is_ok());
        assert!(go("1.100").is_ok());
        let low = go("1.24").unwrap_err();
        assert_eq!(
            (low[0].code, low[0].allowed.clone()),
            (Code::BelowMinimum, vec!["1.25".to_string()])
        );
        let low = with("1.93").unwrap_err();
        assert_eq!(low[0].code, Code::BelowMinimum);
        assert_eq!(low[0].allowed, ["1.94"]);
        assert_eq!(with("1.9").unwrap_err()[0].code, Code::BelowMinimum);
        assert_eq!(with("1").unwrap_err()[0].code, Code::BelowMinimum);
        assert_eq!(go("1").unwrap_err()[0].code, Code::BelowMinimum);
        assert!(with("2").is_ok());
        for bad in ["stable", "1.94.1", "v1.94", "1.x", "1.", ""] {
            assert_eq!(
                with(bad).unwrap_err()[0].code,
                Code::InvalidFormat,
                "{bad:?}"
            );
        }
    }

    #[test]
    fn java_defaults_and_build_tool_alone_select_java() {
        let java = resolve(raw("project_name: my-api\nstack:\n  language: java")).unwrap();
        assert_eq!(
            java.combination,
            "java-spring-boot-postgres-jdbc-maven-clean-minimal"
        );
        assert_eq!(java.package_name(), "com.example.myapi");
        let gradle = resolve(raw("project_name: a\nstack:\n  build_tool: gradle")).unwrap();
        assert_eq!(gradle.stack.language, "java");
        assert_eq!(gradle.stack.data_access, "jdbc");
        let jpa = resolve(raw(
            "project_name: a\nexample: crud\nstack:\n  data_access: jpa\n  build_tool: maven",
        ))
        .unwrap();
        assert_eq!(
            jpa.combination,
            "java-spring-boot-postgres-jpa-maven-clean-crud"
        );
    }

    #[test]
    fn configs_without_build_tool_keep_their_combination() {
        let rust = resolve(raw("schema_version: \"1\"\nproject_name: a")).unwrap();
        assert_eq!(rust.stack.build_tool, "cargo");
        assert_eq!(rust.stack.group_id, None);
        let go = resolve(raw("project_name: a\nstack:\n  language: go")).unwrap();
        assert_eq!(go.stack.build_tool, "go");
    }

    #[test]
    fn auth_jwt_with_java_selects_the_java_combinations() {
        let java = "project_name: a\nauth: jwt\nstack:\n  language: java";
        let minimal = resolve(raw(java)).unwrap();
        assert_eq!(
            minimal.combination,
            "java-spring-boot-postgres-jdbc-maven-clean-minimal-jwt"
        );
        let crud = resolve(raw(&format!(
            "{java}\n  data_access: jpa\n  build_tool: gradle\nexample: crud"
        )))
        .unwrap();
        assert_eq!(
            crud.combination,
            "java-spring-boot-postgres-jpa-gradle-clean-crud-jwt"
        );
    }

    #[test]
    fn java_names_and_versions_are_checked() {
        let with = |extra: &str| {
            resolve(raw(&format!(
                "project_name: a\nstack:\n  language: java\n  {extra}"
            )))
        };
        for bad in ["1abc", "com.Example", "com.int", "com..x", ""] {
            let found = codes(with(&format!("group_id: \"{bad}\"")));
            assert_eq!(
                found,
                [("stack.group_id".to_string(), Code::InvalidFormat)],
                "{bad:?}"
            );
        }
        assert!(with("language_version: 21").is_ok());
        assert!(with("language_version: 25").is_ok());
        let low = with("language_version: 17").unwrap_err();
        assert_eq!(low[0].code, Code::BelowMinimum);
        let minor = with("language_version: \"21.0\"").unwrap_err();
        assert_eq!(minor[0].code, Code::InvalidFormat);
        let keyword = codes(resolve(raw("project_name: n-ew\nstack:\n  language: java")));
        assert_eq!(keyword, [("project_name".to_string(), Code::InvalidFormat)]);
    }

    #[test]
    fn parse_version_compares_numerically() {
        assert!(parse_version("1.100") > parse_version("1.94"));
        assert!(parse_version("1.9") < parse_version("1.94"));
        assert_eq!(parse_version("1.94.1"), None);
    }

    #[test]
    fn parse_version_reads_a_bare_major_as_major_dot_zero() {
        assert_eq!(parse_version("21"), Some((21, 0)));
        assert_eq!(parse_version("1"), Some((1, 0)));
        assert!(parse_version("1") < parse_version("1.94"));
        assert_eq!(parse_version("1."), None);
        assert_eq!(parse_version(".5"), None);
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("banana"), None);
    }
}
