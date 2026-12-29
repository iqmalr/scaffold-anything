use include_dir::Dir;
use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, UndefinedBehavior, context};
use serde::{Deserialize, Serialize};

use crate::TEMPLATES;
use crate::config::Config;
use crate::error::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub path: String,
    pub content: Vec<u8>,
    pub executable: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub id: String,
    pub version: String,
    pub schema_version: String,
    pub language_min_version: String,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileEntry {
    pub path: String,
    pub source: Option<String>,
    #[serde(default)]
    pub executable: bool,
    #[serde(default)]
    pub binary: bool,
    pub when: Option<String>,
}

impl FileEntry {
    fn source_path(&self, template: &str) -> String {
        let source = self.source.as_ref().unwrap_or(&self.path);
        format!("{template}/files/{source}.j2")
    }
}

pub(crate) fn manifest(dir: &Dir, template: &str) -> Result<Manifest, Error> {
    let file = dir
        .get_file(format!("{template}/template.yaml"))
        .ok_or_else(|| Error::template(template, "template.yaml not found"))?;
    let text = file
        .contents_utf8()
        .ok_or_else(|| Error::template(template, "template.yaml is not UTF-8"))?;
    let manifest: Manifest =
        serde_norway::from_str(text).map_err(|e| Error::template(template, e.to_string()))?;
    if manifest.id != template {
        return Err(Error::template(
            template,
            format!("manifest id is `{}`", manifest.id),
        ));
    }
    if manifest.schema_version != "1" {
        return Err(Error::template(
            template,
            format!("unsupported schema_version `{}`", manifest.schema_version),
        ));
    }
    Ok(manifest)
}

pub fn template_version(template: &str) -> Result<String, Error> {
    manifest(&TEMPLATES, template).map(|m| m.version)
}

pub fn generate(config: &Config) -> Result<Vec<File>, Error> {
    render(&TEMPLATES, config)
}

