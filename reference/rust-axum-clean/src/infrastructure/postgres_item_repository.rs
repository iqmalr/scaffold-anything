use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::error::DomainError;
use crate::domain::item::{Item, NewItem};
use crate::domain::repository::{ItemRepository, Readiness};

pub struct PostgresItemRepository {
    pool: PgPool,
}

impl PostgresItemRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    id: i64,
    name: String,
    description: Option<String>,
}

impl From<ItemRow> for Item {
    fn from(row: ItemRow) -> Self {
        Item {
            id: row.id,
            name: row.name,
            description: row.description,
        }
    }
}

// Database error text goes to the log only; callers get a generic internal error.
fn internal(e: sqlx::Error) -> DomainError {
    DomainError::Internal(e.to_string())
}

#[async_trait]
impl ItemRepository for PostgresItemRepository {
    async fn create(&self, item: NewItem) -> Result<Item, DomainError> {
        sqlx::query_as::<_, ItemRow>(
            "INSERT INTO items (name, description) VALUES ($1, $2) RETURNING id, name, description",
        )
        .bind(item.name)
        .bind(item.description)
        .fetch_one(&self.pool)
        .await
        .map(Into::into)
        .map_err(internal)
    }

    async fn list(&self, limit: i64, offset: i64) -> Result<Vec<Item>, DomainError> {
        sqlx::query_as::<_, ItemRow>(
            "SELECT id, name, description FROM items ORDER BY id LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(internal)
    }

    async fn get(&self, id: i64) -> Result<Item, DomainError> {
        sqlx::query_as::<_, ItemRow>("SELECT id, name, description FROM items WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)?
            .map(Into::into)
            .ok_or(DomainError::NotFound)
    }

    async fn replace(&self, id: i64, item: NewItem) -> Result<Item, DomainError> {
        sqlx::query_as::<_, ItemRow>(
            "UPDATE items SET name = $2, description = $3 WHERE id = $1 RETURNING id, name, description",
        )
        .bind(id)
        .bind(item.name)
        .bind(item.description)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?
        .map(Into::into)
        .ok_or(DomainError::NotFound)
    }

    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let result = sqlx::query("DELETE FROM items WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        if result.rows_affected() == 0 {
            Err(DomainError::NotFound)
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl Readiness for PostgresItemRepository {
    async fn check(&self) -> Result<(), DomainError> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(internal)
    }
}
