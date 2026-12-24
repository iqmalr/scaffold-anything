mod failure;
mod fields;
mod wizard;

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use sany_core::{Config, File, Values};
use serde_json::json;

use failure::Failure;
use fields::Fields;

#[derive(Parser)]
#[command(name = "sany", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Validate {
        #[command(flatten)]
        fields: Box<Fields>,
        #[arg(long)]
        json: bool,
    },
    Create {
        #[command(flatten)]
        fields: Box<Fields>,
        #[arg(long, value_name = "PATH", default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    List,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::List => {
            list();
            ExitCode::SUCCESS
        }
        Command::Validate { fields, json } => {
            let outcome = fields
                .into_raw()
                .and_then(plan)
                .map(|(_, files)| ("ok".to_string(), files));
            report(outcome, json)
        }
        Command::Create {
            fields,
            dir,
            yes,
            dry_run,
            json,
        } => {
            let ask = !yes && !json && wizard::available();
            let raw = fields
                .into_raw()
                .and_then(|raw| if ask { wizard::run(raw) } else { Ok(Some(raw)) });
            let raw = match raw {
                Ok(Some(raw)) => Ok(raw),
                Ok(None) => {
                    eprintln!("nothing written");
                    return ExitCode::SUCCESS;
                }
                Err(failure) => Err(failure),
            };
            let outcome = raw.and_then(plan).and_then(|(config, mut files)| {
                files.push(manifest_file(&config)?);
                files.sort_by(|a, b| a.path.cmp(&b.path));
                if dry_run {
                    let listing: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
                    return Ok((listing.join("\n"), files));
                }
                let target = dir.join(&config.project_name);
                write_project(&target, &files)?;
                let summary = format!("created {} files in {}", files.len(), target.display());
                Ok((summary, files))
            });
            report(outcome, json)
        }
    }
}

fn plan(raw: sany_core::RawConfig) -> Result<(Config, Vec<File>), Failure> {
    let config = sany_core::resolve(raw).map_err(Failure::Invalid)?;
    let files = sany_core::generate(&config).map_err(|e| Failure::Io(e.to_string()))?;
    Ok((config, files))
}

fn report(outcome: Result<(String, Vec<File>), Failure>, as_json: bool) -> ExitCode {
    match outcome {
        Ok((summary, files)) => {
            let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
            if as_json {
                println!("{}", json!({ "ok": true, "files": paths }));
            } else {
                println!("{summary}");
            }
            ExitCode::SUCCESS
        }
        Err(failure) => {
            if as_json {
                println!("{}", json!({ "ok": false, "issues": issues(&failure) }));
            } else {
                match &failure {
                    Failure::Invalid(list) => list.iter().for_each(|i| eprintln!("{i}")),
                    Failure::Io(message) => eprintln!("{message}"),
                }
            }
            failure.exit_code()
        }
    }
}

fn manifest_file(config: &Config) -> Result<File, Failure> {
    let version =
        sany_core::template_version(&config.template).map_err(|e| Failure::Io(e.to_string()))?;
    let body = serde_norway::to_string(config).map_err(|e| Failure::Io(e.to_string()))?;
    Ok(File {
        path: "sany.yaml".to_string(),
        content: format!("# template: {}@{version}\n{body}", config.template).into_bytes(),
        executable: false,
    })
}

fn write_project(target: &Path, files: &[File]) -> Result<(), Failure> {
    let existed = target.exists();
    if existed && !is_empty_dir(target) {
        return Err(Failure::Io(format!(
            "{} exists and is not an empty directory",
            target.display()
        )));
    }
    write_files(target, files).map_err(|e| {
        let _ = fs::remove_dir_all(target);
        if existed {
            let _ = fs::create_dir(target);
        }
        Failure::Io(format!("cannot write {}: {e}", target.display()))
    })
}

fn is_empty_dir(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

fn write_files(target: &Path, files: &[File]) -> io::Result<()> {
    for file in files {
        let relative = Path::new(&file.path);
        if !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(io::Error::other(format!("unsafe path {}", file.path)));
        }
        let path = target.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, &file.content)?;
        if file.executable {
            make_executable(&path)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)?.permissions();
    let mode = permissions.mode();
    permissions.set_mode(mode | (mode & 0o444) >> 2);
    fs::set_permissions(path, permissions)
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> io::Result<()> {
    Ok(())
}

fn issues(failure: &Failure) -> serde_json::Value {
    match failure {
        Failure::Invalid(list) => json!(list),
        Failure::Io(message) => {
            json!([{ "field": "", "code": "io", "message": message, "allowed": [] }])
        }
    }
}

fn list() {
    for combination in sany_core::supported() {
        let values: Vec<String> = combination
            .values
            .iter()
            .map(|(field, value)| match value {
                Values::One(v) => format!("{field}={v}"),
                Values::Many(v) => format!("{field}={}", v.join(",")),
            })
            .collect();
        println!("{}\t{}", combination.id, values.join(" "));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn only_executable_files_get_the_executable_bit() {
        let dir = std::env::temp_dir().join(format!("sany-exec-{}", std::process::id()));
        let files = [("run.sh", true), ("plain.txt", false)].map(|(path, executable)| File {
            path: path.to_string(),
            content: b"x".to_vec(),
            executable,
        });
        write_files(&dir, &files).unwrap();
        let mode = |p: &str| fs::metadata(dir.join(p)).unwrap().permissions().mode();
        assert_ne!(mode("run.sh") & 0o100, 0);
        assert_eq!(mode("plain.txt") & 0o111, 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failed_write_removes_only_what_the_run_wrote() {
        let dir = std::env::temp_dir().join(format!("sany-cleanup-{}", std::process::id()));
        let files = ["a", "a/b"].map(|path| File {
            path: path.to_string(),
            content: b"x".to_vec(),
            executable: false,
        });
        let fresh = dir.join("parent/fresh");
        assert!(write_project(&fresh, &files).is_err());
        assert!(!fresh.exists());
        assert!(dir.join("parent").is_dir());
        let empty = dir.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(write_project(&empty, &files).is_err());
        assert!(is_empty_dir(&empty));
        fs::remove_dir_all(&dir).unwrap();
    }
}
