use serde::{Deserialize, Serialize};

use super::error::DomainError;

pub const NAME_MAX: usize = 120;
pub const DESCRIPTION_MAX: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
}

/// Fields a client may set. Used for both create and replace.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewItem {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

impl NewItem {
    /// Trims the name and checks length limits.
    pub fn validated(self) -> Result<Self, DomainError> {
        let name = self.name.trim().to_string();
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(DomainError::Validation(format!(
                "name must be 1 to {NAME_MAX} characters"
            )));
        }
        if let Some(d) = &self.description
            && d.chars().count() > DESCRIPTION_MAX
        {
            return Err(DomainError::Validation(format!(
                "description must be at most {DESCRIPTION_MAX} characters"
            )));
        }
        Ok(Self {
            name,
            description: self.description,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_item(name: &str, description: Option<&str>) -> NewItem {
        NewItem {
            name: name.into(),
            description: description.map(Into::into),
        }
    }

    #[test]
    fn trims_name() {
        assert_eq!(new_item("  pen ", None).validated().unwrap().name, "pen");
    }

    #[test]
    fn rejects_blank_name() {
        assert!(new_item("   ", None).validated().is_err());
    }

    #[test]
    fn rejects_long_name() {
        assert!(
            new_item(&"a".repeat(NAME_MAX + 1), None)
                .validated()
                .is_err()
        );
        assert!(new_item(&"a".repeat(NAME_MAX), None).validated().is_ok());
    }

    #[test]
    fn rejects_long_description() {
        let long = "d".repeat(DESCRIPTION_MAX + 1);
        assert!(new_item("pen", Some(&long)).validated().is_err());
    }
}
