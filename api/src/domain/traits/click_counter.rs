//! Counts an owner's clicks, for the `monthly_clicks` limit.

use async_trait::async_trait;
use chrono::NaiveDate;

use crate::domain::entities::Result;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait ClickCounter: Send + Sync {
    /// Clicks recorded under `owner_id` from `from` to `to`, both days
    /// included (UTC).
    async fn clicks_between(&self, owner_id: &str, from: NaiveDate, to: NaiveDate) -> Result<u64>;
}
