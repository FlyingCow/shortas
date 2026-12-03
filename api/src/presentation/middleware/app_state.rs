//! Application state and middleware for dependency injection.

use async_trait::async_trait;
use salvo::prelude::*;
use sqlx::PgPool;
use std::sync::Arc;

use crate::application::services::{
    ConversionService, ConversionStatsService, CoverageSignal, CoverageSync, EntitlementService,
    PlanEnforcementService, RouteService,
};
use crate::domain::traits::{
    CertificateRepository, ConversionRepository, DomainRepository, InvitationRepository, NotificationRepository,
    OutboxRepository, PlanRepository, RouteRepository, UserRepository, WorkspaceRepository,
};
use crate::infrastructure::{
    email::{build_email_sender, EmailSender},
    http_clients::{ClickAggregatorClient, ClickRouterClient, DomainVerifierClient, RouteVerifierClient},
    repositories::{
        PgCertificateRepository, PgConversionRepository, PgDomainRepository, PgInvitationRepository,
        PgNotificationRepository, PgOutboxRepository, PgPlanRepository, PgRouteRepository,
        PgUserRepository, PgWorkspaceRepository,
    },
    search::ElasticsearchService,
    storage::MinioService,
};
use crate::presentation::controllers::PlanServices;
use crate::settings::Settings;

/// Application state containing all services and repositories.
#[derive(Clone)]
pub struct AppState {
    pub route_repo: Arc<dyn RouteRepository>,
    pub domain_repo: Arc<dyn DomainRepository>,
    pub workspace_repo: Arc<dyn WorkspaceRepository>,
    pub certificate_repo: Arc<dyn CertificateRepository>,
    pub outbox_repo: Arc<dyn OutboxRepository>,
    pub user_repo: Arc<dyn UserRepository>,
    pub invitation_repo: Arc<dyn InvitationRepository>,
    pub notification_repo: Arc<dyn NotificationRepository>,
    pub email_sender: Arc<dyn EmailSender>,
    pub route_service: Arc<RouteService>,
    pub conversion_repo: Arc<dyn ConversionRepository>,
    pub conversion_service: Arc<ConversionService>,
    pub conversion_stats_service: Arc<ConversionStatsService>,
    /// Sends conversion coverage to the router; `main` runs it.
    pub coverage_sync: Arc<CoverageSync>,
    /// Wakes `coverage_sync` after a write that may change coverage.
    pub coverage_signal: CoverageSignal,
    pub plan_repo: Arc<dyn PlanRepository>,
    pub entitlement_service: Arc<EntitlementService>,
    /// Sets and clears plan suspensions.
    pub plan_enforcement: Arc<PlanEnforcementService>,
    pub click_router: Arc<ClickRouterClient>,
    pub route_verifier: Arc<RouteVerifierClient>,
    pub domain_verifier: Arc<DomainVerifierClient>,
    pub click_aggregator: Arc<ClickAggregatorClient>,
    pub search_service: Arc<ElasticsearchService>,
    pub storage_service: Arc<MinioService>,
    pub settings: Settings,
}

