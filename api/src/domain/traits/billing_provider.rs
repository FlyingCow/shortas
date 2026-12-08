//! The billing provider (Polar) as seen by the billing service.

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::entities::Result;

/// A subscription as the provider reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSubscription {
    pub id: String,
    pub status: String,
    pub customer_id: String,
    pub product_id: String,
    pub started_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
}

/// Users are known to the provider by their Shortas user id (the external
/// customer id). Failures are `ExternalServiceError`s.
#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait BillingProvider: Send + Sync {
    /// Start a checkout for `product_id`, tied to the user, with their email
    /// filled in when known. Returns its URL.
    async fn create_checkout(&self, product_id: &str, user_id: &str, email: Option<String>) -> Result<String>;

    /// Open a customer portal session for the user. Returns its URL.
    async fn create_portal_session(&self, user_id: &str) -> Result<String>;

    /// Every subscription the user has had, in any status.
    async fn list_subscriptions(&self, user_id: &str) -> Result<Vec<ProviderSubscription>>;
}
