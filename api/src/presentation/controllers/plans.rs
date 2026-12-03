//! Plans: what the caller's plan allows, and what applies in a workspace.

use std::sync::Arc;

use salvo::prelude::*;
use uuid::Uuid;

use crate::application::services::{CoverageSignal, EntitlementService, PlanEnforcementService};
use crate::domain::entities::{ApiError, Result};
use crate::domain::traits::{PlanRepository, SuspendableKind};
use crate::presentation::middleware::{render_error, render_success, UserExt};

use super::cors_preflight;

/// What the plan endpoints need, injected into the depot beside `AppState`
/// so tests can supply their own.
#[derive(Clone)]
pub struct PlanServices {
    pub entitlements: Arc<EntitlementService>,
    pub plans: Arc<dyn PlanRepository>,
    pub enforcement: Arc<PlanEnforcementService>,
}

impl PlanServices {
    pub fn new(plans: Arc<dyn PlanRepository>, entitlements: Arc<EntitlementService>, coverage: CoverageSignal) -> Self {
        let enforcement = Arc::new(PlanEnforcementService::new(plans.clone(), entitlements.clone(), coverage));
        Self { entitlements, plans, enforcement }
    }
}

/// `user/plan`, `workspaces/{id}/entitlements` and the Owner's swap actions.
pub fn plans_controller() -> Router {
    let swap = |path: &str| Router::with_path(path).options(cors_preflight);
    Router::new()
        .push(Router::with_path("user/plan").get(get_my_plan).options(cors_preflight))
        .push(Router::with_path("workspaces/{id}/entitlements").get(get_workspace_entitlements).options(cors_preflight))
        .push(swap("domains/{id}/swap").post(swap_domain))
        .push(swap("routes/{id}/swap").post(swap_route))
        .push(swap("workspaces/{id}/swap").post(swap_workspace))
        .push(swap("workspaces/{id}/members/{user_id}/swap").post(swap_member))
}

/// `{ "with": <id of the active resource to suspend instead> }`.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SwapDto<T> {
    with: T,
}

async fn swap_body<T: serde::de::DeserializeOwned>(req: &mut Request) -> Result<T> {
    req.parse_json::<SwapDto<T>>()
        .await
        .map(|dto| dto.with)
        .map_err(|e| ApiError::validation(e.to_string()))
}

fn render_swap(res: &mut Response, result: Result<()>) {
    match result {
        Ok(()) => crate::presentation::middleware::render_no_content(res),
        Err(e) => render_error(res, e),
    }
}

/// Make this plan-suspended domain active in place of the domain `with`.
#[endpoint(operation_id = "swap_domain", summary = "Swap a suspended domain with an active one", tags("Plans"))]
pub async fn swap_domain(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let owner = caller(depot)?;
        let suspended = uuid_param(req, "id", "domain")?;
        let active: Uuid = swap_body(req).await?;
        services(depot)?.enforcement.swap(&owner, SuspendableKind::Domain, suspended, active).await
    }
    .await;
    render_swap(res, result);
}

/// Make this plan-suspended route active in place of the route `with`.
/// Only the Owner of the workspaces both routes are in can swap them.
#[endpoint(operation_id = "swap_route", summary = "Swap a suspended route with an active one", tags("Plans"))]
pub async fn swap_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let owner = caller(depot)?;
        let suspended = uuid_param(req, "id", "route")?;
        let active: Uuid = swap_body(req).await?;
        services(depot)?.enforcement.swap(&owner, SuspendableKind::Route, suspended, active).await
    }
    .await;
    render_swap(res, result);
}

/// Make this plan-suspended workspace active in place of the workspace `with`.
#[endpoint(operation_id = "swap_workspace", summary = "Swap a suspended workspace with an active one", tags("Plans"))]
pub async fn swap_workspace(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let owner = caller(depot)?;
        let suspended = uuid_param(req, "id", "workspace")?;
        let active: Uuid = swap_body(req).await?;
        services(depot)?.enforcement.swap(&owner, SuspendableKind::Workspace, suspended, active).await
    }
    .await;
    render_swap(res, result);
}

/// Restore this member's access in place of the member `with` (a user id).
#[endpoint(operation_id = "swap_member", summary = "Swap a suspended member with an active one", tags("Plans"))]
pub async fn swap_member(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let owner = caller(depot)?;
        let workspace = uuid_param(req, "id", "workspace")?;
        let suspended_user = req.param::<String>("user_id").unwrap_or_default();
        let active_user: String = swap_body(req).await?;
        let s = services(depot)?;
        let id = |user: String| async move {
            s.plans
                .membership_id(workspace, &user)
                .await?
                .ok_or_else(|| ApiError::not_found("Member", &user))
        };
        let (suspended, active) = (id(suspended_user).await?, id(active_user).await?);
        s.enforcement.swap(&owner, SuspendableKind::Membership, suspended, active).await
    }
    .await;
    render_swap(res, result);
}

