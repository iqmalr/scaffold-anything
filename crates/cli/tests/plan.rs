mod common;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::{sany, sany_in, scratch, tree};

struct Case {
    name: &'static str,
    args: &'static [&'static str],
    files: usize,
    marker: &'static str,
    migration: &'static str,
}

const CASES: [Case; 3] = [
    Case {
        name: "demo-rs",
        args: &[],
        files: 26,
        marker: "Cargo.toml",
        migration: "migrations/0001_create_items.sql",
    },
    Case {
        name: "demo-go",
        args: &["--language", "go"],
        files: 29,
        marker: "go.mod",
        migration: "migrations/0001_create_items.sql",
    },
    Case {
        name: "demo-java",
        args: &["--language", "java"],
        files: 34,
        marker: "pom.xml",
        migration: "src/main/resources/db/migration/V1__create_items.sql",
    },
];

fn create(parent: &Path, name: &str, extra: &[&str]) -> PathBuf {
    let dir = parent.to_str().unwrap();
    let args = [&["create", name, "--yes", "--dir", dir], extra].concat();
    assert_eq!(sany(&args).0, 0, "{args:?}");
    parent.join(name)
}

#[test]
fn top_level_help_and_version() {
    let (code, stdout, _) = sany(&["--help"]);
    assert_eq!(code, 0);
    for command in ["validate", "create", "list", "help"] {
        assert!(stdout.contains(command), "{stdout}");
    }
    let (code, stdout, _) = sany(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, format!("sany {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn list_names_both_templates_with_every_field() {
    let (code, stdout, _) = sany(&["list"]);
    assert_eq!(code, 0);
    let ids: Vec<&str> = stdout
        .lines()
        .map(|l| l.split('\t').next().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "rust-axum-postgres-sqlx-clean-minimal",
            "rust-axum-postgres-sqlx-clean-crud",
            "rust-axum-postgres-sqlx-clean-minimal-jwt",
            "rust-axum-postgres-sqlx-clean-crud-jwt",
            "rust-axum-postgres-sqlx-mvc-minimal",
            "rust-axum-postgres-sqlx-mvc-crud",
            "rust-axum-postgres-sqlx-mvc-minimal-jwt",
            "rust-axum-postgres-sqlx-mvc-crud-jwt",
            "rust-axum-postgres-sqlx-clean-catalog",
            "rust-axum-postgres-sqlx-clean-catalog-jwt",
            "rust-axum-postgres-sqlx-mvc-catalog",
            "rust-axum-postgres-sqlx-mvc-catalog-jwt",
            "go-gin-postgres-pgx-clean-minimal",
            "go-gin-postgres-pgx-clean-crud",
            "go-gin-postgres-pgx-clean-minimal-jwt",
            "go-gin-postgres-pgx-clean-crud-jwt",
            "go-gin-postgres-pgx-mvc-minimal",
            "go-gin-postgres-pgx-mvc-crud",
            "go-gin-postgres-pgx-mvc-minimal-jwt",
            "go-gin-postgres-pgx-mvc-crud-jwt",
            "go-gin-postgres-pgx-clean-catalog",
            "go-gin-postgres-pgx-clean-catalog-jwt",
            "go-echo-postgres-pgx-clean-minimal",
            "go-echo-postgres-pgx-clean-crud",
            "go-echo-postgres-pgx-clean-minimal-jwt",
            "go-echo-postgres-pgx-clean-crud-jwt",
            "go-echo-postgres-pgx-clean-catalog",
            "go-echo-postgres-pgx-clean-catalog-jwt",
            "go-echo-postgres-pgx-mvc-minimal",
            "go-echo-postgres-pgx-mvc-crud",
            "go-echo-postgres-pgx-mvc-minimal-jwt",
            "go-echo-postgres-pgx-mvc-crud-jwt",
            "go-echo-postgres-pgx-mvc-catalog",
            "go-echo-postgres-pgx-mvc-catalog-jwt",
            "go-gin-postgres-pgx-mvc-catalog",
            "go-gin-postgres-pgx-mvc-catalog-jwt",
            "java-spring-boot-postgres-jdbc-maven-clean-minimal",
            "java-spring-boot-postgres-jdbc-maven-clean-crud",
            "java-spring-boot-postgres-jdbc-gradle-clean-minimal",
            "java-spring-boot-postgres-jdbc-gradle-clean-crud",
            "java-spring-boot-postgres-jpa-maven-clean-minimal",
            "java-spring-boot-postgres-jpa-maven-clean-crud",
            "java-spring-boot-postgres-jpa-gradle-clean-minimal",
            "java-spring-boot-postgres-jpa-gradle-clean-crud",
            "java-spring-boot-postgres-jdbc-maven-mvc-minimal",
            "java-spring-boot-postgres-jdbc-maven-mvc-crud",
            "java-spring-boot-postgres-jdbc-gradle-mvc-minimal",
            "java-spring-boot-postgres-jdbc-gradle-mvc-crud",
            "java-spring-boot-postgres-jpa-maven-mvc-minimal",
            "java-spring-boot-postgres-jpa-maven-mvc-crud",
            "java-spring-boot-postgres-jpa-gradle-mvc-minimal",
            "java-spring-boot-postgres-jpa-gradle-mvc-crud",
            "java-spring-boot-postgres-jdbc-maven-mvc-minimal-jwt",
            "java-spring-boot-postgres-jdbc-maven-mvc-crud-jwt",
            "java-spring-boot-postgres-jdbc-gradle-mvc-minimal-jwt",
            "java-spring-boot-postgres-jdbc-gradle-mvc-crud-jwt",
            "java-spring-boot-postgres-jpa-maven-mvc-minimal-jwt",
            "java-spring-boot-postgres-jpa-maven-mvc-crud-jwt",
            "java-spring-boot-postgres-jpa-gradle-mvc-minimal-jwt",
            "java-spring-boot-postgres-jpa-gradle-mvc-crud-jwt",
            "java-spring-boot-postgres-jdbc-maven-clean-minimal-jwt",
            "java-spring-boot-postgres-jdbc-maven-clean-crud-jwt",
            "java-spring-boot-postgres-jdbc-gradle-clean-minimal-jwt",
            "java-spring-boot-postgres-jdbc-gradle-clean-crud-jwt",
            "java-spring-boot-postgres-jpa-maven-clean-minimal-jwt",
            "java-spring-boot-postgres-jpa-maven-clean-crud-jwt",
            "java-spring-boot-postgres-jpa-gradle-clean-minimal-jwt",
            "java-spring-boot-postgres-jpa-gradle-clean-crud-jwt",
            "java-spring-boot-postgres-jdbc-maven-clean-catalog",
            "java-spring-boot-postgres-jdbc-gradle-clean-catalog",
            "java-spring-boot-postgres-jpa-maven-clean-catalog",
            "java-spring-boot-postgres-jpa-gradle-clean-catalog",
            "java-spring-boot-postgres-jdbc-maven-clean-catalog-jwt",
            "java-spring-boot-postgres-jdbc-gradle-clean-catalog-jwt",
            "java-spring-boot-postgres-jpa-maven-clean-catalog-jwt",
            "java-spring-boot-postgres-jpa-gradle-clean-catalog-jwt",
            "java-spring-boot-postgres-jdbc-maven-mvc-catalog",
            "java-spring-boot-postgres-jdbc-gradle-mvc-catalog",
            "java-spring-boot-postgres-jpa-maven-mvc-catalog",
            "java-spring-boot-postgres-jpa-gradle-mvc-catalog",
            "java-spring-boot-postgres-jdbc-maven-mvc-catalog-jwt",
            "java-spring-boot-postgres-jdbc-gradle-mvc-catalog-jwt",
            "java-spring-boot-postgres-jpa-maven-mvc-catalog-jwt",
            "java-spring-boot-postgres-jpa-gradle-mvc-catalog-jwt",
        ]
    );
    for field in [
        "stack.framework=",
        "stack.data_access=",
        "example=",
        "auth=",
        "delivery=",
    ] {
        assert_eq!(stdout.matches(field).count(), 84, "{field}");
    }
}

#[test]
fn create_and_validate_help_list_their_options() {
    let shared = [
        "--config",
        "--language",
        "--language-version",
        "--framework",
        "--database",
        "--database-name",
        "--data-access",
        "--example",
        "--json",
    ];
    let write_only = ["--dir", "--yes", "--dry-run"];
    let (_, create, _) = sany(&["create", "--help"]);
    let (_, validate, _) = sany(&["validate", "--help"]);
    for option in shared.iter().chain(&write_only) {
        assert!(create.contains(option), "create: {option}");
    }
    for option in shared {
        assert!(validate.contains(option), "validate: {option}");
    }
    for option in write_only {
        assert!(!validate.contains(option), "validate: {option}");
    }
}

#[test]
fn rejected_inputs_exit_2_with_their_message() {
    let name_rule = r#"project_name: must start with a lowercase letter and contain only lowercase letters, digits and "-" (at most 63 characters)"#;
    let cases: [(&[&str], &str); 15] = [
        (&["validate"], "project_name: a project name is required"),
        (&["validate", "Bad_Name"], name_rule),
        (
            &["validate", "fn"],
            r#"project_name: "fn" is reserved by Rust or Cargo"#,
        ),
        (&["validate", "9lives"], name_rule),
        (
            &["validate", "demo", "--language", "typescript"],
            r#"is planned but not supported yet (allowed: go, java, rust)"#,
        ),
        (
            &["validate", "demo", "--language", "cobol"],
            r#"unknown value "cobol" (allowed: go, java, rust)"#,
        ),
        (
            &["validate", "demo", "--example", "nope"],
            r#"example: unknown value "nope" (allowed: catalog, crud, minimal)"#,
        ),
        (
            &["validate", "demo", "--auth", "nope"],
            r#"auth: unknown value "nope" (allowed: jwt, none)"#,
        ),
        (
            &["validate", "demo", "--database", "mysql"],
            r#"unknown value "mysql" (allowed: postgres)"#,
        ),
        (
            &[
                "validate",
                "demo",
                "--language",
                "go",
                "--framework",
                "axum",
            ],
            "these choices do not form a supported combination (allowed: rust-axum-postgres-sqlx-clean-minimal, rust-axum-postgres-sqlx-clean-crud, rust-axum-postgres-sqlx-clean-minimal-jwt, rust-axum-postgres-sqlx-clean-crud-jwt, rust-axum-postgres-sqlx-mvc-minimal, rust-axum-postgres-sqlx-mvc-crud, rust-axum-postgres-sqlx-mvc-minimal-jwt, rust-axum-postgres-sqlx-mvc-crud-jwt, rust-axum-postgres-sqlx-clean-catalog, rust-axum-postgres-sqlx-clean-catalog-jwt, rust-axum-postgres-sqlx-mvc-catalog, rust-axum-postgres-sqlx-mvc-catalog-jwt, go-gin-postgres-pgx-clean-minimal, go-gin-postgres-pgx-clean-crud, go-gin-postgres-pgx-clean-minimal-jwt, go-gin-postgres-pgx-clean-crud-jwt, go-gin-postgres-pgx-mvc-minimal, go-gin-postgres-pgx-mvc-crud, go-gin-postgres-pgx-mvc-minimal-jwt, go-gin-postgres-pgx-mvc-crud-jwt, go-gin-postgres-pgx-clean-catalog, go-gin-postgres-pgx-clean-catalog-jwt, go-echo-postgres-pgx-clean-minimal, go-echo-postgres-pgx-clean-crud, go-echo-postgres-pgx-clean-minimal-jwt, go-echo-postgres-pgx-clean-crud-jwt, go-echo-postgres-pgx-clean-catalog, go-echo-postgres-pgx-clean-catalog-jwt, go-echo-postgres-pgx-mvc-minimal, go-echo-postgres-pgx-mvc-crud, go-echo-postgres-pgx-mvc-minimal-jwt, go-echo-postgres-pgx-mvc-crud-jwt, go-echo-postgres-pgx-mvc-catalog, go-echo-postgres-pgx-mvc-catalog-jwt, go-gin-postgres-pgx-mvc-catalog, go-gin-postgres-pgx-mvc-catalog-jwt, java-spring-boot-postgres-jdbc-maven-clean-minimal, java-spring-boot-postgres-jdbc-maven-clean-crud, java-spring-boot-postgres-jdbc-gradle-clean-minimal, java-spring-boot-postgres-jdbc-gradle-clean-crud, java-spring-boot-postgres-jpa-maven-clean-minimal, java-spring-boot-postgres-jpa-maven-clean-crud, java-spring-boot-postgres-jpa-gradle-clean-minimal, java-spring-boot-postgres-jpa-gradle-clean-crud, java-spring-boot-postgres-jdbc-maven-mvc-minimal, java-spring-boot-postgres-jdbc-maven-mvc-crud, java-spring-boot-postgres-jdbc-gradle-mvc-minimal, java-spring-boot-postgres-jdbc-gradle-mvc-crud, java-spring-boot-postgres-jpa-maven-mvc-minimal, java-spring-boot-postgres-jpa-maven-mvc-crud, java-spring-boot-postgres-jpa-gradle-mvc-minimal, java-spring-boot-postgres-jpa-gradle-mvc-crud, java-spring-boot-postgres-jdbc-maven-mvc-minimal-jwt, java-spring-boot-postgres-jdbc-maven-mvc-crud-jwt, java-spring-boot-postgres-jdbc-gradle-mvc-minimal-jwt, java-spring-boot-postgres-jdbc-gradle-mvc-crud-jwt, java-spring-boot-postgres-jpa-maven-mvc-minimal-jwt, java-spring-boot-postgres-jpa-maven-mvc-crud-jwt, java-spring-boot-postgres-jpa-gradle-mvc-minimal-jwt, java-spring-boot-postgres-jpa-gradle-mvc-crud-jwt, java-spring-boot-postgres-jdbc-maven-clean-minimal-jwt, java-spring-boot-postgres-jdbc-maven-clean-crud-jwt, java-spring-boot-postgres-jdbc-gradle-clean-minimal-jwt, java-spring-boot-postgres-jdbc-gradle-clean-crud-jwt, java-spring-boot-postgres-jpa-maven-clean-minimal-jwt, java-spring-boot-postgres-jpa-maven-clean-crud-jwt, java-spring-boot-postgres-jpa-gradle-clean-minimal-jwt, java-spring-boot-postgres-jpa-gradle-clean-crud-jwt, java-spring-boot-postgres-jdbc-maven-clean-catalog, java-spring-boot-postgres-jdbc-gradle-clean-catalog, java-spring-boot-postgres-jpa-maven-clean-catalog, java-spring-boot-postgres-jpa-gradle-clean-catalog, java-spring-boot-postgres-jdbc-maven-clean-catalog-jwt, java-spring-boot-postgres-jdbc-gradle-clean-catalog-jwt, java-spring-boot-postgres-jpa-maven-clean-catalog-jwt, java-spring-boot-postgres-jpa-gradle-clean-catalog-jwt, java-spring-boot-postgres-jdbc-maven-mvc-catalog, java-spring-boot-postgres-jdbc-gradle-mvc-catalog, java-spring-boot-postgres-jpa-maven-mvc-catalog, java-spring-boot-postgres-jpa-gradle-mvc-catalog, java-spring-boot-postgres-jdbc-maven-mvc-catalog-jwt, java-spring-boot-postgres-jdbc-gradle-mvc-catalog-jwt, java-spring-boot-postgres-jpa-maven-mvc-catalog-jwt, java-spring-boot-postgres-jpa-gradle-mvc-catalog-jwt)",
        ),
        (
            &[
                "validate",
                "demo",
                "--language",
                "go",
                "--language-version",
                "1.24",
            ],
            "1.24 is below the minimum 1.25 for template go/gin",
        ),
        (
            &[
                "validate",
                "demo",
                "--language",
                "rust",
                "--language-version",
                "1.93",
            ],
            "1.93 is below the minimum 1.94 for template rust/axum",
        ),
        (
            &["validate", "demo", "--language-version", "banana"],
            r#"stack.language_version: "banana" is not `latest` or a MAJOR or MAJOR.MINOR version such as 1.94"#,
        ),
        (
            &["validate", "demo", "--project-type", "web"],
            r#"project_type: unknown value "web" (allowed: api)"#,
        ),
        (
            &["create", "demo", "--yes", "--language", "cobol"],
            r#"unknown value "cobol" (allowed: go, java, rust)"#,
        ),
    ];
    let cwd = scratch("rejected");
    for (args, message) in cases {
        let (code, stdout, stderr) = sany_in(&cwd, args);
        assert_eq!(code, 2, "{args:?}");
        assert_eq!(stdout, "", "{args:?}");
        assert!(stderr.contains(message), "{args:?}: {stderr}");
    }
    assert_eq!(fs::read_dir(&cwd).unwrap().count(), 0);
    fs::remove_dir_all(&cwd).unwrap();
}

#[test]
fn accepted_inputs_print_ok() {
    let cases: [&[&str]; 4] = [
        &["validate", "demo"],
        &["validate", "demo", "--language", "go"],
        &["validate", "demo", "--framework", "gin"],
        &["validate", "demo", "--language-version", "1.94"],
    ];
    for args in cases {
        assert_eq!(sany(args), (0, "ok\n".into(), String::new()), "{args:?}");
    }
    let go_newer = [
        "validate",
        "demo",
        "--language",
        "go",
        "--language-version",
        "1.26",
    ];
    assert_eq!(sany(&go_newer).0, 0);
}

#[test]
fn java_flags_select_the_template_and_reject_what_it_lacks() {
    for args in [
        &["validate", "demo", "--build-tool", "maven"][..],
        &[
            "validate",
            "demo",
            "--language",
            "java",
            "--data-access",
            "jpa",
        ],
        &[
            "validate",
            "demo",
            "--build-tool",
            "gradle",
            "--group-id",
            "dev.acme",
        ],
        &["validate", "demo", "--language", "java", "--auth", "jwt"],
    ] {
        assert_eq!(sany(args), (0, "ok\n".into(), String::new()), "{args:?}");
    }
    for (args, message) in [
        (&["--group-id", "1abc"][..], "stack.group_id"),
        (&["--language-version", "17"][..], "below the minimum 21"),
    ] {
        let args = [&["validate", "demo", "--language", "java"][..], args].concat();
        let (code, _, err) = sany(&args);
        assert_eq!(code, 2, "{args:?}");
        assert!(err.contains(message), "{err}");
    }
}

#[test]
fn json_failure_names_the_field_and_the_allowed_values() {
    let (code, stdout, _) = sany(&["validate", "demo", "--json", "--language", "cobol"]);
    assert_eq!(code, 2);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["ok"], false);
    assert_eq!(value["issues"][0]["field"], "stack.language");
    assert_eq!(
        value["issues"][0]["allowed"],
        serde_json::json!(["go", "java", "rust"])
    );
}

