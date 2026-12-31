use std::io::{IsTerminal, stdin, stdout};

use inquire::{Confirm, MultiSelect, Select, Text, list_option::ListOption, validator::Validation};
use sany_core::{Config, RawConfig, Status};

use crate::failure::Failure;

const STEPS: [&str; 13] = [
    "stack.language",
    "stack.language_version",
    "project_type",
    "stack.framework",
    "stack.build_tool",
    "stack.database",
    "stack.data_access",
    "architecture",
    "system_style",
    "communication",
    "delivery",
    "auth",
    "example",
];

pub fn available() -> bool {
    stdin().is_terminal() && stdout().is_terminal()
}

pub fn run(mut raw: RawConfig) -> Result<Option<RawConfig>, Failure> {
    for field in STEPS {
        if raw.get(field).is_none() && !(field == "stack.build_tool" && only_one(&raw, field)) {
            let answer = choose(&raw, field)?;
            set(&mut raw, field, answer)?;
        }
    }
    if raw.get("project_name").is_none() {
        let name = text(&raw, "project_name", "my-api")?;
        set(&mut raw, "project_name", vec![name])?;
    }
    if raw.get("stack.database_name").is_none() {
        let derived = raw
            .get("project_name")
            .unwrap_or_default()
            .concat()
            .replace('-', "_");
        let name = text(&raw, "stack.database_name", &derived)?;
        set(&mut raw, "stack.database_name", vec![name])?;
    }
    let java = sany_core::resolve(raw.clone()).is_ok_and(|c| c.stack.language == "java");
    if java && raw.get("stack.group_id").is_none() {
        let group_id = text(&raw, "stack.group_id", "com.example")?;
        set(&mut raw, "stack.group_id", vec![group_id])?;
    }
    let config = sany_core::resolve(raw.clone()).map_err(Failure::Invalid)?;
    println!(
        "\n{}",
        serde_norway::to_string(&config).map_err(|e| Failure::Io(e.to_string()))?
    );
    println!("Same run without prompts:\n  {}\n", command(&config));
    let confirmed = Confirm::new("Create the project?")
        .with_default(true)
        .prompt()
        .map_err(cancelled)?;
    Ok(confirmed.then_some(raw))
}

fn set(raw: &mut RawConfig, field: &str, values: Vec<String>) -> Result<(), Failure> {
    raw.set(field, values)
        .map_err(|e| Failure::Io(e.to_string()))
}

fn cancelled(error: inquire::InquireError) -> Failure {
    Failure::Io(format!("cancelled: {error}"))
}

fn only_one(raw: &RawConfig, field: &str) -> bool {
    sany_core::options(raw, field).is_ok_and(|o| {
        o.choices
            .iter()
            .filter(|c| c.status == Status::Supported)
            .count()
            == 1
    })
}

fn choose(raw: &RawConfig, field: &str) -> Result<Vec<String>, Failure> {
    let options = sany_core::options(raw, field).map_err(|e| Failure::Io(e.to_string()))?;
    if options.free_input {
        let minimum = options.choices.last().map_or("", |c| c.value.as_str());
        let help = format!("latest, or MAJOR or MAJOR.MINOR from {minimum}");
        return text_with_help(raw, field, "latest", &help).map(|v| vec![v]);
    }
    let selectable: Vec<String> = options
        .choices
        .iter()
        .filter(|c| c.status == Status::Supported)
        .map(|c| c.value.clone())
        .collect();
    let planned: Vec<&str> = options
        .choices
        .iter()
        .filter(|c| c.status == Status::Planned)
        .map(|c| c.value.as_str())
        .collect();
    let help = format!("planned, not selectable yet: {}", planned.join(", "));
    let defaults: Vec<usize> = options
        .choices
        .iter()
        .filter(|c| c.status == Status::Supported)
        .enumerate()
        .filter(|(_, c)| c.default)
        .map(|(i, _)| i)
        .collect();
    if selectable.is_empty() {
        println!("{field}: nothing selectable yet ({})", planned.join(", "));
        return Ok(Vec::new());
    }
    if options.multi {
        let (checked, name) = (raw.clone(), field.to_string());
        let mut prompt = MultiSelect::new(field, selectable)
            .with_default(&defaults)
            .with_validator(move |answer: &[ListOption<&String>]| {
                let values = answer.iter().map(|o| o.value.to_string()).collect();
                Ok(match refusal_of(&checked, &name, values) {
                    Some(message) => Validation::Invalid(message.into()),
                    None => Validation::Valid,
                })
            });
        if !planned.is_empty() {
            prompt = prompt.with_help_message(&help);
        }
        return prompt.prompt().map_err(cancelled);
    }
    let mut prompt =
        Select::new(field, selectable).with_starting_cursor(defaults.first().copied().unwrap_or(0));
    if !planned.is_empty() {
        prompt = prompt.with_help_message(&help);
    }
    prompt.prompt().map(|v| vec![v]).map_err(cancelled)
}