pub(super) fn services(depot: &Depot) -> Result<&PlanServices> {
    depot
        .obtain::<PlanServices>()
        .map_err(|_| ApiError::internal("Plan services not found in depot"))
}

pub(super) fn caller(depot: &Depot) -> Result<String> {
    depot.user_id().map_err(|e| ApiError::unauthorized(e.to_string()))
}

pub(super) fn uuid_param(req: &Request, name: &str, entity: &str) -> Result<Uuid> {
    req.param::<Uuid>(name)
        .ok_or_else(|| ApiError::validation(format!("Invalid {entity} ID")))
}

pub(super) fn respond<T: serde::Serialize + Send>(res: &mut Response, result: Result<T>) {
    match result {
        Ok(body) => render_success(res, body),
        Err(e) => render_error(res, e),
    }
}

/// The caller's plan, entitlements after grants, and usage.
#[endpoint(operation_id = "get_my_plan", summary = "Get my plan", tags("Plans"))]
pub async fn get_my_plan(depot: &mut Depot, res: &mut Response) {
    let result = async {
        let user = caller(depot)?;
        services(depot)?.entitlements.summary(&user).await
    }
    .await;
    respond(res, result);
}

/// The Owner's entitlements, for any member of the workspace.
#[endpoint(operation_id = "get_workspace_entitlements", summary = "Get workspace entitlements", tags("Plans"))]
pub async fn get_workspace_entitlements(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let user = caller(depot)?;
        let workspace = uuid_param(req, "id", "workspace")?;
        services(depot)?.entitlements.workspace_summary(workspace, &user).await
    }
    .await;
    respond(res, result);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::{
        EntitlementKey, EntitlementValue, Plan, ResourceUsage, UserProfile, Workspace,
    };
    use crate::domain::traits::{MockPlanRepository, MockWorkspaceRepository, UserPlan};
    use chrono::Utc;
    use salvo::test::{ResponseExt, TestClient};
    use serde_json::Value;

    /// Injects the caller's profile and the plan services.
    pub(crate) struct Inject {
        pub user: UserProfile,
        pub services: PlanServices,
    }

    #[async_trait]
    impl Handler for Inject {
        async fn handle(&self, req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
            depot.inject(self.user.clone());
            depot.inject(self.services.clone());
            ctrl.call_next(req, depot, res).await;
        }
    }

    pub(crate) fn profile(id: &str, admin: bool) -> UserProfile {
        UserProfile {
            id: id.into(),
            email: Some(format!("{id}@example.test")),
            name: None,
            preferred_username: None,
            email_verified: true,
            roles: if admin { vec!["admin".into()] } else { vec![] },
        }
    }

    pub(crate) fn pro_plan() -> Plan {
        Plan {
            id: Uuid::nil(),
            key: "pro".into(),
            name: "Pro".into(),
            price: None,
            is_default: false,
            entitlements: [
                (EntitlementKey::Conversions, EntitlementValue::Flag(true)),
                (EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(3))),
            ]
            .into_iter()
            .collect(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    pub(crate) fn router(user: UserProfile, plans: MockPlanRepository, workspaces: MockWorkspaceRepository) -> Service {
        let plans: Arc<dyn PlanRepository> = Arc::new(plans);
        let mut clicks = crate::domain::traits::MockClickCounter::new();
        clicks.expect_clicks_between().returning(|_, _, _| Ok(7_200));
        let entitlements =
            Arc::new(EntitlementService::new(plans.clone(), Arc::new(workspaces)).with_clicks(Arc::new(clicks)));
        let services = PlanServices::new(plans, entitlements, CoverageSignal::default());
        Service::new(
            Router::with_path("api/v1")
                .hoop(Inject { user, services })
                .push(plans_controller())
                .push(super::super::plan_admin::plan_admin_controller()),
        )
    }

    fn plans_mock() -> MockPlanRepository {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| Ok(Some(UserPlan { plan: pro_plan(), grants: vec![] })));
        plans.expect_domain_usage().returning(|_| Ok(ResourceUsage { used: 2, suspended: 0 }));
        plans.expect_workspace_usage().returning(|_| Ok(ResourceUsage::default()));
        plans.expect_member_usage().returning(|_| Ok(ResourceUsage { used: 1, suspended: 0 }));
        plans.expect_route_usage().returning(|_| Ok(ResourceUsage { used: 40, suspended: 3 }));
        plans
    }

    #[tokio::test]
    async fn my_plan_shows_entitlements_and_usage() {
        let service = router(profile("u", false), plans_mock(), MockWorkspaceRepository::new());
        let mut res = TestClient::get("http://localhost/api/v1/user/plan").send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["plan"]["key"], "pro");
        assert_eq!(body["entitlements"]["values"]["custom_domains"], 3);
        assert_eq!(body["usage"]["custom_domains"]["used"], 2);
        assert_eq!(body["usage"]["routes"], serde_json::json!({ "used": 40, "suspended": 3 }));
        assert_eq!(body["usage"]["monthly_clicks"]["used"], 7_200);
        assert_eq!(body["clickUsage"]["used"], 7_200);
        let resets: chrono::DateTime<Utc> = body["clickUsage"]["resetsAt"].as_str().unwrap().parse().unwrap();
        assert!(resets > Utc::now() && resets.format("%d %H:%M").to_string() == "01 00:00", "next month, UTC");
    }

    fn router_for(user: &str) -> Service {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_by_id().returning(|id| Ok(Some(Workspace { id, ..Default::default() })));
        workspaces.expect_user_has_access().returning(|_, _| Ok(false));
        workspaces.expect_is_membership_suspended().returning(|_, user| Ok(user == "suspended"));
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        router(profile(user, false), plans_mock(), workspaces)
    }

    #[tokio::test]
    async fn workspace_entitlements_for_members_only() {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_by_id().returning(|id| Ok(Some(Workspace { id, ..Default::default() })));
        workspaces.expect_user_has_access().returning(|_, user| Ok(user == "member"));
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        let ws = Uuid::new_v4();
        let url = format!("http://localhost/api/v1/workspaces/{ws}/entitlements");

        let service = router(profile("member", false), plans_mock(), workspaces);
        let mut res = TestClient::get(&url).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["entitlements"]["values"]["conversions"], true);
        assert_eq!(body["memberUsage"]["used"], 1);
        assert_eq!(body["routeUsage"]["used"], 40, "the Owner's routes");
        assert_eq!(body["clickUsage"]["used"], 7_200, "the Owner's clicks");

        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_by_id().returning(|id| Ok(Some(Workspace { id, ..Default::default() })));
        workspaces.expect_user_has_access().returning(|_, _| Ok(false));
        workspaces.expect_is_membership_suspended().returning(|_, user| Ok(user == "suspended"));
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        let service = router(profile("stranger", false), plans_mock(), workspaces);
        let res = TestClient::get(&url).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));

        // A member the Owner's plan suspended is told why.
        let mut res = TestClient::get(&url).send(&router_for("suspended")).await;
        assert_eq!(res.status_code, Some(StatusCode::PAYMENT_REQUIRED));
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["entitlement"]["key"], "workspace_members");
    }

    #[tokio::test]
    async fn swaps_pass_the_caller_as_owner() {
        use crate::domain::traits::SuspensionChanges;
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let mut plans = plans_mock();
        plans.expect_default_plan().returning(|| Ok(pro_plan()));
        plans
            .expect_swap()
            .withf(move |owner, kind, s, act| owner == "owner" && *kind == SuspendableKind::Domain && *s == a && *act == b)
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        plans.expect_apply_suspensions().returning(|_, _| Ok(SuspensionChanges::default()));
        let service = router(profile("owner", false), plans, MockWorkspaceRepository::new());
        let res = TestClient::post(format!("http://localhost/api/v1/domains/{a}/swap"))
            .json(&serde_json::json!({ "with": b }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
    }

    #[tokio::test]
    async fn route_swap_passes_the_caller_as_owner() {
        use crate::domain::traits::SuspensionChanges;
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let mut plans = plans_mock();
        plans.expect_default_plan().returning(|| Ok(pro_plan()));
        plans
            .expect_swap()
            .withf(move |owner, kind, s, act| owner == "owner" && *kind == SuspendableKind::Route && *s == a && *act == b)
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        plans.expect_apply_suspensions().returning(|_, _| Ok(SuspensionChanges::default()));
        let service = router(profile("owner", false), plans, MockWorkspaceRepository::new());
        let res = TestClient::post(format!("http://localhost/api/v1/routes/{a}/swap"))
            .json(&serde_json::json!({ "with": b }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
    }

    #[tokio::test]
    async fn member_swap_resolves_users_to_memberships() {
        use crate::domain::traits::SuspensionChanges;
        let ws = Uuid::new_v4();
        let ids = [Uuid::new_v4(), Uuid::new_v4()];
        let mut plans = plans_mock();
        plans.expect_membership_id().returning(move |_, user| Ok(match user {
            "late" => Some(ids[0]),
            "early" => Some(ids[1]),
            _ => None,
        }));
        plans
            .expect_swap()
            .withf(move |_, kind, s, a| *kind == SuspendableKind::Membership && *s == ids[0] && *a == ids[1])
            .returning(|_, _, _, _| Ok(()));
        plans.expect_apply_suspensions().returning(|_, _| Ok(SuspensionChanges::default()));
        let service = router(profile("owner", false), plans, MockWorkspaceRepository::new());
        let url = |user: &str| format!("http://localhost/api/v1/workspaces/{ws}/members/{user}/swap");
        let res = TestClient::post(url("late")).json(&serde_json::json!({ "with": "early" })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
        let res = TestClient::post(url("ghost")).json(&serde_json::json!({ "with": "early" })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
    }
}
