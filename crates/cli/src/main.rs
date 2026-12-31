mod failure;
mod fields;
#[cfg(feature = "tui")]
mod tui;
mod wizard;

use std::{path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};
use sany_core::{Config, File, Values};
use sany_write::{with_manifest, write_project};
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
    #[cfg(feature = "tui")]
    Tui {
        #[command(flatten)]
        fields: Box<Fields>,
        #[arg(long, value_name = "PATH", default_value = ".")]
        dir: PathBuf,
    },
    List,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::List => {
            list();
            ExitCode::SUCCESS
        }
        #[cfg(feature = "tui")]
        Command::Tui { fields, dir } => report(
            tui::run(fields, dir).map(|summary| (summary, Vec::new())),
            false,
        ),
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
            let outcome = raw.and_then(plan).and_then(|(config, files)| {
                let files = with_manifest(&config, files).map_err(io_failure)?;
                if dry_run {
                    let listing: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
                    return Ok((listing.join("\n"), files));
                }
                let target = dir.join(&config.project_name);
                write_project(&target, &files).map_err(io_failure)?;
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

fn io_failure(error: sany_write::WriteError) -> Failure {
    Failure::Io(error.to_string())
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
