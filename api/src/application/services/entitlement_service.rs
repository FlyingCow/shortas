//! Resolves what an owner is entitled to, and checks actions against it.
//!
//! Entitlements follow the owner: a workspace's are its Owner's, and a
//! user-owned resource's are that user's. The acting user's own plan never
//! matters inside someone else's workspace.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;
use uuid::Uuid;

use crate::domain::entities::{
    ApiError, EntitlementKey, Entitlements, Plan, ResourceUsage, Result,
};
use crate::domain::traits::{PlanRepository, WorkspaceRepository};

/// A user's plan as they see it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub plan: Plan,
    pub entitlements: Entitlements,
    /// Usage of the limits that count the user's own resources.
    pub usage: BTreeMap<EntitlementKey, ResourceUsage>,
}

/// The entitlements that apply inside one workspace.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceEntitlements {
    pub workspace_id: Uuid,
    pub entitlements: Entitlements,
    pub suspended: bool,
    pub member_usage: ResourceUsage,
}

pub struct EntitlementService {
    plans: Arc<dyn PlanRepository>,
    workspaces: Arc<dyn WorkspaceRepository>,
}

impl EntitlementService {
    pub fn new(plans: Arc<dyn PlanRepository>, workspaces: Arc<dyn WorkspaceRepository>) -> Self {
        Self { plans, workspaces }
    }

    /// The owner's plan values with their grants applied. A user the
    /// directory has not recorded yet is on the default plan.
    pub async fn resolve(&self, owner_id: &str) -> Result<Entitlements> {
        let (plan, grants) = match self.plans.user_plan(owner_id).await? {
            Some(up) => (up.plan, up.grants),
            None => (self.plans.default_plan().await?, Vec::new()),
        };
        let grants = grants.into_iter().map(|g| (g.key, g.value)).collect();
        Ok(Entitlements::resolve(plan.key, &plan.entitlements, &grants))
    }

