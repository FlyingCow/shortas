//! Paid subscription repository trait.

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::entities::{Result, Subscription};

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait SubscriptionRepository: Send + Sync {
    /// The user's stored subscription, if they ever started one.
    async fn get(&self, user_id: &str) -> Result<Option<Subscription>>;

    /// In one transaction: store `subscription` as the user's current one and,
    /// when `plan_id` is given and differs from the user's plan, move the user
    /// to it and queue a reconcile. Returns whether the plan changed.
    async fn save(&self, subscription: &Subscription, plan_id: Option<Uuid>) -> Result<bool>;

    /// Users whose subscription is not in a final state, for the re-sync.
    async fn due_for_resync(&self) -> Result<Vec<String>>;
}
