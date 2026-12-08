//! Paid subscriptions in PostgreSQL.

use async_trait::async_trait;
use sqlx::{postgres::PgRow, PgPool, Row};
use uuid::Uuid;

use super::plan_repo::queue_message;
use crate::domain::entities::{ApiError, OutboxMessage, Result, Subscription, FINAL_SUBSCRIPTION_STATUSES};
use crate::domain::traits::SubscriptionRepository;

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(format!("Database error: {e}"))
}

pub struct PgSubscriptionRepository {
    pool: PgPool,
}

impl PgSubscriptionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map(row: &PgRow) -> Result<Subscription> {
        Ok(Subscription {
            user_id: row.try_get("user_id").map_err(db_err)?,
            customer_id: row.try_get("customer_id").map_err(db_err)?,
            subscription_id: row.try_get("subscription_id").map_err(db_err)?,
            product_id: row.try_get("product_id").map_err(db_err)?,
            status: row.try_get("status").map_err(db_err)?,
            current_period_end: row.try_get("current_period_end").map_err(db_err)?,
            cancel_at_period_end: row.try_get("cancel_at_period_end").map_err(db_err)?,
        })
    }
}

#[async_trait]
impl SubscriptionRepository for PgSubscriptionRepository {
    async fn get(&self, user_id: &str) -> Result<Option<Subscription>> {
        let row = sqlx::query(
            "SELECT user_id, customer_id, subscription_id, product_id, status, current_period_end, \
             cancel_at_period_end FROM subscriptions WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        row.as_ref().map(Self::map).transpose()
    }

    async fn save(&self, s: &Subscription, plan_id: Option<Uuid>) -> Result<bool> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "INSERT INTO subscriptions (user_id, customer_id, subscription_id, product_id, status, \
             current_period_end, cancel_at_period_end, synced_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW()) \
             ON CONFLICT (user_id) DO UPDATE SET customer_id = $2, subscription_id = $3, product_id = $4, \
             status = $5, current_period_end = $6, cancel_at_period_end = $7, synced_at = NOW()",
        )
        .bind(&s.user_id)
        .bind(&s.customer_id)
        .bind(&s.subscription_id)
        .bind(&s.product_id)
        .bind(&s.status)
        .bind(s.current_period_end)
        .bind(s.cancel_at_period_end)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        let mut changed = false;
        if let Some(plan_id) = plan_id {
            // Same write as an admin's plan change, but only when it changes
            // something, so repeated syncs queue no repeat reconciles.
            changed = sqlx::query(
                "UPDATE users SET plan_id = $2, updated_at = NOW() WHERE id = $1 AND plan_id IS DISTINCT FROM $2",
            )
            .bind(&s.user_id)
            .bind(plan_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected()
                > 0;
            if changed {
                queue_message(&mut tx, &OutboxMessage::reconcile_entitlements(&s.user_id)).await?;
            }
        }
        tx.commit().await.map_err(db_err)?;
        Ok(changed)
    }

    async fn due_for_resync(&self) -> Result<Vec<String>> {
        sqlx::query_scalar("SELECT user_id FROM subscriptions WHERE status <> ALL($1) ORDER BY synced_at")
            .bind(&FINAL_SUBSCRIPTION_STATUSES[..])
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use crate::infrastructure::repositories::plan_repo::tests::insert_user;

    fn sub(user_id: &str, status: &str) -> Subscription {
        Subscription {
            user_id: user_id.to_string(),
            customer_id: "cus".into(),
            subscription_id: "sub".into(),
            product_id: "prod".into(),
            status: status.into(),
            current_period_end: Some(chrono::Utc::now()),
            cancel_at_period_end: false,
        }
    }

    async fn plan_id(pool: &PgPool, key: &str) -> Uuid {
        sqlx::query_scalar("SELECT id FROM plans WHERE key = $1").bind(key).fetch_one(pool).await.unwrap()
    }

    async fn reconciles(pool: &PgPool, user: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'ReconcileEntitlements' AND payload LIKE $1",
        )
        .bind(format!("%{user}%"))
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn save_is_idempotent_and_reconciles_only_on_change() {
        let pool = test_pool().await;
        let repo = PgSubscriptionRepository::new(pool.clone());
        let user = insert_user(&pool).await;
        let pro = plan_id(&pool, "pro").await;
        assert!(repo.get(&user).await.unwrap().is_none());

        assert!(repo.save(&sub(&user, "active"), Some(pro)).await.unwrap());
        assert!(!repo.save(&sub(&user, "active"), Some(pro)).await.unwrap(), "same plan: no change");
        assert_eq!(reconciles(&pool, &user).await, 1);

        let mut cancelled = sub(&user, "active");
        cancelled.cancel_at_period_end = true;
        assert!(!repo.save(&cancelled, Some(pro)).await.unwrap());
        let stored = repo.get(&user).await.unwrap().unwrap();
        assert!(stored.cancel_at_period_end, "the row was updated in place");
        let plan: Uuid = sqlx::query_scalar("SELECT plan_id FROM users WHERE id = $1")
            .bind(&user).fetch_one(&pool).await.unwrap();
        assert_eq!(plan, pro);

        assert!(!repo.save(&sub(&user, "active"), None).await.unwrap(), "no plan given: plan untouched");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn due_for_resync_skips_final_statuses() {
        let pool = test_pool().await;
        let repo = PgSubscriptionRepository::new(pool.clone());
        let (active, past_due, canceled, unpaid) =
            (insert_user(&pool).await, insert_user(&pool).await, insert_user(&pool).await, insert_user(&pool).await);
        repo.save(&sub(&active, "active"), None).await.unwrap();
        repo.save(&sub(&past_due, "past_due"), None).await.unwrap();
        repo.save(&sub(&canceled, "canceled"), None).await.unwrap();
        repo.save(&sub(&unpaid, "unpaid"), None).await.unwrap();

        let due = repo.due_for_resync().await.unwrap();
        assert!(due.contains(&active) && due.contains(&past_due));
        assert!(!due.contains(&canceled) && !due.contains(&unpaid));
    }
}