    pub async fn owner_of(&self, workspace_id: Uuid) -> Result<String> {
        self.workspaces
            .get_owner_user_id(workspace_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Workspace owner", &workspace_id.to_string()))
    }

    /// The entitlements of the workspace's Owner.
    pub async fn for_workspace(&self, workspace_id: Uuid) -> Result<Entitlements> {
        self.resolve(&self.owner_of(workspace_id).await?).await
    }

    /// Refused with upgrade required unless the flag is on.
    pub fn require_flag(entitlements: &Entitlements, key: EntitlementKey) -> Result<()> {
        if entitlements.enabled(key) {
            Ok(())
        } else {
            Err(ApiError::upgrade_required(key.as_str(), entitlements.value(key).to_json(), None))
        }
    }

    /// Refused with upgrade required unless one more fits beside `usage`.
    pub fn require_room(entitlements: &Entitlements, key: EntitlementKey, usage: ResourceUsage) -> Result<()> {
        if entitlements.allows_one_more(key, usage.used) {
            Ok(())
        } else {
            Err(ApiError::upgrade_required(key.as_str(), entitlements.value(key).to_json(), Some(usage.used)))
        }
    }

    /// Whether the workspace Owner's plan includes `key`.
    pub async fn require_workspace_flag(&self, workspace_id: Uuid, key: EntitlementKey) -> Result<()> {
        Self::require_flag(&self.for_workspace(workspace_id).await?, key)
    }

    /// The owner's limit for `key`; `None` means unlimited.
    pub async fn limit(&self, owner_id: &str, key: EntitlementKey) -> Result<Option<u64>> {
        Ok(self.resolve(owner_id).await?.limit(key))
    }

    /// The workspace Owner's limit for `key`.
    pub async fn workspace_limit(&self, workspace_id: Uuid, key: EntitlementKey) -> Result<Option<u64>> {
        Ok(self.for_workspace(workspace_id).await?.limit(key))
    }

    /// Refused while the workspace is suspended by its Owner's plan.
    pub async fn require_writable(&self, workspace_id: Uuid) -> Result<()> {
        match self.workspaces.get_by_id(workspace_id).await? {
            Some(w) if w.suspended_by_plan => Err(self.workspace_suspended(workspace_id).await),
            _ => Ok(()),
        }
    }

    /// The error for writing to a workspace its Owner's plan suspended.
    pub async fn workspace_suspended(&self, workspace_id: Uuid) -> ApiError {
        self.suspended_error(workspace_id, EntitlementKey::Workspaces, "This workspace is suspended because its Owner's plan allows fewer workspaces").await
    }

    /// The error for a member whose membership the Owner's plan suspended.
    pub async fn membership_suspended(&self, workspace_id: Uuid) -> ApiError {
        self.suspended_error(workspace_id, EntitlementKey::WorkspaceMembers, "Your membership is suspended because the Owner's plan allows fewer members").await
    }

    async fn suspended_error(&self, workspace_id: Uuid, key: EntitlementKey, message: &str) -> ApiError {
        let result = async {
            let owner = self.owner_of(workspace_id).await?;
            let entitlements = self.resolve(&owner).await?;
            let usage = match key {
                EntitlementKey::WorkspaceMembers => self.plans.member_usage(workspace_id).await?,
                _ => self.plans.workspace_usage(&owner).await?,
            };
            let mut err = ApiError::upgrade_required(key.as_str(), entitlements.value(key).to_json(), Some(usage.used));
            err.message = message.into();
            Ok::<_, ApiError>(err)
        }
        .await;
        result.unwrap_or_else(|e| e)
    }

    pub async fn summary(&self, user_id: &str) -> Result<PlanSummary> {
        let plan = match self.plans.user_plan(user_id).await? {
            Some(up) => up.plan,
            None => self.plans.default_plan().await?,
        };
        let usage = BTreeMap::from([
            (EntitlementKey::CustomDomains, self.plans.domain_usage(user_id).await?),
            (EntitlementKey::Workspaces, self.plans.workspace_usage(user_id).await?),
        ]);
        Ok(PlanSummary { plan, entitlements: self.resolve(user_id).await?, usage })
    }

    /// For any member of the workspace; non-members get not found.
    pub async fn workspace_summary(&self, workspace_id: Uuid, user_id: &str) -> Result<WorkspaceEntitlements> {
        let workspace = self.workspaces.get_by_id(workspace_id).await?;
        let is_member = self.workspaces.user_has_access(workspace_id, user_id).await?;
        let Some(workspace) = workspace else {
            return Err(ApiError::not_found("Workspace", &workspace_id.to_string()));
        };
        if !is_member {
            if self.workspaces.is_membership_suspended(workspace_id, user_id).await? {
                return Err(self.membership_suspended(workspace_id).await);
            }
            return Err(ApiError::not_found("Workspace", &workspace_id.to_string()));
        }
        Ok(WorkspaceEntitlements {
            workspace_id,
            entitlements: self.for_workspace(workspace_id).await?,
            suspended: workspace.suspended_by_plan,
            member_usage: self.plans.member_usage(workspace_id).await?,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::{
        EntitlementGrant, EntitlementValue, ErrorCode,
    };
    use crate::domain::traits::{MockPlanRepository, MockWorkspaceRepository, UserPlan};
    use chrono::Utc;

    /// For services under test that never reach a plan.
    pub(crate) fn no_entitlements() -> Arc<EntitlementService> {
        Arc::new(EntitlementService::new(Arc::new(MockPlanRepository::new()), Arc::new(MockWorkspaceRepository::new())))
    }

    fn plan(key: &str, values: &[(EntitlementKey, EntitlementValue)]) -> Plan {
        Plan {
            id: Uuid::new_v4(),
            key: key.into(),
            name: key.into(),
            price: None,
            is_default: key == "free",
            entitlements: values.iter().copied().collect(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn grant(user: &str, key: EntitlementKey, value: EntitlementValue) -> EntitlementGrant {
        EntitlementGrant { user_id: user.into(), key, value, created_by: "admin".into(), created_at: Utc::now() }
    }

    /// "owner" is on pro (conversions, 3 domains), "member" on free (nothing).
    fn plans() -> MockPlanRepository {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|user| {
            Ok(match user {
                "owner" => Some(UserPlan {
                    plan: plan("pro", &[
                        (EntitlementKey::Conversions, EntitlementValue::Flag(true)),
                        (EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(3))),
                    ]),
                    grants: vec![],
                }),
                "granted" => Some(UserPlan {
                    plan: plan("pro", &[(EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(3)))]),
                    grants: vec![grant("granted", EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(10)))],
                }),
                "member" => Some(UserPlan { plan: plan("free", &[]), grants: vec![] }),
                _ => None,
            })
        });
        plans.expect_default_plan().returning(|| Ok(plan("free", &[(EntitlementKey::Workspaces, EntitlementValue::Limit(Some(1)))])));
        plans
    }

    fn service(plans: MockPlanRepository) -> EntitlementService {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        EntitlementService::new(Arc::new(plans), Arc::new(workspaces))
    }

    #[tokio::test]
    async fn grant_overrides_plan() {
        let e = service(plans()).resolve("granted").await.unwrap();
        assert_eq!(e.limit(EntitlementKey::CustomDomains), Some(10));
    }

    #[tokio::test]
    async fn unknown_user_gets_default_plan() {
        let e = service(plans()).resolve("new-user").await.unwrap();
        assert_eq!(e.plan_key, "free");
        assert_eq!(e.limit(EntitlementKey::Workspaces), Some(1));
    }

    #[tokio::test]
    async fn workspace_uses_owner_not_member() {
        // The member's own plan lacks conversions; the Owner's has them.
        let svc = service(plans());
        assert!(!svc.resolve("member").await.unwrap().enabled(EntitlementKey::Conversions));
        svc.require_workspace_flag(Uuid::new_v4(), EntitlementKey::Conversions).await.unwrap();
    }

    #[tokio::test]
    async fn missing_flag_is_upgrade_required() {
        let mut plans = plans();
        plans.checkpoint();
        plans.expect_user_plan().returning(|_| Ok(Some(UserPlan { plan: plan("free", &[]), grants: vec![] })));
        let err = service(plans).require_workspace_flag(Uuid::new_v4(), EntitlementKey::Conversions).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(err.entitlement.unwrap().key, "conversions");
    }

    #[tokio::test]
    async fn limits_come_from_the_workspace_owner() {
        let svc = service(plans());
        assert_eq!(svc.workspace_limit(Uuid::new_v4(), EntitlementKey::CustomDomains).await.unwrap(), Some(3));
        assert_eq!(svc.limit("member", EntitlementKey::CustomDomains).await.unwrap(), Some(0));
    }
}
