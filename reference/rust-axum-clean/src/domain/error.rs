#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("{0}")]
    Validation(String),
    #[error("item not found")]
    NotFound,
    /// A failure in a dependency (database, network). Details are for logs only.
    #[error("internal error: {0}")]
    Internal(String),
}
