//! Paid plans through Polar: checkout, customer portal, and Polar's webhook.
//! Mounted only when billing is configured.

use std::sync::Arc;

use salvo::http::StatusCode;
use salvo::prelude::*;
use serde_json::Value;
use tracing::{info, warn};

use crate::application::services::webhook_signature::{WebhookError, WebhookHeaders};
use crate::application::services::{webhook_event_is_relevant, webhook_user, BillingService};
use crate::domain::entities::{ApiError, Result};
use crate::presentation::middleware::auth::UserExt;

use super::cors_preflight;
use super::plans::{caller, respond, services};

/// Authenticated: `billing/checkout` and `billing/portal`.
pub fn billing_controller() -> Router {
    Router::with_path("billing")
        .push(Router::with_path("checkout").post(create_checkout).options(cors_preflight))
        .push(Router::with_path("portal").post(create_portal_session).options(cors_preflight))
}

/// Public, signature-checked: `billing/polar/webhook`.
pub fn billing_webhook_controller() -> Router {
    Router::with_path("billing/polar/webhook").post(polar_webhook)
}

fn billing(depot: &Depot) -> Result<Arc<BillingService>> {
    services(depot)?
        .billing
        .clone()
        .ok_or_else(|| ApiError::not_found("Billing", "billing"))
}

/// `{ "plan": "<plan key>" }`.
#[derive(Debug, serde::Deserialize, salvo::oapi::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckoutRequest {
    pub plan: String,
}

/// Where to send the user.
#[derive(Debug, serde::Serialize, salvo::oapi::ToSchema)]
pub struct RedirectUrl {
    pub url: String,
}

/// Start a Polar checkout for a plan. 409 while a subscription gives access,
/// 422 for a plan that cannot be bought, 502 when Polar fails.
#[endpoint(operation_id = "create_checkout", summary = "Start a checkout for a plan", tags("Billing"))]
pub async fn create_checkout(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let user = caller(depot)?;
        // The sign-in email, so the user doesn't have to type it at Polar.
        let email = depot.user_profile().ok().and_then(|p| p.email.clone()).filter(|e| !e.is_empty());
        let body: CheckoutRequest = req.parse_json().await.map_err(|e| ApiError::validation(e.to_string()))?;
        let url = billing(depot)?.start_checkout(&user, email, &body.plan).await?;
        Ok(RedirectUrl { url })
    }
    .await;
    respond(res, result);
}

/// Open Polar's customer portal. 404 for a user who never subscribed.
#[endpoint(operation_id = "create_portal_session", summary = "Open the billing portal", tags("Billing"))]
pub async fn create_portal_session(depot: &mut Depot, res: &mut Response) {
    let result = async {
        let user = caller(depot)?;
        let url = billing(depot)?.portal(&user).await?;
        Ok(RedirectUrl { url })
    }
    .await;
    respond(res, result);
}

