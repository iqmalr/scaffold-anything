use std::process::ExitCode;

use sany_core::Issue;

pub enum Failure {
    Invalid(Vec<Issue>),
    Io(String),
}

impl Failure {
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Failure::Invalid(_) => ExitCode::from(2),
            Failure::Io(_) => ExitCode::from(1),
        }
    }
}