impl AppState {
    /// Create a new application state with all dependencies.
    pub async fn new(settings: Settings, pool: PgPool) -> anyhow::Result<Self> {
        // Create repositories
        let route_repo: Arc<dyn RouteRepository> = Arc::new(PgRouteRepository::new(pool.clone()));
        let domain_repo: Arc<dyn DomainRepository> = Arc::new(PgDomainRepository::new(pool.clone()));
        let workspace_repo: Arc<dyn WorkspaceRepository> =
            Arc::new(PgWorkspaceRepository::new(pool.clone()));
        let certificate_repo: Arc<dyn CertificateRepository> =
            Arc::new(PgCertificateRepository::new(pool.clone()));
        let outbox_repo: Arc<dyn OutboxRepository> = Arc::new(PgOutboxRepository::new(pool.clone()));
        let user_repo: Arc<dyn UserRepository> = Arc::new(PgUserRepository::new(pool.clone()));
        let invitation_repo: Arc<dyn InvitationRepository> =
            Arc::new(PgInvitationRepository::new(pool.clone()));
        let notification_repo: Arc<dyn NotificationRepository> =
            Arc::new(PgNotificationRepository::new(pool.clone()));

        let plan_repo: Arc<dyn PlanRepository> = Arc::new(PgPlanRepository::new(pool.clone()));

        let email_sender = build_email_sender(&settings.email).await?;

        // Create HTTP clients
        let click_router = Arc::new(ClickRouterClient::new(&settings.click_router)?);
        let route_verifier = Arc::new(RouteVerifierClient::new(&settings.route_verifier)?);
        let domain_verifier = Arc::new(DomainVerifierClient::new(&settings.domain_verifier)?);
        let click_aggregator = Arc::new(ClickAggregatorClient::new(&settings.click_aggregator)?);
        let entitlement_service = Arc::new(
            EntitlementService::new(plan_repo.clone(), workspace_repo.clone()).with_clicks(click_aggregator.clone()),
        );

        // Create infrastructure services
        let search_service = Arc::new(ElasticsearchService::new(&settings.elasticsearch)?);
        let storage_service = Arc::new(MinioService::new(&settings.minio).await?);

        // Create application services
        let route_service = Arc::new(RouteService::new(
            route_repo.clone(),
            domain_repo.clone(),
            outbox_repo.clone(),
            click_router.clone(),
            workspace_repo.clone(),
            entitlement_service.clone(),
        ));

        let conversion_repo: Arc<dyn ConversionRepository> =
            Arc::new(PgConversionRepository::new(pool.clone()));
        let coverage_signal = CoverageSignal::default();
        let conversion_service = Arc::new(ConversionService::new(
            conversion_repo.clone(),
            workspace_repo.clone(),
            domain_repo.clone(),
            click_router.clone(),
            coverage_signal.clone(),
            entitlement_service.clone(),
        ));
        let plan_enforcement = Arc::new(PlanEnforcementService::new(
            plan_repo.clone(),
            entitlement_service.clone(),
            coverage_signal.clone(),
        ));
        let conversion_stats_service = Arc::new(ConversionStatsService::new(
            conversion_service.clone(),
            click_aggregator.clone(),
            entitlement_service.clone(),
        ));
        let coverage_sync = Arc::new(CoverageSync::new(
            route_service.clone(),
            conversion_repo.clone(),
            coverage_signal.clone(),
        ));

        Ok(Self {
            route_repo,
            domain_repo,
            workspace_repo,
            certificate_repo,
            outbox_repo,
            user_repo,
            invitation_repo,
            notification_repo,
            email_sender,
            route_service,
            conversion_repo,
            conversion_service,
            conversion_stats_service,
            coverage_sync,
            coverage_signal,
            plan_repo,
            entitlement_service,
            plan_enforcement,
            click_router,
            route_verifier,
            domain_verifier,
            click_aggregator,
            search_service,
            storage_service,
            settings,
        })
    }
}

impl AppState {
    pub fn plan_services(&self) -> PlanServices {
        PlanServices {
            entitlements: self.entitlement_service.clone(),
            plans: self.plan_repo.clone(),
            enforcement: self.plan_enforcement.clone(),
        }
    }
}

/// Middleware to inject AppState into depot.
#[derive(Clone)]
pub struct AppStateMiddleware {
    app_state: AppState,
}

impl AppStateMiddleware {
    pub fn new(app_state: AppState) -> Self {
        Self { app_state }
    }
}

#[async_trait]
impl Handler for AppStateMiddleware {
    async fn handle(
        &self,
        _req: &mut Request,
        depot: &mut Depot,
        _res: &mut Response,
        ctrl: &mut FlowCtrl,
    ) {
        depot.inject(self.app_state.plan_services());
        depot.inject(self.app_state.clone());
        ctrl.call_next(_req, depot, _res).await;
    }
}

/// Extension trait for getting AppState from depot.
pub trait DepotExt {
    fn app_state(&self) -> anyhow::Result<&AppState>;
}

impl DepotExt for Depot {
    fn app_state(&self) -> anyhow::Result<&AppState> {
        self.obtain::<AppState>()
            .map_err(|_| anyhow::anyhow!("AppState not found in depot"))
    }
}