fn text(raw: &RawConfig, field: &str, default: &str) -> Result<String, Failure> {
    text_with_help(raw, field, default, "")
}

fn text_with_help(
    raw: &RawConfig,
    field: &str,
    default: &str,
    help: &str,
) -> Result<String, Failure> {
    let (checked, name) = (raw.clone(), field.to_string());
    let mut prompt = Text::new(field)
        .with_default(default)
        .with_validator(move |input: &str| {
            Ok(match refusal(&checked, &name, input) {
                Some(message) => Validation::Invalid(message.into()),
                None => Validation::Valid,
            })
        });
    if !help.is_empty() {
        prompt = prompt.with_help_message(help);
    }
    prompt.prompt().map_err(cancelled)
}

fn refusal(raw: &RawConfig, field: &str, value: &str) -> Option<String> {
    refusal_of(raw, field, vec![value.to_string()])
}

fn refusal_of(raw: &RawConfig, field: &str, values: Vec<String>) -> Option<String> {
    let mut probe = raw.clone();
    if probe.get("project_name").is_none() {
        probe.set("project_name", vec!["probe".into()]).ok()?;
    }
    probe.set(field, values).ok()?;
    sany_core::resolve(probe)
        .err()?
        .into_iter()
        .find(|issue| issue.field == field)
        .map(|issue| issue.message)
}

pub(crate) fn command(config: &Config) -> String {
    let group_id = config
        .stack
        .group_id
        .as_ref()
        .map_or_else(String::new, |g| format!(" --group-id {g}"));
    format!(
        "sany create {} --project-type {} --architecture {} --system-style {} --communication \"{}\" --language {} --language-version {} --framework {} --database {} --database-name {} --data-access {} --build-tool {}{group_id} --auth {} --example {} --delivery \"{}\" --yes",
        config.project_name,
        config.project_type,
        config.architecture,
        config.system_style,
        config.communication.join(","),
        config.stack.language,
        config.stack.language_version,
        config.stack.framework,
        config.stack.database,
        config.stack.database_name,
        config.stack.data_access,
        config.stack.build_tool,
        config.auth,
        config.example,
        config.delivery.join(","),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(name: &str) -> RawConfig {
        sany_core::parse(&format!("project_name: {name}")).unwrap()
    }

    #[test]
    fn refusal_names_the_minimum_for_a_low_version() {
        let message = refusal(&raw("my-api"), "stack.language_version", "1.93").unwrap();
        assert!(message.contains("1.94"), "{message}");
        assert!(refusal(&raw("my-api"), "stack.language_version", "1.100").is_none());
    }

    #[test]
    fn refusal_rejects_a_bad_name_before_a_name_exists() {
        assert!(refusal(&RawConfig::default(), "project_name", "Bad_Name").is_some());
        assert!(refusal(&RawConfig::default(), "project_name", "my-api").is_none());
    }

    #[test]
    fn refusal_says_compose_needs_docker() {
        let raw = raw("my-api");
        let message = refusal_of(&raw, "delivery", vec!["compose".into()]).unwrap();
        assert!(message.contains("docker"), "{message}");
        assert!(refusal_of(&raw, "delivery", vec!["compose".into(), "docker".into()]).is_none());
        assert!(refusal_of(&raw, "delivery", Vec::new()).is_none());
    }

    #[test]
    fn printed_command_carries_every_field() {
        let config = sany_core::resolve(raw("my-api")).unwrap();
        let line = command(&config);
        assert!(line.starts_with("sany create my-api --project-type api"));
        assert!(line.contains("--auth none --example minimal --delivery \"\" --yes"));
    }
}