/// Polar's webhook. Only the user the event is about is taken from it; their
/// current state is then read from Polar, so duplicates and reordering are
/// harmless. 401 for a bad signature, 2xx once handled or ignored, and an
/// error status (so Polar retries) when the sync fails.
#[endpoint(operation_id = "polar_webhook", summary = "Polar webhook", tags("Billing"))]
pub async fn polar_webhook(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let billing = match billing(depot) {
        Ok(b) => b,
        Err(e) => return super::plans::respond::<()>(res, Err(e)),
    };
    let header = |name: &str| req.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (id, timestamp, signature) = (header("webhook-id"), header("webhook-timestamp"), header("webhook-signature"));
    let body = match req.payload().await {
        Ok(body) => body.clone(),
        Err(e) => return respond::<()>(res, Err(ApiError::validation(e.to_string()))),
    };

    let headers = WebhookHeaders { id: id.as_deref(), timestamp: timestamp.as_deref(), signature: signature.as_deref() };
    if let Err(e) = billing.verify_webhook(&headers, &body) {
        warn!(webhook_id = ?id, reason = ?e, "rejected Polar webhook");
        let message = match e {
            WebhookError::MissingHeader(h) => format!("Missing {h} header"),
            WebhookError::BadTimestamp | WebhookError::StaleTimestamp => "Bad or stale webhook timestamp".to_string(),
            WebhookError::BadSignature => "Invalid webhook signature".to_string(),
        };
        return respond::<()>(res, Err(ApiError::unauthorized(message)));
    }

    let event: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => return respond::<()>(res, Err(ApiError::validation(format!("Invalid webhook body: {e}")))),
    };
    let event_type = event.get("type").and_then(Value::as_str).unwrap_or_default();
    if !webhook_event_is_relevant(event_type) {
        res.status_code(StatusCode::ACCEPTED);
        return;
    }
    let Some(user) = webhook_user(&event) else {
        warn!(webhook_id = ?id, event_type, "Polar event without an external customer id; ignored");
        res.status_code(StatusCode::ACCEPTED);
        return;
    };
    match billing.sync_user(&user).await {
        Ok(outcome) => {
            info!(webhook_id = ?id, event_type, user_id = %user, ?outcome, "Polar webhook handled");
            res.status_code(StatusCode::ACCEPTED);
        }
        Err(e) => respond::<()>(res, Err(e)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use salvo::test::{ResponseExt, TestClient};
    use serde_json::json;

    use super::*;
    use crate::application::services::webhook_signature::tests::{sign, standard_key, SECRET};
    use crate::application::services::{CoverageSignal, EntitlementService};
    use crate::domain::entities::{Plan, Subscription};
    use crate::domain::traits::{
        MockBillingProvider, MockPlanRepository, MockSubscriptionRepository, MockWorkspaceRepository, PlanRepository,
        ProviderSubscription,
    };
    use crate::presentation::controllers::plans::tests::{profile, Inject};
    use crate::presentation::controllers::PlanServices;

    fn plan(id: u128, key: &str, is_default: bool) -> Plan {
        Plan {
            id: uuid::Uuid::from_u128(id),
            key: key.into(),
            name: key.into(),
            price: None,
            is_default,
            entitlements: Default::default(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    fn plan_repo() -> MockPlanRepository {
        let mut plans = MockPlanRepository::new();
        plans.expect_list().returning(|| Ok(vec![plan(1, "free", true), plan(2, "pro", false)]));
        plans.expect_default_plan().returning(|| Ok(plan(1, "free", true)));
        plans
    }

    fn stored(status: &str) -> Subscription {
        Subscription {
            user_id: "user-1".into(),
            customer_id: "cus".into(),
            subscription_id: "s1".into(),
            product_id: "prod_pro".into(),
            status: status.into(),
            current_period_end: None,
            cancel_at_period_end: false,
        }
    }

    async fn service(provider: MockBillingProvider, subs: MockSubscriptionRepository) -> Service {
        let plans: Arc<dyn PlanRepository> = Arc::new(plan_repo());
        let billing = BillingService::new(
            Arc::new(provider),
            Arc::new(subs),
            plans.clone(),
            BTreeMap::from([("pro".to_string(), "prod_pro".to_string())]),
        )
        .await
        .unwrap()
        .with_webhook_secret(SECRET);
        let entitlements = Arc::new(EntitlementService::new(plans.clone(), Arc::new(MockWorkspaceRepository::new())));
        let services = PlanServices::new(plans, entitlements, CoverageSignal::default()).with_billing(Some(Arc::new(billing)));
        let router = Router::new()
            .hoop(Inject { user: profile("user-1", false), services })
            .push(billing_controller())
            .push(billing_webhook_controller());
        Service::new(router)
    }

    // ── checkout ──

    async fn checkout(svc: &Service, plan: &str) -> (u16, Value) {
        let mut res = TestClient::post("http://localhost/billing/checkout").json(&json!({ "plan": plan })).send(svc).await;
        (res.status_code.unwrap().as_u16(), res.take_json().await.unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn checkout_returns_the_polar_url() {
        let mut provider = MockBillingProvider::new();
        provider
            .expect_create_checkout()
            .withf(|_, user, email| email.as_deref() == Some(&*format!("{user}@example.test")))
            .returning(|_, _, _| Ok("https://polar.test/c".into()));
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_get().returning(|_| Ok(None));
        let (status, body) = checkout(&service(provider, subs).await, "pro").await;
        assert_eq!(status, 200);
        assert_eq!(body["url"], "https://polar.test/c");
    }

    #[tokio::test]
    async fn checkout_conflict_when_subscribed() {
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_get().returning(|_| Ok(Some(stored("active"))));
        assert_eq!(checkout(&service(MockBillingProvider::new(), subs).await, "pro").await.0, 409);
    }

    #[tokio::test]
    async fn checkout_unprocessable_for_a_plan_without_product() {
        assert_eq!(checkout(&service(MockBillingProvider::new(), MockSubscriptionRepository::new()).await, "free").await.0, 422);
    }

    #[tokio::test]
    async fn checkout_bad_gateway_when_polar_fails() {
        let mut provider = MockBillingProvider::new();
        provider.expect_create_checkout().returning(|_, _, _| Err(ApiError::external_service("down")));
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_get().returning(|_| Ok(None));
        assert_eq!(checkout(&service(provider, subs).await, "pro").await.0, 502);
    }

    // ── portal ──

    #[tokio::test]
    async fn portal_url_for_a_subscriber_and_404_otherwise() {
        let mut provider = MockBillingProvider::new();
        provider.expect_create_portal_session().returning(|_| Ok("https://polar.test/portal".into()));
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_get().times(1).returning(|_| Ok(Some(stored("canceled"))));
        subs.expect_get().returning(|_| Ok(None));
        let svc = service(provider, subs).await;
        let mut res = TestClient::post("http://localhost/billing/portal").send(&svc).await;
        assert_eq!(res.status_code.unwrap().as_u16(), 200);
        assert_eq!(res.take_json::<Value>().await.unwrap()["url"], "https://polar.test/portal");
        let res = TestClient::post("http://localhost/billing/portal").send(&svc).await;
        assert_eq!(res.status_code.unwrap().as_u16(), 404);
    }

    // ── webhook ──

    fn active_sub() -> ProviderSubscription {
        ProviderSubscription {
            id: "s1".into(),
            status: "active".into(),
            customer_id: "cus".into(),
            product_id: "prod_pro".into(),
            started_at: None,
            created_at: chrono::Utc::now(),
            current_period_end: None,
            cancel_at_period_end: false,
        }
    }

    async fn deliver(svc: &Service, body: &Value, signature: Option<String>) -> u16 {
        let body = serde_json::to_vec(body).unwrap();
        let ts = chrono::Utc::now().timestamp();
        let signature = signature.unwrap_or_else(|| sign(&standard_key(), "msg_1", ts, &body));
        let res = TestClient::post("http://localhost/billing/polar/webhook")
            .add_header("webhook-id", "msg_1", true)
            .add_header("webhook-timestamp", ts.to_string(), true)
            .add_header("webhook-signature", signature, true)
            .add_header("content-type", "application/json", true)
            .body(body)
            .send(svc)
            .await;
        res.status_code.unwrap().as_u16()
    }

    fn event(kind: &str) -> Value {
        json!({ "type": kind, "timestamp": "2026-12-07T00:00:00Z", "data": { "id": "s1", "customer": { "external_id": "user-1" } } })
    }

    #[tokio::test]
    async fn webhook_syncs_the_user_of_a_subscription_event() {
        let saved = Arc::new(Mutex::new(Vec::new()));
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().withf(|u| u == "user-1").returning(|_| Ok(vec![active_sub()]));
        let mut subs = MockSubscriptionRepository::new();
        let rec = saved.clone();
        subs.expect_save().returning(move |s, p| {
            rec.lock().unwrap().push((s.clone(), p));
            Ok(true)
        });
        let svc = service(provider, subs).await;
        assert_eq!(deliver(&svc, &event("subscription.active"), None).await, 202);
        assert_eq!(saved.lock().unwrap()[0].1, Some(uuid::Uuid::from_u128(2)));
    }

    #[tokio::test]
    async fn webhook_customer_state_changed_uses_its_external_id() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().withf(|u| u == "user-9").times(1).returning(|_| Ok(vec![]));
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_get().returning(|_| Ok(None));
        let svc = service(provider, subs).await;
        let body = json!({ "type": "customer.state_changed", "data": { "external_id": "user-9" } });
        assert_eq!(deliver(&svc, &body, None).await, 202);
    }

    #[tokio::test]
    async fn webhook_rejects_a_bad_signature_without_syncing() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().never();
        let svc = service(provider, MockSubscriptionRepository::new()).await;
        let forged = sign(b"not the secret", "msg_1", chrono::Utc::now().timestamp(), b"{}");
        assert_eq!(deliver(&svc, &event("subscription.active"), Some(forged)).await, 401);
        let res = TestClient::post("http://localhost/billing/polar/webhook").body("{}").send(&svc).await;
        assert_eq!(res.status_code.unwrap().as_u16(), 401, "missing headers");
    }

    #[tokio::test]
    async fn webhook_accepts_and_ignores_other_events() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().never();
        let svc = service(provider, MockSubscriptionRepository::new()).await;
        assert_eq!(deliver(&svc, &json!({ "type": "order.paid", "data": {} }), None).await, 202);
        let anonymous = json!({ "type": "subscription.updated", "data": { "customer": { "external_id": null } } });
        assert_eq!(deliver(&svc, &anonymous, None).await, 202);
    }

    #[tokio::test]
    async fn webhook_fails_so_polar_retries_when_the_sync_fails() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().returning(|_| Err(ApiError::external_service("down")));
        let svc = service(provider, MockSubscriptionRepository::new()).await;
        let status = deliver(&svc, &event("subscription.revoked"), None).await;
        assert!(status >= 500, "{status}");
    }
}
