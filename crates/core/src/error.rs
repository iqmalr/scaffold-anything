#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{field}: {message}")]
    Field { field: String, message: String },
    #[error("template `{template}`: {message}")]
    Template { template: String, message: String },
}

impl Error {
    pub(crate) fn field(field: &str, message: impl Into<String>) -> Self {
        Self::Field {
            field: field.into(),
            message: message.into(),
        }
    }

    pub(crate) fn template(template: &str, message: impl Into<String>) -> Self {
        Self::Template {
            template: template.into(),
            message: message.into(),
        }
    }
}
