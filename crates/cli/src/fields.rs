use std::{fs, path::PathBuf};

use clap::Args;
use sany_core::RawConfig;

use crate::failure::Failure;

#[derive(Args, Debug, Default)]
pub struct Fields {
    pub name: Option<String>,
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,
    #[arg(long, value_name = "V")]
    pub project_type: Option<String>,
    #[arg(long, value_name = "V")]
    pub architecture: Option<String>,
    #[arg(long, value_name = "V")]
    pub system_style: Option<String>,
    #[arg(long, value_name = "V,V", value_delimiter = ',')]
    pub communication: Option<Vec<String>>,
    #[arg(long, value_name = "V")]
    pub language: Option<String>,
    #[arg(long, value_name = "V")]
    pub language_version: Option<String>,
    #[arg(long, value_name = "V")]
    pub framework: Option<String>,
    #[arg(long, value_name = "V")]
    pub database: Option<String>,
    #[arg(long, value_name = "V")]
    pub database_name: Option<String>,
    #[arg(long, value_name = "V")]
    pub data_access: Option<String>,
    #[arg(long, value_name = "V")]
    pub build_tool: Option<String>,
    #[arg(long, value_name = "V")]
    pub group_id: Option<String>,
    #[arg(long, value_name = "V")]
    pub example: Option<String>,
    #[arg(long, value_name = "V")]
    pub auth: Option<String>,
    #[arg(long, value_name = "V,V", value_delimiter = ',')]
    pub delivery: Option<Vec<String>>,
}

impl Fields {
    pub fn into_raw(self: Box<Self>) -> Result<RawConfig, Failure> {
        let mut raw = match &self.config {
            Some(path) => {
                let text = fs::read_to_string(path)
                    .map_err(|e| Failure::Io(format!("cannot read {}: {e}", path.display())))?;
                sany_core::parse(&text).map_err(Failure::Invalid)?
            }
            None => RawConfig::default(),
        };
        let scalars = [
            ("project_name", self.name),
            ("project_type", self.project_type),
            ("architecture", self.architecture),
            ("system_style", self.system_style),
            ("stack.language", self.language),
            ("stack.language_version", self.language_version),
            ("stack.framework", self.framework),
            ("stack.database", self.database),
            ("stack.database_name", self.database_name),
            ("stack.data_access", self.data_access),
            ("stack.build_tool", self.build_tool),
            ("stack.group_id", self.group_id),
            ("example", self.example),
            ("auth", self.auth),
        ];
        let lists = [
            ("communication", self.communication),
            ("delivery", self.delivery),
        ];
        let flags = scalars
            .into_iter()
            .filter_map(|(field, value)| Some((field, vec![value?])))
            .chain(lists.into_iter().filter_map(|(field, values)| {
                let values = values?.into_iter().filter(|v| !v.is_empty()).collect();
                Some((field, values))
            }));
        for (field, values) in flags {
            raw.set(field, values)
                .expect("every flag maps to a known field with a fitting arity");
        }
        Ok(raw)
    }
}
