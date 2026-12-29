use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::Error;

pub(crate) const SCALAR_DIMENSIONS: [&str; 10] = [
    "project_type",
    "architecture",
    "system_style",
    "stack.language",
    "stack.framework",
    "stack.build_tool",
    "stack.database",
    "stack.data_access",
    "example",
    "auth",
];
pub(crate) const DEFAULT_GROUP_ID: &str = "com.example";
pub(crate) const LIST_DIMENSIONS: [&str; 2] = ["communication", "delivery"];

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RawConfig {
    #[serde(
        default,
        deserialize_with = "string_or_int",
        skip_serializing_if = "Option::is_none"
    )]
    pub schema_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub architecture: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub communication: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<RawStack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RawStack {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framework: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_access: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
}

fn string_or_int<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum V {
        S(String),
        I(i64),
    }
    Ok(Option::<V>::deserialize(d)?.map(|v| match v {
        V::S(s) => s,
        V::I(i) => i.to_string(),
    }))
}

impl RawConfig {
    pub fn get(&self, field: &str) -> Option<Vec<String>> {
        let one = |v: &Option<String>| v.clone().map(|s| vec![s]);
        let stack = self.stack.as_ref();
        match field {
            "project_name" => one(&self.project_name),
            "project_type" => one(&self.project_type),
            "architecture" => one(&self.architecture),
            "system_style" => one(&self.system_style),
            "example" => one(&self.example),
            "auth" => one(&self.auth),
            "communication" => self.communication.clone(),
            "delivery" => self.delivery.clone(),
            "stack.language" => stack.and_then(|s| one(&s.language)),
            "stack.language_version" => stack.and_then(|s| one(&s.language_version)),
            "stack.framework" => stack.and_then(|s| one(&s.framework)),
            "stack.database" => stack.and_then(|s| one(&s.database)),
            "stack.database_name" => stack.and_then(|s| one(&s.database_name)),
            "stack.data_access" => stack.and_then(|s| one(&s.data_access)),
            "stack.build_tool" => stack.and_then(|s| one(&s.build_tool)),
            "stack.group_id" => stack.and_then(|s| one(&s.group_id)),
            _ => None,
        }
    }

    pub fn set(&mut self, field: &str, values: Vec<String>) -> Result<(), Error> {
        if field == "communication" {
            self.communication = Some(values);
            return Ok(());
        }
        if field == "delivery" {
            self.delivery = Some(values);
            return Ok(());
        }
        let [value] = <[String; 1]>::try_from(values)
            .map_err(|_| Error::field(field, "expects exactly one value"))?;
        let value = Some(value);
        let stack = self.stack.get_or_insert_with(RawStack::default);
        match field {
            "project_name" => self.project_name = value,
            "project_type" => self.project_type = value,
            "architecture" => self.architecture = value,
            "system_style" => self.system_style = value,
            "example" => self.example = value,
            "auth" => self.auth = value,
            "stack.language" => stack.language = value,
            "stack.language_version" => stack.language_version = value,
            "stack.framework" => stack.framework = value,
            "stack.database" => stack.database = value,
            "stack.database_name" => stack.database_name = value,
            "stack.data_access" => stack.data_access = value,
            "stack.build_tool" => stack.build_tool = value,
            "stack.group_id" => stack.group_id = value,
            _ => return Err(Error::field(field, "unknown field")),
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Config {
    pub schema_version: String,
    pub project_name: String,
    pub project_type: String,
    pub architecture: String,
    pub system_style: String,
    pub communication: Vec<String>,
    pub example: String,
    pub auth: String,
    pub stack: Stack,
    pub delivery: Vec<String>,
    #[serde(skip)]
    pub template: String,
    #[serde(skip)]
    pub combination: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stack {
    pub language: String,
    pub language_version: String,
    pub framework: String,
    pub database: String,
    pub database_name: String,
    pub data_access: String,
    pub build_tool: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
}

impl Config {
    pub fn crate_name(&self) -> String {
        self.project_name.replace('-', "_")
    }

    pub fn package_name(&self) -> String {
        let group = self.stack.group_id.as_deref().unwrap_or(DEFAULT_GROUP_ID);
        format!("{group}.{}", self.project_name.replace(['-', '_'], ""))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Required,
    InvalidFormat,
    UnknownField,
    UnknownValue,
    NotSupportedYet,
    UnsupportedCombination,
    BelowMinimum,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Required => "required",
            Code::InvalidFormat => "invalid_format",
            Code::UnknownField => "unknown_field",
            Code::UnknownValue => "unknown_value",
            Code::NotSupportedYet => "not_supported_yet",
            Code::UnsupportedCombination => "unsupported_combination",
            Code::BelowMinimum => "below_minimum",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub field: String,
    pub code: Code,
    pub message: String,
    pub allowed: Vec<String>,
}

impl Issue {
    pub(crate) fn new(field: &str, code: Code, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            code,
            message: message.into(),
            allowed: Vec::new(),
        }
    }

    pub(crate) fn allowed<I, S>(mut self, allowed: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed = allowed.into_iter().map(Into::into).collect();
        self
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let field = if self.field.is_empty() {
            "config"
        } else {
            &self.field
        };
        write!(f, "{field}: {}", self.message)?;
        if !self.allowed.is_empty() {
            write!(f, " (allowed: {})", self.allowed.join(", "))?;
        }
        Ok(())
    }
}
