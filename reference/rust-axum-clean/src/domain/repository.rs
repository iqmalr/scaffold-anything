use async_trait::async_trait;

use super::error::DomainError;
use super::item::{Item, NewItem};

/// Port: the application layer depends on this trait, infrastructure implements it.
#[async_trait]
pub trait ItemRepository: Send + Sync {
    async fn create(&self, item: NewItem) -> Result<Item, DomainError>;
    async fn list(&self, limit: i64, offset: i64) -> Result<Vec<Item>, DomainError>;
    async fn get(&self, id: i64) -> Result<Item, DomainError>;
    async fn replace(&self, id: i64, item: NewItem) -> Result<Item, DomainError>;
    async fn delete(&self, id: i64) -> Result<(), DomainError>;
}

/// Port: reports whether the backing store is reachable.
#[async_trait]
pub trait Readiness: Send + Sync {
    async fn check(&self) -> Result<(), DomainError>;
}