pub(crate) fn render(dir: &Dir, config: &Config) -> Result<Vec<File>, Error> {
    let template = config.template.as_str();
    let manifest = manifest(dir, template)?;
    let vars = context! {
        project_name => &config.project_name,
        crate_name => config.crate_name(),
        database_name => &config.stack.database_name,
        example => &config.example,
        auth => &config.auth,
        delivery => &config.delivery,
        language_version => &config.stack.language_version,
        language_min_version => &manifest.language_min_version,
        build_tool => &config.stack.build_tool,
        data_access => &config.stack.data_access,
        group_id => config.stack.group_id.as_deref().unwrap_or_default(),
        package_name => config.package_name(),
        package_path => config.package_name().replace('.', "/"),
    };

    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_syntax(
        SyntaxConfig::builder()
            .keep_trailing_newline(true)
            .build()
            .expect("default delimiters are valid"),
    );
    env.set_auto_escape_callback(|_| AutoEscape::None);

    let mut files = Vec::new();
    for entry in &manifest.files {
        let path = env
            .render_str(&entry.path, &vars)
            .map_err(|e| Error::template(template, format!("path {}: {e}", entry.path)))?;
        if !is_safe_path(&path) {
            return Err(Error::template(
                template,
                format!("unsafe output path `{path}`"),
            ));
        }
        if let Some(when) = &entry.when {
            let expr = env
                .compile_expression(when)
                .map_err(|e| Error::template(template, format!("`when` of {}: {e}", entry.path)))?;
            let on = expr
                .eval(&vars)
                .map_err(|e| Error::template(template, format!("`when` of {}: {e}", entry.path)))?;
            if !on.is_true() {
                continue;
            }
        }
        let source_path = entry.source_path(template);
        let source = dir
            .get_file(&source_path)
            .map(|f| f.contents())
            .ok_or_else(|| Error::template(template, format!("{source_path} is missing")))?;
        let content = if entry.binary || !has_template_syntax(source) {
            source.to_vec()
        } else {
            let text = std::str::from_utf8(source)
                .map_err(|_| Error::template(template, format!("{source_path} is not UTF-8")))?
                .replace("\r\n", "\n");
            env.render_named_str(&source_path, &text, &vars)
                .map_err(|e| Error::template(template, format!("{source_path}: {e}")))?
                .into_bytes()
        };
        let content = if path.ends_with(".java") {
            sort_imports(&content)
        } else {
            content
        };
        files.push(File {
            path,
            content,
            executable: entry.executable,
        });
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    if let Some(pair) = files.windows(2).find(|w| w[0].path == w[1].path) {
        return Err(Error::template(
            template,
            format!("`{}` is listed twice", pair[0].path),
        ));
    }
    Ok(files)
}

fn sort_imports(source: &[u8]) -> Vec<u8> {
    let mut lines: Vec<&[u8]> = source.split(|b| *b == b'\n').collect();
    for block in lines.chunk_by_mut(|a, b| a.starts_with(b"import ") && b.starts_with(b"import ")) {
        block.sort_by_key(|line| line.strip_suffix(b";").unwrap_or(line));
    }
    lines.join(&b'\n')
}

fn has_template_syntax(source: &[u8]) -> bool {
    source
        .windows(2)
        .any(|w| matches!(w, b"{{" | b"{%" | b"{#"))
}

pub(crate) fn is_safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use include_dir::{DirEntry, include_dir};

    use super::*;
    use crate::{parse, resolve};

    fn config(text: &str) -> Config {
        resolve(parse(text).unwrap()).unwrap()
    }

    fn text(file: &File) -> String {
        String::from_utf8(file.content.clone()).unwrap()
    }

    fn paths(files: &[File]) -> Vec<&str> {
        files.iter().map(|f| f.path.as_str()).collect()
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../x",
            "a//b",
            "./a",
            "a/.",
            "a\\b",
            "C:/x",
            "c:x",
            "a\nb",
        ] {
            assert!(!is_safe_path(bad), "{bad:?}");
        }
        for good in ["a", "src/main.rs", ".gitignore", "migrations/0001_x.sql"] {
            assert!(is_safe_path(good), "{good:?}");
        }
    }

    #[test]
    fn manifest_with_unsafe_path_fails_the_render() {
        static FIXTURE: Dir = include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/unsafe");
        let mut c = config("project_name: a");
        c.template = "unsafe/escape".into();
        let err = render(&FIXTURE, &c).unwrap_err().to_string();
        assert!(err.contains("unsafe output path `../escape.txt`"), "{err}");
    }

    #[test]
    fn manifest_entry_takes_a_source_and_an_executable_flag() {
        static FIXTURE: Dir = include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/entry");
        let mut c = config("project_name: a");
        c.template = "source".into();
        assert_eq!(
            render(&FIXTURE, &c).unwrap(),
            [
                File {
                    path: "plain.txt".into(),
                    content: b"a\n".to_vec(),
                    executable: false,
                },
                File {
                    path: "run.sh".into(),
                    content: b"a\n".to_vec(),
                    executable: true,
                },
            ]
        );
    }

    #[test]
    fn output_path_is_rendered_before_the_safety_check() {
        static FIXTURE: Dir = include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/entry");
        let mut c = config("project_name: a");
        c.template = "rendered".into();
        assert_eq!(paths(&render(&FIXTURE, &c).unwrap()), ["src/a/main.txt"]);

        c.project_name = "..".into();
        let err = render(&FIXTURE, &c).unwrap_err().to_string();
        assert!(
            err.contains("unsafe output path `src/../main.txt`"),
            "{err}"
        );
    }

    #[test]
    fn binary_and_plain_files_are_copied_byte_for_byte() {
        static FIXTURE: Dir = include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/entry");
        let mut c = config("project_name: a");
        c.template = "bytes".into();
        let files = render(&FIXTURE, &c).unwrap();
        assert_eq!(paths(&files), ["plain.bat", "wrapper.jar"]);
        assert_eq!(files[0].content, b"echo {x}\r\n");
        assert_eq!(files[1].content, b"\xff\x00{{ nope\r\n");
    }

    #[test]
    fn java_imports_stay_sorted_for_any_group_id() {
        for group in ["com.example", "zz.acme", "aa"] {
            let c = config(&format!(
                "project_name: a\nexample: crud\nstack:\n  data_access: jpa\n  group_id: {group}"
            ));
            for file in generate(&c).unwrap() {
                if !file.path.ends_with(".java") {
                    continue;
                }
                let content = text(&file);
                for block in content.split("\n\n") {
                    let imports: Vec<&str> = block
                        .lines()
                        .filter(|l| l.starts_with("import "))
                        .map(|l| l.trim_end_matches(';'))
                        .collect();
                    assert!(imports.is_sorted(), "{}: {imports:?}", file.path);
                }
            }
        }
    }

    #[test]
    fn java_output_follows_the_build_tool_and_data_access() {
        let maven = generate(&config("project_name: my-api\nstack:\n  language: java")).unwrap();
        assert!(paths(&maven).contains(&"src/main/java/com/example/myapi/Application.java"));
        assert!(!paths(&maven).contains(&"build.gradle.kts"));
        let gradle = generate(&config("project_name: a\nstack:\n  build_tool: gradle")).unwrap();
        assert!(!paths(&gradle).contains(&"pom.xml"));
        let executable: Vec<&str> = gradle
            .iter()
            .filter(|f| f.executable)
            .map(|f| f.path.as_str())
            .collect();
        assert_eq!(executable, ["gradlew"]);
        let bytes = |p: &str| &gradle.iter().find(|f| f.path == p).unwrap().content;
        assert!(bytes("gradlew.bat").windows(2).any(|w| w == b"\r\n"));
        assert!(bytes("gradle/wrapper/gradle-wrapper.jar").starts_with(b"PK"));
        let jpa = generate(&config("project_name: a\nstack:\n  data_access: jpa")).unwrap();
        let has = |files: &[File], name: &str| paths(files).iter().any(|p| p.ends_with(name));
        assert!(has(&jpa, "/ItemEntity.java") && !has(&jpa, "/JdbcItemRepository.java"));
        assert!(has(&maven, "/JdbcItemRepository.java") && !has(&maven, "/ItemEntity.java"));
    }

    #[test]
    fn output_is_sorted_and_deterministic() {
        let c = config("project_name: payment-service");
        let first = generate(&c).unwrap();
        assert_eq!(first, generate(&c).unwrap());
        let mut sorted = paths(&first)
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        sorted.sort();
        assert_eq!(
            paths(&first),
            sorted.iter().map(String::as_str).collect::<Vec<_>>()
        );
    }

    #[test]
    fn output_is_clean_text() {
        for language in ["rust", "go"] {
            let c = config(&format!(
                "project_name: payment-service\nstack:\n  language: {language}"
            ));
            for file in generate(&c).unwrap() {
                let content = text(&file);
                assert!(!content.contains('\r'), "{} has CR", file.path);
                assert!(
                    !content.contains("{{") && !content.contains("{%"),
                    "{} has template syntax",
                    file.path
                );
                assert!(
                    content.ends_with('\n'),
                    "{} lacks a final newline",
                    file.path
                );
            }
        }
    }

    #[test]
    fn variables_land_in_the_right_places() {
        let files = generate(&config(
            "project_name: payment-service\nstack:\n  database_name: payments",
        ))
        .unwrap();
        let get = |p: &str| text(files.iter().find(|f| f.path == p).unwrap());
        assert!(get("Cargo.toml").contains("name = \"payment-service\""));
        assert!(get("Cargo.toml").contains("rust-version = \"1.94\""));
        assert!(get("Cargo.lock").contains("name = \"payment-service\""));
        assert!(get("src/main.rs").contains("use payment_service::"));
        assert!(get("tests/items_api.rs").contains("use payment_service::"));
        assert!(get(".env.example").contains("/payments"));
        assert!(get("README.md").starts_with("# payment-service\n"));
    }

    #[test]
    fn go_variables_land_in_the_right_places() {
        let files = generate(&config(
            "project_name: payment-service\nstack:\n  language: go\n  database_name: payments",
        ))
        .unwrap();
        let get = |p: &str| text(files.iter().find(|f| f.path == p).unwrap());
        assert!(get("go.mod").starts_with("module payment-service\n\ngo 1.25.0\n"));
        assert!(get("cmd/server/main.go").contains("\"payment-service/internal/delivery\""));
        assert!(get("tests/architecture_test.go").contains("const module = \"payment-service\""));
        assert!(get(".env.example").contains("/payments"));
        assert!(get("README.md").starts_with("# payment-service\n"));
        assert!(!paths(&files).contains(&"Cargo.toml"));
    }

    #[test]
    fn the_rust_minimal_example_leaves_out_the_id_routes() {
        let get = |files: &[File], p: &str| text(files.iter().find(|f| f.path == p).unwrap());
        let minimal = generate(&config("project_name: a")).unwrap();
        let crud = generate(&config("project_name: a\nexample: crud")).unwrap();
        assert!(!get(&minimal, "src/delivery/router.rs").contains("{id}"));
        assert!(!get(&minimal, "src/delivery/item_handlers.rs").contains("pub async fn delete"));
        assert!(!get(&minimal, "src/domain/repository.rs").contains("async fn replace"));
        assert!(get(&crud, "src/delivery/router.rs").contains("/api/v1/items/{id}"));
        assert!(get(&crud, "src/domain/repository.rs").contains("async fn replace"));
        assert_eq!(paths(&minimal), paths(&crud));
    }

    #[test]
    fn the_go_minimal_example_leaves_out_the_id_routes() {
        let get = |files: &[File], p: &str| text(files.iter().find(|f| f.path == p).unwrap());
        let minimal = generate(&config("project_name: a\nstack:\n  language: go")).unwrap();
        let crud = generate(&config(
            "project_name: a\nexample: crud\nstack:\n  language: go",
        ))
        .unwrap();
        assert!(!get(&minimal, "internal/delivery/router.go").contains("/:id"));
        assert!(!get(&minimal, "internal/domain/repository.go").contains("Replace("));
        assert!(!get(&minimal, "internal/delivery/item_handlers.go").contains("strconv"));
        assert!(get(&crud, "internal/delivery/router.go").contains("/:id"));
        assert!(get(&crud, "internal/domain/repository.go").contains("Replace("));
        assert_eq!(paths(&minimal), paths(&crud));
    }

    #[test]
    fn auth_files_exist_only_with_jwt() {
        let plain = generate(&config("project_name: a\nstack:\n  language: go")).unwrap();
        let jwt = generate(&config(
            "project_name: a\nauth: jwt\nstack:\n  language: go",
        ))
        .unwrap();
        let auth_only = [
            "internal/application/auth_service.go",
            "internal/delivery/auth_middleware.go",
            "internal/infrastructure/security/jwt_tokens.go",
            "migrations/0002_create_users.sql",
            "migrations/0003_create_refresh_tokens.sql",
            "tests/auth_api_test.go",
        ];
        for path in auth_only {
            assert!(!paths(&plain).contains(&path), "{path}");
            assert!(paths(&jwt).contains(&path), "{path}");
        }
        let get = |p: &str| text(jwt.iter().find(|f| f.path == p).unwrap());
        assert!(get("go.mod").contains("github.com/golang-jwt/jwt/v5"));
        assert!(!get("go.mod").contains("golang.org/x/crypto v0.48.0 // indirect"));
        assert!(get(".env.example").contains("\nJWT_SECRET=\n"));
        let go_mod = |files: &[File]| text(files.iter().find(|f| f.path == "go.mod").unwrap());
        assert!(!go_mod(&plain).contains("jwt"));
    }

    #[test]
    fn rust_auth_files_exist_only_with_jwt() {
        let plain = generate(&config("project_name: a")).unwrap();
        let jwt = generate(&config("project_name: a\nauth: jwt")).unwrap();
        let auth_only = [
            "src/application/auth_service.rs",
            "src/delivery/auth_middleware.rs",
            "src/infrastructure/jwt_tokens.rs",
            "migrations/0002_create_users.sql",
            "migrations/0003_create_refresh_tokens.sql",
            "tests/auth_api.rs",
        ];
        for path in auth_only {
            assert!(!paths(&plain).contains(&path), "{path}");
            assert!(paths(&jwt).contains(&path), "{path}");
        }
        let get = |files: &[File], p: &str| text(files.iter().find(|f| f.path == p).unwrap());
        assert!(get(&jwt, "Cargo.toml").contains("bcrypt"));
        assert!(!get(&plain, "Cargo.toml").contains("bcrypt"));
        assert!(get(&jwt, "Cargo.lock").contains("name = \"bcrypt\""));
        assert!(!get(&plain, "Cargo.lock").contains("name = \"bcrypt\""));
        assert!(get(&jwt, ".env.example").contains("\nJWT_SECRET=\n"));
    }

    #[test]
    fn docker_files_follow_the_delivery_choice() {
        let configs = [
            "project_name: a",
            "project_name: a\nstack:\n  language: go",
            "project_name: a\nstack:\n  language: java\n  build_tool: gradle",
        ];
        for yaml in configs {
            let plain = generate(&config(yaml)).unwrap();
            let docker = generate(&config(&format!("{yaml}\ndelivery: [docker]"))).unwrap();
            let both = generate(&config(&format!("{yaml}\ndelivery: [docker, compose]"))).unwrap();
            for path in ["Dockerfile", ".dockerignore", "compose.yaml"] {
                assert!(!paths(&plain).contains(&path), "{yaml}: {path}");
            }
            assert!(paths(&docker).contains(&"Dockerfile"), "{yaml}");
            assert!(paths(&docker).contains(&".dockerignore"), "{yaml}");
            assert!(!paths(&docker).contains(&"compose.yaml"), "{yaml}");
            assert!(paths(&both).contains(&"compose.yaml"), "{yaml}");
            let env =
                |files: &[File]| text(files.iter().find(|f| f.path == ".env.example").unwrap());
            assert!(!env(&plain).contains("POSTGRES_PASSWORD"));
            assert!(!env(&docker).contains("POSTGRES_PASSWORD"));
            assert!(env(&both).contains("\nPOSTGRES_PASSWORD=postgres\n"));
        }
    }

    #[test]
    fn docker_image_follows_the_chosen_version() {
        let dockerfile = |yaml: &str| {
            let files = generate(&config(&format!("{yaml}\ndelivery: [docker]"))).unwrap();
            text(files.iter().find(|f| f.path == "Dockerfile").unwrap())
        };
        assert!(dockerfile("project_name: a").starts_with("FROM rust:1-trixie AS build\n"));
        let pinned = dockerfile("project_name: a\nstack:\n  language_version: \"1.94\"");
        assert!(pinned.starts_with("FROM rust:1.94-trixie AS build\n"));
        let go =
            dockerfile("project_name: a\nstack:\n  language: go\n  language_version: \"1.25\"");
        assert!(go.starts_with("FROM golang:1.25-trixie AS build\n"));
        let java = dockerfile("project_name: a\nstack:\n  language: java");
        assert!(java.starts_with("FROM eclipse-temurin:21-jdk AS build\n"));
        assert!(java.contains("FROM eclipse-temurin:21-jre\n"));
    }

    #[test]
    fn compose_asks_for_the_jwt_secret_only_with_jwt() {
        let compose = |yaml: &str| {
            let files = generate(&config(&format!("{yaml}\ndelivery: [docker, compose]"))).unwrap();
            text(files.iter().find(|f| f.path == "compose.yaml").unwrap())
        };
        assert!(!compose("project_name: a").contains("JWT_SECRET"));
        assert!(compose("project_name: a\nauth: jwt").contains("JWT_SECRET: ${JWT_SECRET:?"));
    }

    #[test]
    fn go_version_sets_the_go_directive() {
        let files = generate(&config(
            "project_name: a\nstack:\n  language: go\n  language_version: \"1.26\"",
        ))
        .unwrap();
        let go_mod = files.iter().find(|f| f.path == "go.mod").unwrap();
        assert!(text(go_mod).contains("\ngo 1.26.0\n"));
    }

    #[test]
    fn toolchain_file_only_when_a_version_is_chosen() {
        let latest = generate(&config("project_name: a")).unwrap();
        assert!(!paths(&latest).contains(&"rust-toolchain.toml"));

        let pinned = generate(&config(
            "project_name: a\nstack:\n  language_version: \"1.96\"",
        ))
        .unwrap();
        let file = pinned
            .iter()
            .find(|f| f.path == "rust-toolchain.toml")
            .unwrap();
        assert_eq!(
            text(file),
            "[toolchain]\nchannel = \"1.96\"\ncomponents = [\"rustfmt\", \"clippy\"]\n"
        );
        let cargo = pinned.iter().find(|f| f.path == "Cargo.toml").unwrap();
        assert!(text(cargo).contains("rust-version = \"1.94\""));
    }

    #[test]
    fn manifest_and_files_directory_agree() {
        fn collect(dir: &Dir, out: &mut BTreeSet<String>) {
            for entry in dir.entries() {
                match entry {
                    DirEntry::Dir(d) => collect(d, out),
                    DirEntry::File(f) => {
                        out.insert(f.path().to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        for combo in crate::supported() {
            let manifest = manifest(&TEMPLATES, &combo.template).unwrap();
            let listed: BTreeSet<String> = manifest
                .files
                .iter()
                .map(|f| f.source_path(&combo.template))
                .collect();
            let mut on_disk = BTreeSet::new();
            collect(
                TEMPLATES
                    .get_dir(format!("{}/files", combo.template))
                    .unwrap(),
                &mut on_disk,
            );
            assert_eq!(listed, on_disk, "template {}", combo.template);
        }
    }
}
