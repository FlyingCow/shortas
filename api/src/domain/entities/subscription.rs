//! A user's paid subscription, mirrored from the billing provider (Polar).

use chrono::{DateTime, Utc};
use serde::Serialize;

/// The subscription that currently matters for one user, as last synced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Subscription {
    pub user_id: String,
    pub customer_id: String,
    pub subscription_id: String,
    pub product_id: String,
    /// The provider's status as reported (`active`, `past_due`, `canceled`, ...).
    pub status: String,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
}

/// Statuses after which Polar never brings a subscription back.
pub const FINAL_SUBSCRIPTION_STATUSES: [&str; 3] = ["canceled", "unpaid", "incomplete_expired"];
