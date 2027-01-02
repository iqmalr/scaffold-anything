mod common;

use std::fs;

use common::{sany, scratch};

#[test]
fn list_prints_one_line_per_combination_with_its_id() {
    let (code, stdout, _) = sany(&["list"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.lines().count(), sany_core::supported().len());
    assert!(stdout.starts_with("rust-axum-postgres-sqlx-clean-minimal\t"));
}

#[test]
fn validate_accepts_a_name_alone() {
    let (code, stdout, _) = sany(&["validate", "my-api"]);
    assert_eq!((code, stdout.as_str()), (0, "ok\n"));
}

#[test]
fn validate_without_a_name_exits_2_and_names_the_field() {
    let (code, _, stderr) = sany(&["validate"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("project_name"), "{stderr}");
}

#[test]
fn validate_reports_every_issue() {
    let (code, _, stderr) = sany(&[
        "validate",
        "Bad_Name",
        "--language",
        "typescript",
        "--framework",
        "nope",
    ]);
    assert_eq!(code, 2);
    assert_eq!(stderr.lines().count(), 3, "{stderr}");
}

#[test]
fn language_version_below_minimum_is_rejected() {
    let (code, _, stderr) = sany(&["validate", "my-api", "--language-version", "1.93"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("1.94"), "{stderr}");
    assert_eq!(
        sany(&["validate", "my-api", "--language-version", "1.100"]).0,
        0
    );
}

#[test]
fn bare_major_language_version_is_below_minimum() {
    let (code, _, stderr) = sany(&["validate", "my-api", "--language-version", "1"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("below the minimum 1.94"), "{stderr}");
}

#[test]
fn go_has_its_own_defaults_and_minimum() {
    let (code, stdout, _) = sany(&["validate", "my-api", "--language", "go", "--json"]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(
        value["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "go.mod")
    );
    let (code, _, stderr) = sany(&[
        "validate",
        "my-api",
        "--language",
        "go",
        "--language-version",
        "1.24",
    ]);
    assert_eq!(code, 2);
    assert!(stderr.contains("1.25"), "{stderr}");
}

#[test]
fn json_success_lists_files_and_nothing_else() {
    let (code, stdout, _) = sany(&["validate", "my-api", "--json"]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["ok"], true);
    assert!(
        value["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "Cargo.toml")
    );
}

#[test]
fn json_failure_carries_issue_fields() {
    let (code, stdout, stderr) =
        sany(&["validate", "--json", "--language", "typescript", "my-api"]);
    assert_eq!(code, 2);
    assert_eq!(stderr, "");
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["ok"], false);
    let issue = &value["issues"][0];
    assert_eq!(issue["field"], "stack.language");
    assert_eq!(issue["code"], "not_supported_yet");
    assert!(issue["allowed"].is_array());
}

#[test]
fn config_file_is_overridden_by_flags_and_name() {
    let dir = std::env::temp_dir().join(format!("sany-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("c.yaml");
    fs::write(
        &file,
        "project_name: from-file\nstack:\n  language: typescript\n",
    )
    .unwrap();
    let path = file.to_str().unwrap();
    assert_eq!(sany(&["validate", "--config", path]).0, 2);
    assert_eq!(
        sany(&["validate", "--config", path, "--language", "rust", "x-api"]).0,
        0
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unreadable_config_exits_1() {
    let (code, _, stderr) = sany(&["validate", "--config", "/nonexistent/sany.yaml"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("cannot read"), "{stderr}");
}

#[test]
fn empty_delivery_value_means_empty_list() {
    assert_eq!(sany(&["validate", "my-api", "--delivery", ""]).0, 0);
}

#[test]
fn repeated_and_comma_lists_are_the_same() {
    let a = sany(&[
        "validate",
        "my-api",
        "--communication",
        "rest,grpc",
        "--json",
    ]);
    let b = sany(&[
        "validate",
        "my-api",
        "--communication",
        "rest",
        "--communication",
        "grpc",
        "--json",
    ]);
    assert_eq!(a, b);
}

#[test]
fn create_writes_the_project_and_matches_generate() {
    let dir = scratch("ok");
    let (code, stdout, _) = sany(&["create", "my-api", "--yes", "--dir", dir.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("created "), "{stdout}");
    let raw = sany_core::parse("project_name: my-api").unwrap();
    let files = sany_core::generate(&sany_core::resolve(raw).unwrap()).unwrap();
    for file in files {
        let written = fs::read(dir.join("my-api").join(&file.path)).unwrap();
        assert_eq!(written, file.content, "{}", file.path);
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn create_into_a_non_empty_directory_leaves_it_unchanged() {
    let dir = scratch("busy");
    let target = dir.join("my-api");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("keep.txt"), "mine").unwrap();
    let (code, _, stderr) = sany(&["create", "my-api", "--dir", dir.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(stderr.contains("not an empty directory"), "{stderr}");
    assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(target.join("keep.txt")).unwrap(), "mine");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn create_accepts_an_existing_empty_directory() {
    let dir = scratch("empty");
    fs::create_dir_all(dir.join("my-api")).unwrap();
    assert_eq!(
        sany(&["create", "my-api", "--dir", dir.to_str().unwrap()]).0,
        0
    );
    assert!(dir.join("my-api/Cargo.toml").is_file());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn delivery_adds_the_docker_files() {
    let dir = scratch("delivery");
    let files = |delivery: &str| {
        let (code, stdout, _) = sany(&[
            "create",
            "my-api",
            "--dry-run",
            "--delivery",
            delivery,
            "--dir",
            dir.to_str().unwrap(),
        ]);
        assert_eq!(code, 0);
        stdout
    };
    let docker = files("docker");
    assert!(docker.lines().any(|l| l == "Dockerfile"), "{docker}");
    assert!(!docker.lines().any(|l| l == "compose.yaml"), "{docker}");
    assert!(files("docker,compose").lines().any(|l| l == "compose.yaml"));
    assert_eq!(sany(&["validate", "my-api", "--delivery", "compose"]).0, 2);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn dry_run_lists_files_and_writes_nothing() {
    let dir = scratch("dry");
    let (code, stdout, _) = sany(&[
        "create",
        "my-api",
        "--dry-run",
        "--dir",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    assert!(stdout.lines().any(|l| l == "Cargo.toml"), "{stdout}");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn invalid_create_exits_2_and_writes_nothing() {
    let dir = scratch("bad");
    let (code, _, stderr) = sany(&["create", "Bad_Name", "--dir", dir.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(stderr.contains("project_name"), "{stderr}");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn create_json_lists_files_and_nothing_else() {
    let dir = scratch("json");
    let (code, stdout, _) = sany(&["create", "my-api", "--json", "--dir", dir.to_str().unwrap()]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["ok"], true);
    assert!(dir.join("my-api/Cargo.toml").is_file());
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn write_error_leaves_no_partial_project() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("ro");
    let target = dir.join("my-api");
    fs::create_dir_all(&target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o500)).unwrap();
    let writable = fs::write(target.join("probe"), "").is_ok();
    let (code, _, _) = sany(&["create", "my-api", "--dir", dir.to_str().unwrap()]);
    if !writable {
        assert_eq!(code, 1);
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }
    fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn created_sany_yaml_validates_and_names_the_template() {
    let dir = scratch("manifest");
    let args = ["create", "my-api", "--language-version", "1.100", "--dir"];
    assert_eq!(sany(&[&args[..], &[dir.to_str().unwrap()]].concat()).0, 0);
    let file = dir.join("my-api/sany.yaml");
    let text = fs::read_to_string(&file).unwrap();
    let version = sany_core::template_version("rust/axum").unwrap();
    assert!(
        text.starts_with(&format!("# template: rust/axum@{version}\n")),
        "{text}"
    );
    assert_eq!(sany(&["validate", "--config", file.to_str().unwrap()]).0, 0);
    assert!(dir.join("my-api/rust-toolchain.toml").is_file());
    assert!(text.contains("\nexample: minimal\n"), "{text}");
    assert!(text.contains("\nauth: none\n"), "{text}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn auth_jwt_writes_the_auth_files_and_is_recorded_in_sany_yaml() {
    for (language, middleware) in [
        ("go", "internal/delivery/auth_middleware.go"),
        ("rust", "src/delivery/auth_middleware.rs"),
    ] {
        let dir = scratch(&format!("auth-jwt-{language}"));
        let parent = dir.to_str().unwrap();
        let args = [
            "create",
            "my-api",
            "--language",
            language,
            "--auth",
            "jwt",
            "--dir",
            parent,
        ];
        let (code, _, err) = sany(&args);
        assert_eq!(code, 0, "{err}");
        let project = dir.join("my-api");
        let text = fs::read_to_string(project.join("sany.yaml")).unwrap();
        assert!(text.contains("\nauth: jwt\n"), "{text}");
        assert!(
            text.contains(&format!("\n  language: {language}\n")),
            "{text}"
        );
        assert!(project.join(middleware).is_file(), "{language}");
        assert!(project.join("migrations/0002_create_users.sql").is_file());
        assert_eq!(
            sany(&[
                "validate",
                "--config",
                project.join("sany.yaml").to_str().unwrap()
            ])
            .0,
            0
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn auth_jwt_with_the_mvc_architecture_writes_the_auth_files() {
    for (language, controller, migration) in [
        (
            "go",
            "controllers/auth_controller.go",
            "migrations/0002_create_users.sql",
        ),
        (
            "rust",
            "src/controllers/auth_controller.rs",
            "migrations/0002_create_users.sql",
        ),
        (
            "java",
            "src/main/java/com/example/myapi/controller/AuthController.java",
            "src/main/resources/db/migration/V2__create_users.sql",
        ),
    ] {
        let dir = scratch(&format!("auth-jwt-mvc-{language}"));
        let parent = dir.to_str().unwrap();
        let args = [
            "create",
            "my-api",
            "--language",
            language,
            "--architecture",
            "mvc",
            "--auth",
            "jwt",
            "--dir",
            parent,
        ];
        let (code, _, err) = sany(&args);
        assert_eq!(code, 0, "{err}");
        let project = dir.join("my-api");
        let text = fs::read_to_string(project.join("sany.yaml")).unwrap();
        assert!(text.contains("\nauth: jwt\n"), "{text}");
        assert!(text.contains("\narchitecture: mvc\n"), "{text}");
        assert!(project.join(controller).is_file(), "{language}");
        assert!(project.join(migration).is_file(), "{language}");
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn the_catalog_example_writes_categories_and_products() {
    for (language, architecture, files, migration) in [
        (
            "go",
            "clean",
            [
                "internal/infrastructure/postgres/category_repository.go",
                "internal/infrastructure/postgres/product_repository.go",
            ],
            "migrations/0001_create_catalog.sql",
        ),
        (
            "go",
            "mvc",
            ["models/category.go", "models/product.go"],
            "migrations/0001_create_catalog.sql",
        ),
        (
            "rust",
            "clean",
            [
                "src/infrastructure/postgres_category_repository.rs",
                "src/infrastructure/postgres_product_repository.rs",
            ],
            "migrations/0001_create_catalog.sql",
        ),
        (
            "rust",
            "mvc",
            [
                "src/controllers/category_controller.rs",
                "src/controllers/product_controller.rs",
            ],
            "migrations/0001_create_catalog.sql",
        ),
        (
            "java",
            "clean",
            [
                "src/main/java/com/example/myapi/infrastructure/persistence/JdbcCategoryRepository.java",
                "src/main/java/com/example/myapi/delivery/ProductController.java",
            ],
            "src/main/resources/db/migration/V1__create_catalog.sql",
        ),
        (
            "java",
            "mvc",
            [
                "src/main/java/com/example/myapi/controller/CategoryController.java",
                "src/main/java/com/example/myapi/repository/JdbcProductRepository.java",
            ],
            "src/main/resources/db/migration/V1__create_catalog.sql",
        ),
    ] {
        let dir = scratch(&format!("catalog-{language}-{architecture}"));
        let parent = dir.to_str().unwrap();
        let args = [
            "create",
            "my-api",
            "--language",
            language,
            "--architecture",
            architecture,
            "--example",
            "catalog",
            "--dir",
            parent,
        ];
        let (code, _, err) = sany(&args);
        assert_eq!(code, 0, "{err}");
        let project = dir.join("my-api");
        let text = fs::read_to_string(project.join("sany.yaml")).unwrap();
        assert!(text.contains("\nexample: catalog\n"), "{text}");
        for file in files {
            assert!(
                project.join(file).is_file(),
                "{language} {architecture}: {file}"
            );
        }
        assert!(project.join(migration).is_file());
        assert!(!project.join(migration.replace("catalog", "items")).exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn the_echo_framework_writes_an_echo_project_and_go_alone_still_gives_gin() {
    for (framework, architecture, module) in [
        (Some("echo"), "clean", "github.com/labstack/echo/v5"),
        (Some("echo"), "mvc", "github.com/labstack/echo/v5"),
        (None, "clean", "github.com/gin-gonic/gin"),
        (None, "mvc", "github.com/gin-gonic/gin"),
    ] {
        let dir = scratch(&format!(
            "framework-{}-{architecture}",
            framework.unwrap_or("default")
        ));
        let parent = dir.to_str().unwrap();
        let mut args = vec![
            "create",
            "my-api",
            "--language",
            "go",
            "--architecture",
            architecture,
            "--dir",
            parent,
        ];
        if let Some(framework) = framework {
            args.extend(["--framework", framework]);
        }
        let (code, _, err) = sany(&args);
        assert_eq!(code, 0, "{err}");
        let project = dir.join("my-api");
        let go_mod = fs::read_to_string(project.join("go.mod")).unwrap();
        assert!(
            go_mod.contains(module),
            "{framework:?} {architecture}: {go_mod}"
        );
        let text = fs::read_to_string(project.join("sany.yaml")).unwrap();
        let expected = framework.unwrap_or("gin");
        assert!(text.contains(&format!("framework: {expected}\n")), "{text}");
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn the_echo_framework_is_refused_for_the_other_languages() {
    for language in ["rust", "java"] {
        let (code, _, err) = sany(&[
            "validate",
            "my-api",
            "--language",
            language,
            "--framework",
            "echo",
        ]);
        assert_eq!(code, 2, "{language}");
        assert!(err.contains("do not form a supported combination"), "{err}");
    }
}

#[test]
fn auth_jwt_with_java_writes_the_auth_migrations() {
    let dir = scratch("auth-java");
    let parent = dir.to_str().unwrap();
    let args = [
        "create",
        "my-api",
        "--language",
        "java",
        "--auth",
        "jwt",
        "--dir",
        parent,
    ];
    let (code, _, err) = sany(&args);
    assert_eq!(code, 0, "{err}");
    let migrations = dir.join("my-api/src/main/resources/db/migration");
    assert!(migrations.join("V2__create_users.sql").exists());
    assert!(migrations.join("V3__create_refresh_tokens.sql").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_chosen_example_is_written_to_sany_yaml() {
    let dir = scratch("example");
    let parent = dir.to_str().unwrap();
    let args = ["create", "my-api", "--example", "crud", "--dir", parent];
    assert_eq!(sany(&args).0, 0);
    let text = fs::read_to_string(dir.join("my-api/sany.yaml")).unwrap();
    assert!(text.contains("\nexample: crud\n"), "{text}");
    fs::remove_dir_all(&dir).unwrap();
}
