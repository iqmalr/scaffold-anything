//! Fails when a layer reaches for something it must not depend on.
//! A text check on `use`-style paths, not a parser: it catches the usual mistake cheaply.

use std::fs;
use std::path::Path;

/// (layer directory, forbidden path fragments)
const RULES: &[(&str, &[&str])] = &[
    (
        "domain",
        &[
            "axum::",
            "sqlx::",
            "tokio::",
            "crate::application",
            "crate::infrastructure",
            "crate::delivery",
        ],
    ),
    (
        "application",
        &[
            "axum::",
            "sqlx::",
            "crate::infrastructure",
            "crate::delivery",
        ],
    ),
    (
        "infrastructure",
        &["axum::", "crate::application", "crate::delivery"],
    ),
    ("delivery", &["sqlx::", "crate::infrastructure"]),
];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn layers_respect_dependency_direction() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();
    for (layer, forbidden) in RULES {
        let mut files = Vec::new();
        rust_files(&src.join(layer), &mut files);
        assert!(!files.is_empty(), "no files found for layer {layer}");
        for file in files {
            for (n, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                for fragment in *forbidden {
                    if line.contains(fragment) {
                        violations.push(format!(
                            "{}:{}: `{layer}` must not use `{fragment}`",
                            file.display(),
                            n + 1
                        ));
                    }
                }
            }
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}
