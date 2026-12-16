use std::sync::Arc;

use crate::domain::error::DomainError;
use crate::domain::item::{Item, NewItem};
use crate::domain::repository::ItemRepository;

pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 100;

#[derive(Clone)]
pub struct ItemService {
    repository: Arc<dyn ItemRepository>,
}

impl ItemService {
    pub fn new(repository: Arc<dyn ItemRepository>) -> Self {
        Self { repository }
    }

    pub async fn create(&self, item: NewItem) -> Result<Item, DomainError> {
        self.repository.create(item.validated()?).await
    }

    pub async fn list(
        &self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<Vec<Item>, DomainError> {
        let limit = limit.unwrap_or(DEFAULT_LIMIT);
        let offset = offset.unwrap_or(0);
        if !(1..=MAX_LIMIT).contains(&limit) || offset < 0 {
            return Err(DomainError::Validation(format!(
                "limit must be 1 to {MAX_LIMIT} and offset must not be negative"
            )));
        }
        self.repository.list(limit, offset).await
    }

    pub async fn get(&self, id: i64) -> Result<Item, DomainError> {
        self.repository.get(id).await
    }

    pub async fn replace(&self, id: i64, item: NewItem) -> Result<Item, DomainError> {
        self.repository.replace(id, item.validated()?).await
    }

    pub async fn delete(&self, id: i64) -> Result<(), DomainError> {
        self.repository.delete(id).await
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    /// In-memory repository for tests that need no database.
    #[derive(Default)]
    pub struct FakeRepository {
        items: Mutex<Vec<Item>>,
        next_id: Mutex<i64>,
    }

    #[async_trait]
    impl ItemRepository for FakeRepository {
        async fn create(&self, item: NewItem) -> Result<Item, DomainError> {
            let mut next = self.next_id.lock().unwrap();
            *next += 1;
            let created = Item {
                id: *next,
                name: item.name,
                description: item.description,
            };
            self.items.lock().unwrap().push(created.clone());
            Ok(created)
        }

        async fn list(&self, limit: i64, offset: i64) -> Result<Vec<Item>, DomainError> {
            let items = self.items.lock().unwrap();
            Ok(items
                .iter()
                .skip(offset as usize)
                .take(limit as usize)
                .cloned()
                .collect())
        }

        async fn get(&self, id: i64) -> Result<Item, DomainError> {
            let items = self.items.lock().unwrap();
            items
                .iter()
                .find(|i| i.id == id)
                .cloned()
                .ok_or(DomainError::NotFound)
        }

        async fn replace(&self, id: i64, item: NewItem) -> Result<Item, DomainError> {
            let mut items = self.items.lock().unwrap();
            let existing = items
                .iter_mut()
                .find(|i| i.id == id)
                .ok_or(DomainError::NotFound)?;
            existing.name = item.name;
            existing.description = item.description;
            Ok(existing.clone())
        }

        async fn delete(&self, id: i64) -> Result<(), DomainError> {
            let mut items = self.items.lock().unwrap();
            let before = items.len();
            items.retain(|i| i.id != id);
            if items.len() == before {
                Err(DomainError::NotFound)
            } else {
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeRepository;
    use super::*;

    fn service() -> ItemService {
        ItemService::new(Arc::new(FakeRepository::default()))
    }

    fn new_item(name: &str) -> NewItem {
        NewItem {
            name: name.into(),
            description: None,
        }
    }

    #[tokio::test]
    async fn create_then_get() {
        let svc = service();
        let created = svc.create(new_item(" pen ")).await.unwrap();
        assert_eq!(created.name, "pen");
        assert_eq!(svc.get(created.id).await.unwrap(), created);
    }

    #[tokio::test]
    async fn create_rejects_invalid_item() {
        assert!(matches!(
            service().create(new_item("")).await,
            Err(DomainError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn get_missing_is_not_found() {
        assert!(matches!(
            service().get(42).await,
            Err(DomainError::NotFound)
        ));
    }

    #[tokio::test]
    async fn list_checks_bounds_and_paginates() {
        let svc = service();
        for n in ["a", "b", "c"] {
            svc.create(new_item(n)).await.unwrap();
        }
        assert_eq!(svc.list(Some(2), Some(1)).await.unwrap().len(), 2);
        assert!(svc.list(Some(0), None).await.is_err());
        assert!(svc.list(Some(MAX_LIMIT + 1), None).await.is_err());
        assert!(svc.list(None, Some(-1)).await.is_err());
    }

    #[tokio::test]
    async fn replace_and_delete() {
        let svc = service();
        let id = svc.create(new_item("a")).await.unwrap().id;
        assert_eq!(svc.replace(id, new_item("b")).await.unwrap().name, "b");
        svc.delete(id).await.unwrap();
        assert!(matches!(svc.delete(id).await, Err(DomainError::NotFound)));
    }
}
