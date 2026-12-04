//! API controllers for all endpoints.

pub mod certificates;
pub mod clickstream;
pub mod conversions;
pub mod domains;
pub mod health;
pub mod invitations;
pub mod notifications;
pub mod plan_admin;
pub mod plans;
pub mod routes;
pub mod user;
pub mod users;
pub mod workspaces;

pub use certificates::*;
pub use clickstream::*;
pub use conversions::*;
pub use domains::*;
pub use health::*;
pub use invitations::*;
pub use notifications::*;
pub use plan_admin::*;
pub use plans::*;
pub use routes::*;
pub use user::*;
pub use users::*;
pub use workspaces::*;

use salvo::http::header::{self, HeaderValue};
use salvo::http::StatusCode;
use salvo::prelude::*;

use super::middleware::{JwtAuth, RateLimiter, SecurityHeaders};
use crate::settings::{JwtSettings, McpSettings};

/// CORS preflight handler for OPTIONS requests.
#[handler]
pub async fn cors_preflight(res: &mut Response) {
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD"));
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("Authorization, Content-Type, Accept, Origin, X-Requested-With"));
    res.headers_mut().insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("86400"));
    res.status_code(StatusCode::NO_CONTENT);
}

/// Add OPTIONS handler to a router for all paths.
fn with_options(router: Router) -> Router {
    router.options(cors_preflight)
}

/// Build all API routes.
pub fn api_routes(jwt_settings: JwtSettings, mcp_settings: McpSettings) -> Router {
    let jwt_auth = JwtAuth::new(jwt_settings.clone());
    let rate_limiter = RateLimiter::new();

    // Public routes (no auth required)
    let public_routes = Router::new()
        .push(with_options(Router::with_path("health").get(health::health_check)))
        .push(with_options(Router::with_path("health/ready").get(health::readiness_check)))
        .push(with_options(Router::with_path("health/live").get(health::liveness_check)))
        // Public API routes (no auth required) - matches C# [AllowAnonymous]
        .push(with_options(Router::with_path("api/v1/domains/shared").get(domains::list_shared_domains)))
        // Public invitation preview, used by the unauthenticated email-link landing page.
        .push(Router::with_path("api/v1").push(invitations::invitations_public_controller()));

    // Protected routes (auth required) - mounted at /api/v1
    let protected_routes = Router::with_path("api/v1")
        .hoop(jwt_auth.clone())
        .hoop(rate_limiter.clone())
        .push(routes::routes_controller())
        .push(domains::domains_controller())
        .push(workspaces::workspaces_controller())
        .push(Router::with_path("workspaces/{id}").push(invitations::workspace_invitations_controller()))
        .push(Router::with_path("workspaces/{id}").push(conversions::conversions_controller()))
        .push(plans::plans_controller())
        .push(plan_admin::plan_admin_controller())
        .push(invitations::invitations_controller())
        .push(users::users_controller())
        .push(notifications::notifications_controller())
        .push(certificates::certificates_controller())
        .push(clickstream::clickstream_controller())
        .push(user::user_controller());

    // Remote MCP server: same JWT auth and the same rate-limit buckets as /api/v1.
    let mcp_routes = super::mcp::mcp_routes(super::mcp::McpMount {
        settings: mcp_settings,
        issuer: jwt_settings.issuer.clone(),
        jwt_auth: jwt_auth.clone(),
        rate_limiter: rate_limiter.clone(),
    });

    Router::new()
        .hoop(SecurityHeaders)
        .push(public_routes)
        .push(mcp_routes)
        .push(protected_routes)
}
