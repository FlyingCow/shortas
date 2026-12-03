//! Applies an owner's entitlements to what they already have: suspends what
//! exceeds them and restores what fits again.

use std::sync::Arc;

use tracing::info;
use uuid::Uuid;

use super::{CoverageSignal, EntitlementService};
use crate::domain::entities::Result;
use crate::domain::traits::{PlanRepository, SuspendableKind, SuspensionChanges};

pub struct PlanEnforcementService {
    plans: Arc<dyn PlanRepository>,
    entitlements: Arc<EntitlementService>,
    coverage: CoverageSignal,
}

impl PlanEnforcementService {
    pub fn new(plans: Arc<dyn PlanRepository>, entitlements: Arc<EntitlementService>, coverage: CoverageSignal) -> Self {
        Self { plans, entitlements, coverage }
    }

    /// The only place suspensions are set or cleared. Safe to repeat.
    pub async fn reconcile(&self, owner_id: &str) -> Result<SuspensionChanges> {
        let entitlements = self.entitlements.resolve(owner_id).await?;
        let changes = self.plans.apply_suspensions(owner_id, &entitlements).await?;
        if !changes.conversions.is_empty() {
            self.coverage.notify();
        }
        if !changes.is_empty() {
            info!(
                owner_id,
                domains = changes.domains.len(),
                workspaces = changes.workspaces.len(),
                memberships = changes.memberships.len(),
                conversions = changes.conversions.len(),
                routes = changes.routes.len(),
                "Applied plan suspensions"
            );
        }
        Ok(changes)
    }

    /// Owner chooses which resource stays active, then the swap takes effect.
    pub async fn swap(&self, owner_id: &str, kind: SuspendableKind, suspended_id: Uuid, active_id: Uuid) -> Result<()> {
        self.plans.swap(owner_id, kind, suspended_id, active_id).await?;
        self.reconcile(owner_id).await.map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{EntitlementKey, EntitlementValue, Plan};
    use crate::domain::traits::{MockPlanRepository, MockWorkspaceRepository, UserPlan};
    use chrono::Utc;

    #[tokio::test]
    async fn reconcile_applies_the_owners_resolved_entitlements() {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| {
            Ok(Some(UserPlan {
                plan: Plan {
                    id: Uuid::nil(),
                    key: "free".into(),
                    name: "Free".into(),
                    price: None,
                    is_default: true,
                    entitlements: [(EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(1)))].into(),
                    created_at: Utc::now(),
                    updated_at: Utc::now(),
                },
                grants: vec![],
            }))
        });
        plans
            .expect_apply_suspensions()
            .withf(|owner, e| owner == "o" && e.limit(EntitlementKey::CustomDomains) == Some(1))
            .returning(|_, _| Ok(SuspensionChanges { conversions: vec![Uuid::nil()], ..Default::default() }));
        let plans: Arc<dyn PlanRepository> = Arc::new(plans);
        let entitlements = Arc::new(EntitlementService::new(plans.clone(), Arc::new(MockWorkspaceRepository::new())));
        let svc = PlanEnforcementService::new(plans, entitlements, CoverageSignal::default());
        assert_eq!(svc.reconcile("o").await.unwrap().conversions.len(), 1);
    }
}
