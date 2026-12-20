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
    pub content: String,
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
    pub when: Option<String>,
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
        language_version => &config.stack.language_version,
        language_min_version => &manifest.language_min_version,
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
        if !is_safe_path(&entry.path) {
            return Err(Error::template(
                template,
                format!("unsafe output path `{}`", entry.path),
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
        let source_path = format!("{template}/files/{}.j2", entry.path);
        let source = dir
            .get_file(&source_path)
            .and_then(|f| f.contents_utf8())
            .ok_or_else(|| {
                Error::template(template, format!("{source_path} is missing or not UTF-8"))
            })?;
        let source = source.replace("\r\n", "\n");
        let content = env
            .render_named_str(&source_path, &source, &vars)
            .map_err(|e| Error::template(template, format!("{source_path}: {e}")))?;
        files.push(File {
            path: entry.path.clone(),
            content,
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
                assert!(!file.content.contains('\r'), "{} has CR", file.path);
                assert!(
                    !file.content.contains("{{") && !file.content.contains("{%"),
                    "{} has template syntax",
                    file.path
                );
                assert!(
                    file.content.ends_with('\n'),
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
        let get = |p: &str| files.iter().find(|f| f.path == p).unwrap().content.clone();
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
        let get = |p: &str| files.iter().find(|f| f.path == p).unwrap().content.clone();
        assert!(get("go.mod").starts_with("module payment-service\n\ngo 1.25.0\n"));
        assert!(get("cmd/server/main.go").contains("\"payment-service/internal/delivery\""));
        assert!(get("tests/architecture_test.go").contains("const module = \"payment-service\""));
        assert!(get(".env.example").contains("/payments"));
        assert!(get("README.md").starts_with("# payment-service\n"));
        assert!(!paths(&files).contains(&"Cargo.toml"));
    }

    #[test]
    fn the_rust_minimal_example_leaves_out_the_id_routes() {
        let get =
            |files: &[File], p: &str| files.iter().find(|f| f.path == p).unwrap().content.clone();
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
        let get =
            |files: &[File], p: &str| files.iter().find(|f| f.path == p).unwrap().content.clone();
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
        let jwt = generate(&config("project_name: a\nauth: jwt")).unwrap();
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
        let get = |p: &str| jwt.iter().find(|f| f.path == p).unwrap().content.clone();
        assert!(get("go.mod").contains("github.com/golang-jwt/jwt/v5"));
        assert!(!get("go.mod").contains("golang.org/x/crypto v0.48.0 // indirect"));
        assert!(get(".env.example").contains("\nJWT_SECRET=\n"));
        let go_mod = |files: &[File]| {
            files
                .iter()
                .find(|f| f.path == "go.mod")
                .unwrap()
                .content
                .clone()
        };
        assert!(!go_mod(&plain).contains("jwt"));
    }

    #[test]
    fn go_version_sets_the_go_directive() {
        let files = generate(&config(
            "project_name: a\nstack:\n  language: go\n  language_version: \"1.26\"",
        ))
        .unwrap();
        let go_mod = files.iter().find(|f| f.path == "go.mod").unwrap();
        assert!(go_mod.content.contains("\ngo 1.26.0\n"));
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
            file.content,
            "[toolchain]\nchannel = \"1.96\"\ncomponents = [\"rustfmt\", \"clippy\"]\n"
        );
        let cargo = pinned.iter().find(|f| f.path == "Cargo.toml").unwrap();
        assert!(cargo.content.contains("rust-version = \"1.94\""));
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
                .map(|f| format!("{}/files/{}.j2", combo.template, f.path))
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
