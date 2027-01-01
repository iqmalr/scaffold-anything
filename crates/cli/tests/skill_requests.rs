use serde_json::Value;

const REQUESTS: &str = include_str!("../../../integrations/claude-code/requests.json");

#[test]
fn every_written_request_maps_to_its_expected_combination_or_refusal() {
    let requests: Vec<Value> = serde_json::from_str(REQUESTS).unwrap();
    assert!(requests.len() >= 10);
    let mut accepted = 0;
    let mut refused = 0;
    let mut untouched = 0;
    let mut asked = 0;
    for case in &requests {
        let request = case["request"].as_str().unwrap();
        if case["expect"]["no_project"].as_bool() == Some(true) {
            assert!(case.get("config").is_none(), "{request}");
            untouched += 1;
            continue;
        }
        if case["expect"]["ask"].as_bool() == Some(true) {
            assert!(case.get("config").is_none(), "{request}");
            asked += 1;
            continue;
        }
        let raw = sany_core::parse(&case["config"].to_string())
            .unwrap_or_else(|issues| panic!("{request}: config does not parse: {issues:?}"));
        let outcome = sany_core::resolve(raw);
        let expect = &case["expect"];
        if let Some(id) = expect["combination"].as_str() {
            let config = outcome.unwrap_or_else(|issues| panic!("{request}: {issues:?}"));
            assert_eq!(config.combination, id, "{request}");
            accepted += 1;
        } else {
            let issues = outcome.expect_err(request);
            let (field, code) = (
                expect["refuse"]["field"].as_str().unwrap(),
                expect["refuse"]["code"].as_str().unwrap(),
            );
            assert!(
                issues
                    .iter()
                    .any(|i| i.field == field && i.code.as_str() == code),
                "{request}: wanted {field} {code}, got {issues:?}"
            );
            refused += 1;
        }
    }
    assert!(accepted >= 5 && refused >= 5 && untouched >= 3 && asked >= 5);
}

fn skill_text() -> String {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../integrations/claude-code/skills/scaffold-anything"
    );
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect()
}

fn listed(values: &sany_core::Values) -> Vec<&str> {
    match values {
        sany_core::Values::One(v) => vec![v.as_str()],
        sany_core::Values::Many(v) => v.iter().map(String::as_str).collect(),
    }
}

fn words(text: &str) -> String {
    text.to_lowercase().replace('-', " ")
}

#[test]
fn the_skill_mentions_every_supported_value() {
    let skill = words(&skill_text());
    let mut missing = Vec::new();
    for combination in sany_core::supported() {
        let java = listed(&combination.values["stack.language"]) == ["java"];
        for field in [
            "architecture",
            "stack.language",
            "stack.framework",
            "example",
            "auth",
            "delivery",
            "stack.build_tool",
            "stack.data_access",
        ] {
            let needs_choice = !field.ends_with("build_tool") && !field.ends_with("data_access");
            if !needs_choice && !java {
                continue;
            }
            for value in listed(&combination.values[field]) {
                if value != "none" && !skill.contains(&words(value)) {
                    missing.push(format!("{field}={value}"));
                }
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "the skill files do not mention: {missing:?}"
    );
}

#[test]
fn the_readme_install_line_fetches_every_skill_file() {
    let readme = include_str!("../../../README.md");
    let install = readme
        .lines()
        .find(|line| line.starts_with("for f in "))
        .expect("README has the install loop");
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../integrations/claude-code/skills/scaffold-anything"
    );
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
        assert!(
            install
                .trim_end_matches("; do")
                .split_whitespace()
                .any(|word| word == stem),
            "README install line misses {stem}"
        );
    }
}