fn write_config(dir: &Path, file: &str, text: &str) -> String {
    let path = dir.join(file);
    fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn config_file_sets_the_stack_and_flags_override_it() {
    let dir = scratch("config");
    let yaml = write_config(
        &dir,
        "cfg.yaml",
        "project_name: from-file\nstack:\n  language: go\n",
    );
    let json = write_config(
        &dir,
        "cfg.json",
        r#"{"project_name":"from-file","stack":{"language":"go"}}"#,
    );
    assert_eq!(sany(&["validate", "--config", &yaml]).1, "ok\n");
    assert_eq!(sany(&["validate", "--config", &json]).1, "ok\n");

    let (_, go, _) = sany(&["create", "--config", &yaml, "--dry-run"]);
    assert!(go.lines().any(|l| l == "go.mod") && !go.lines().any(|l| l == "Cargo.toml"));
    let (_, rust, _) = sany(&[
        "create",
        "--config",
        &yaml,
        "--language",
        "rust",
        "--dry-run",
    ]);
    assert!(rust.lines().any(|l| l == "Cargo.toml") && !rust.lines().any(|l| l == "go.mod"));

    let out = dir.to_str().unwrap();
    assert_eq!(
        sany(&["create", "other", "--config", &yaml, "--yes", "--dir", out]).0,
        0
    );
    let go_mod = fs::read_to_string(dir.join("other/go.mod")).unwrap();
    assert!(go_mod.starts_with("module other\n"), "{go_mod}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn config_file_with_an_unknown_key_lists_the_allowed_keys() {
    let dir = scratch("unknown-key");
    let path = write_config(&dir, "bad.yaml", "project_name: x\nstack:\n  colour: red\n");
    let (code, _, stderr) = sany(&["validate", "--config", &path]);
    assert_eq!(code, 2);
    assert!(
        stderr.starts_with("stack.colour: unknown field"),
        "{stderr}"
    );
    assert!(
        stderr.contains("allowed: language, language_version"),
        "{stderr}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_config_file_exits_1_with_the_os_error() {
    let (code, _, stderr) = sany(&["validate", "demo", "--config", "missing.yaml"]);
    assert_eq!(code, 1);
    assert!(stderr.starts_with("cannot read missing.yaml: "), "{stderr}");
}

#[test]
fn generated_projects_have_the_documented_shape() {
    let parent = scratch("shape");
    for case in &CASES {
        let target = create(&parent, case.name, case.args);
        let files = tree(&target);
        assert_eq!(files.len(), case.files, "{}", case.name);
        for expected in [case.marker, "sany.yaml", ".env.example", case.migration] {
            assert!(files.contains_key(expected), "{}: {expected}", case.name);
        }
        let manifest = target.join("sany.yaml");
        assert_eq!(
            sany(&["validate", "--config", manifest.to_str().unwrap()]).1,
            "ok\n"
        );
    }
    assert!(parent.join("demo-go/cmd/server/main.go").is_file());
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn same_config_gives_identical_trees() {
    let (first, second) = (scratch("same-a"), scratch("same-b"));
    for case in &CASES {
        let a = create(&first, "same", case.args);
        let b = create(&second, "same", case.args);
        assert_eq!(tree(&a), tree(&b), "{}", case.name);
        fs::remove_dir_all(&a).unwrap();
        fs::remove_dir_all(&b).unwrap();
    }
    fs::remove_dir_all(&first).unwrap();
    fs::remove_dir_all(&second).unwrap();
}

#[test]
fn generated_text_has_no_template_markers_no_cr_and_ends_in_a_newline() {
    let parent = scratch("hygiene");
    for case in &CASES {
        for (path, text) in tree(&create(&parent, case.name, case.args)) {
            let at = format!("{}/{path}", case.name);
            assert!(!text.contains("{{") && !text.contains("{%"), "{at}");
            assert!(path.ends_with(".cmd") || !text.contains('\r'), "{at}");
            assert!(text.ends_with('\n'), "{at}");
        }
    }
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn create_makes_a_missing_parent_directory() {
    let parent = scratch("deep");
    let nested = parent.join("a/b");
    assert_eq!(
        sany(&["create", "demo", "--yes", "--dir", nested.to_str().unwrap()]).0,
        0
    );
    assert!(nested.join("demo/Cargo.toml").is_file());
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn dry_run_json_includes_the_manifest() {
    let cwd = scratch("dry-json");
    let (code, stdout, _) = sany_in(&cwd, &["create", "dry", "--dry-run", "--json"]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["ok"], true);
    assert!(
        value["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "sany.yaml")
    );
    assert_eq!(fs::read_dir(&cwd).unwrap().count(), 0);
    fs::remove_dir_all(&cwd).unwrap();
}

#[test]
fn database_name_reaches_the_env_example() {
    let parent = scratch("dbname");
    let target = create(&parent, "demo-db", &["--database-name", "custom_db"]);
    let env = fs::read_to_string(target.join(".env.example")).unwrap();
    assert!(
        env.contains("DATABASE_URL=postgres://postgres:postgres@localhost:5432/custom_db\n"),
        "{env}"
    );
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn rust_crate_name_uses_underscores_while_the_package_keeps_dashes() {
    let parent = scratch("crate");
    let target = create(&parent, "my-api", &[]);
    let cargo = fs::read_to_string(target.join("Cargo.toml")).unwrap();
    let main = fs::read_to_string(target.join("src/main.rs")).unwrap();
    assert!(cargo.contains("name = \"my-api\"\n"), "{cargo}");
    assert!(main.contains("use my_api::config::Config;"), "{main}");
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn rust_toolchain_is_pinned_only_when_a_version_is_given() {
    let parent = scratch("toolchain");
    let default = create(&parent, "plain", &[]);
    let pinned = create(&parent, "pinned", &["--language-version", "1.94"]);
    assert!(!default.join("rust-toolchain.toml").exists());
    let file = fs::read_to_string(pinned.join("rust-toolchain.toml")).unwrap();
    assert!(file.contains("channel = \"1.94\""), "{file}");
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn go_mod_carries_the_module_and_the_go_version() {
    let parent = scratch("gomod");
    let default = create(&parent, "godefault", &["--language", "go"]);
    let pinned = create(
        &parent,
        "gopinned",
        &["--language", "go", "--language-version", "1.26"],
    );
    let default_mod = fs::read_to_string(default.join("go.mod")).unwrap();
    let pinned_mod = fs::read_to_string(pinned.join("go.mod")).unwrap();
    assert!(
        default_mod.starts_with("module godefault\n\ngo 1.25.0\n"),
        "{default_mod}"
    );
    assert!(
        pinned_mod.starts_with("module gopinned\n\ngo 1.26.0\n"),
        "{pinned_mod}"
    );
    assert!(!default_mod.contains("toolchain"), "{default_mod}");
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn the_mvc_architecture_is_offered_for_every_language() {
    for (language, marker) in [
        ("rust", "Cargo.toml"),
        ("go", "go.mod"),
        ("java", "pom.xml"),
    ] {
        let (code, stdout, stderr) = sany(&[
            "create",
            "demo",
            "--language",
            language,
            "--architecture",
            "mvc",
            "--dry-run",
        ]);
        assert_eq!(code, 0, "{language}: {stderr}");
        assert!(stdout.lines().any(|l| l == marker), "{language}");
    }
    let (code, stdout, _) = sany(&["create", "demo", "--architecture", "mvc", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(stdout.lines().any(|l| l == "src/controllers/mod.rs"));
    let (code, stdout, _) = sany(&["create", "demo", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(!stdout.lines().any(|l| l == "src/controllers/mod.rs"));
}

#[test]
fn the_mvc_architecture_offers_jwt_for_every_language() {
    for (language, marker, auth_file) in [
        ("rust", "Cargo.toml", "src/controllers/auth_controller.rs"),
        ("go", "go.mod", "controllers/auth_controller.go"),
        (
            "java",
            "pom.xml",
            "src/main/java/com/example/demo/controller/AuthController.java",
        ),
    ] {
        let (code, stdout, stderr) = sany(&[
            "create",
            "demo",
            "--language",
            language,
            "--architecture",
            "mvc",
            "--auth",
            "jwt",
            "--dry-run",
        ]);
        assert_eq!(code, 0, "{language}: {stderr}");
        assert!(stdout.lines().any(|l| l == marker), "{language}");
        assert!(
            stdout.lines().any(|l| l == auth_file),
            "{language}: {stdout}"
        );
    }
}
