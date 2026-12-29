use std::path::Path;

use rmcp::{
    ErrorData, ServerHandler, handler::server::wrapper::Parameters, model::CallToolResult,
    model::ContentBlock, schemars, tool, tool_handler, tool_router,
};
use sany_core::{Issue, RawConfig};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Default)]
pub struct Sany;

impl Sany {
    pub fn new() -> Self {
        Self
    }
}

fn config_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
    generator.subschema_for::<RawConfig>()
}

#[derive(Deserialize, schemars::JsonSchema)]
struct PartialConfig {
    #[schemars(schema_with = "config_schema")]
    config: Option<Value>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct FullConfig {
    #[schemars(schema_with = "config_schema")]
    config: Value,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Generate {
    #[schemars(schema_with = "config_schema")]
    config: Value,
    #[schemars(
        description = "Absolute path of the parent directory. The project goes in <dir>/<project_name>."
    )]
    dir: String,
}

#[tool_router]
impl Sany {
    #[tool(
        description = "List the languages and whether each is supported, planned or default. Pass a partial config to see only the languages that fit earlier choices."
    )]
    async fn list_languages(
        &self,
        Parameters(PartialConfig { config }): Parameters<PartialConfig>,
    ) -> Result<CallToolResult, ErrorData> {
        choices(config, "stack.language")
    }

    #[tool(
        description = "List the frameworks and whether each is supported, planned or default. Pass a partial config with stack.language to see only the frameworks for that language."
    )]
    async fn list_frameworks(
        &self,
        Parameters(PartialConfig { config }): Parameters<PartialConfig>,
    ) -> Result<CallToolResult, ErrorData> {
        choices(config, "stack.framework")
    }

    #[tool(
        description = "Check a configuration and write nothing. Returns ok with the matching combination, or the issues with field, code, message and allowed values."
    )]
    async fn validate_config(
        &self,
        Parameters(FullConfig { config }): Parameters<FullConfig>,
    ) -> Result<CallToolResult, ErrorData> {
        match plan(&config) {
            Ok(plan) => reply(
                json!({ "ok": true, "combination": plan.config.combination }),
                false,
            ),
            Err(failure) => reply(failure.json(), false),
        }
    }

    #[tool(
        description = "Show what a configuration resolves to without writing: the full config with defaults filled in, the template and its version, the combination id and the file paths."
    )]
    async fn get_template(
        &self,
        Parameters(FullConfig { config }): Parameters<FullConfig>,
    ) -> Result<CallToolResult, ErrorData> {
        match plan(&config) {
            Ok(plan) => reply(
                json!({
                    "ok": true,
                    "template": plan.config.template,
                    "template_version": plan.version,
                    "combination": plan.config.combination,
                    "config": plan.config,
                    "files": plan.paths(),
                }),
                false,
            ),
            Err(failure) => reply(failure.json(), false),
        }
    }

    #[tool(
        description = "Generate a project into <dir>/<project_name>. Never overwrites: a non-empty target directory is refused, and a failed write removes what it wrote."
    )]
    async fn generate_project(
        &self,
        Parameters(Generate { config, dir }): Parameters<Generate>,
    ) -> Result<CallToolResult, ErrorData> {
        let dir = Path::new(&dir);
        if !dir.is_absolute() {
            return reply(
                Failure::Io("dir must be an absolute path".into()).json(),
                true,
            );
        }
        let outcome = plan(&config).and_then(|plan| {
            let target = dir.join(&plan.config.project_name);
            sany_write::write_project(&target, &plan.files)
                .map_err(|e| Failure::Io(e.to_string()))?;
            Ok((target, plan))
        });
        match outcome {
            Ok((target, plan)) => reply(
                json!({
                    "ok": true,
                    "path": target.display().to_string(),
                    "combination": plan.config.combination,
                    "files": plan.paths(),
                }),
                false,
            ),
            Err(failure) => reply(failure.json(), true),
        }
    }
}

#[tool_handler(
    name = "sany",
    instructions = "Generates project scaffolds. Call list_languages and list_frameworks to see the choices, validate_config before generate_project, and pass an absolute dir. Planned values are rejected with not_supported_yet. Existing non-empty directories are never overwritten."
)]
impl ServerHandler for Sany {}

enum Failure {
    Invalid(Vec<Issue>),
    Io(String),
}

impl Failure {
    fn json(&self) -> Value {
        let issues = match self {
            Failure::Invalid(list) => json!(list),
            Failure::Io(message) => {
                json!([{ "field": "", "code": "io", "message": message, "allowed": [] }])
            }
        };
        json!({ "ok": false, "issues": issues })
    }
}

struct Plan {
    config: sany_core::Config,
    version: String,
    files: Vec<sany_core::File>,
}

impl Plan {
    fn paths(&self) -> Vec<&str> {
        self.files.iter().map(|f| f.path.as_str()).collect()
    }
}

fn raw(config: &Value) -> Result<RawConfig, Failure> {
    if config.is_null() {
        return Ok(RawConfig::default());
    }
    sany_core::parse(&config.to_string()).map_err(Failure::Invalid)
}

fn plan(config: &Value) -> Result<Plan, Failure> {
    let config = sany_core::resolve(raw(config)?).map_err(Failure::Invalid)?;
    let files = sany_core::generate(&config).map_err(|e| Failure::Io(e.to_string()))?;
    let version =
        sany_core::template_version(&config.template).map_err(|e| Failure::Io(e.to_string()))?;
    let files =
        sany_write::with_manifest(&config, files).map_err(|e| Failure::Io(e.to_string()))?;
    Ok(Plan {
        config,
        version,
        files,
    })
}

fn choices(config: Option<Value>, field: &str) -> Result<CallToolResult, ErrorData> {
    let partial = match raw(&config.unwrap_or(Value::Null)) {
        Ok(partial) => partial,
        Err(failure) => return reply(failure.json(), false),
    };
    match sany_core::options(&partial, field) {
        Ok(options) => reply(json!(options), false),
        Err(error) => reply(Failure::Io(error.to_string()).json(), true),
    }
}

fn reply(value: Value, is_error: bool) -> Result<CallToolResult, ErrorData> {
    let block = ContentBlock::json(value)?;
    Ok(if is_error {
        CallToolResult::error(vec![block])
    } else {
        CallToolResult::success(vec![block])
    })
}
