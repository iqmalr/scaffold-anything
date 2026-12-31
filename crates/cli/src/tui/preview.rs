use sany_core::{Config, File, Issue, RawConfig};
use sany_write::with_manifest;

use crate::wizard;

#[derive(Debug, Clone)]
pub struct Ready {
    pub config: Config,
    pub files: Vec<File>,
    pub command: String,
}

#[derive(Debug, Clone, Default)]
pub struct Preview {
    pub ready: Option<Ready>,
    pub issues: Vec<Issue>,
    pub error: Option<String>,
    pub stale: bool,
}

impl Preview {
    pub fn build(raw: &RawConfig, previous: Option<Ready>) -> Preview {
        let failed = |issues: Vec<Issue>, error: Option<String>, previous: Option<Ready>| Preview {
            stale: previous.is_some(),
            ready: previous,
            issues,
            error,
        };
        let config = match sany_core::resolve(raw.clone()) {
            Ok(config) => config,
            Err(issues) => return failed(issues, None, previous),
        };
        let files = sany_core::generate(&config)
            .map_err(|e| e.to_string())
            .and_then(|files| with_manifest(&config, files).map_err(|e| e.to_string()));
        match files {
            Ok(files) => Preview {
                ready: Some(Ready {
                    command: wizard::command(&config),
                    config,
                    files,
                }),
                issues: Vec::new(),
                error: None,
                stale: false,
            },
            Err(message) => failed(Vec::new(), Some(message), previous),
        }
    }
}
