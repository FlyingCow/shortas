//! The Shortas MCP server: tools acting as the signed-in user.

use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_handler, tool_router, ErrorData, ServerHandler};

use super::telemetry::run_tool;
use super::tools::{
    self, BulkCreateLinksArgs, ConversionSummaryArgs, CreateLinkArgs, LinkArgs, LinkStatsArgs, SearchLinksArgs, TopLinksArgs,
    UpdateLinkArgs, WorkspaceArgs,
};

use crate::domain::entities::UserProfile;
use crate::presentation::middleware::AppState;

/// Who a tool call acts for, and the services it acts with. The `/mcp` route
/// puts both into the request extensions after `JwtAuth`.
pub struct ToolCtx {
    pub user: UserProfile,
    pub app: AppState,
}

impl ToolCtx {
    /// Reads the context from the HTTP request parts rmcp hands to tools.
    /// Missing context means the route was mounted without its hoops: a
    /// server fault, never something the caller can fix.
    pub fn from_parts(parts: &http::request::Parts) -> Result<Self, ErrorData> {
        let user = parts.extensions.get::<UserProfile>().cloned();
        let app = parts.extensions.get::<AppState>().cloned();
        match (user, app) {
            (Some(user), Some(app)) => Ok(Self { user, app }),
            _ => Err(ErrorData::internal_error("request context missing", None)),
        }
    }
}

/// Stateless: one is made per request, and all state comes from [`ToolCtx`].
#[derive(Clone, Default)]
pub struct ShortasMcp;

type Parts = Extension<http::request::Parts>;
type Outcome = Result<CallToolResult, ErrorData>;

#[tool_router]
impl ShortasMcp {
    #[tool(
        description = "List the Shortas workspaces you belong to, with your role in each and which one is your personal workspace. Use a workspace's id as workspace_id in other tools.",
        annotations(read_only_hint = true)
    )]
    async fn list_workspaces(&self, Extension(parts): Parts) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        Ok(run_tool("list_workspaces", &ctx.user.id, None, tools::gated(&ctx, tools::list_workspaces(&ctx))).await)
    }

    #[tool(
        description = "List the verified domains new links can use in a workspace (the workspace owner's custom domains and Shortas shared domains). Pass a domain's id as domain_id to create_link.",
        annotations(read_only_hint = true)
    )]
    async fn list_domains(&self, Extension(parts): Parts, Parameters(args): Parameters<WorkspaceArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("list_domains", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::list_domains(&ctx, args))).await)
    }

    #[tool(
        description = "Find links in a workspace by text in the short path or destination URL, optionally only active or blocked ones. Returns at most 100 per page; use next_page to get more.",
        annotations(read_only_hint = true)
    )]
    async fn search_links(&self, Extension(parts): Parts, Parameters(args): Parameters<SearchLinksArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("search_links", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::search_links(&ctx, args))).await)
    }

    #[tool(
        description = "Get one link: its short URL, destination, tags, conditional rules, status and whether the owner's plan suspended it.",
        annotations(read_only_hint = true)
    )]
    async fn get_link(&self, Extension(parts): Parts, Parameters(args): Parameters<LinkArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        Ok(run_tool("get_link", &ctx.user.id, None, tools::gated(&ctx, tools::get_link(&ctx, args))).await)
    }

    #[tool(
        description = "Get a link's clicks over a date range (default the last 30 days): totals, a daily series, and the top 10 countries, devices and browsers.",
        annotations(read_only_hint = true)
    )]
    async fn get_link_stats(&self, Extension(parts): Parts, Parameters(args): Parameters<LinkStatsArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        Ok(run_tool("get_link_stats", &ctx.user.id, None, tools::gated(&ctx, tools::get_link_stats(&ctx, args))).await)
    }

    #[tool(
        description = "Get a workspace's most-clicked links over a date range (default the last 30 days), most clicked first.",
        annotations(read_only_hint = true)
    )]
    async fn get_workspace_top_links(&self, Extension(parts): Parts, Parameters(args): Parameters<TopLinksArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("get_workspace_top_links", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::get_workspace_top_links(&ctx, args))).await)
    }

    #[tool(
        description = "Get conversion totals and revenue for a workspace over a date range (default the last 30 days), or only for one link. Needs the conversions feature on the workspace owner's plan.",
        annotations(read_only_hint = true)
    )]
    async fn get_conversion_summary(&self, Extension(parts): Parts, Parameters(args): Parameters<ConversionSummaryArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("get_conversion_summary", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::get_conversion_summary(&ctx, args))).await)
    }

    #[tool(
        description = "Get the workspace owner's plan and its limits with current usage: links (routes), clicks this month and workspace members. Check this before creating many links.",
        annotations(read_only_hint = true)
    )]
    async fn get_plan_usage(&self, Extension(parts): Parts, Parameters(args): Parameters<WorkspaceArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("get_plan_usage", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::get_plan_usage(&ctx, args))).await)
    }

    #[tool(
        description = "Get a time-limited download URL for the QR code image saved for a link in the Shortas dashboard. Shortas does not generate QR codes here; if none was saved, the result says so.",
        annotations(read_only_hint = true)
    )]
    async fn get_qr_code(&self, Extension(parts): Parts, Parameters(args): Parameters<LinkArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        Ok(run_tool("get_qr_code", &ctx.user.id, None, tools::gated(&ctx, tools::get_qr_code(&ctx, args))).await)
    }

    #[tool(
        description = "Create a short link to a destination URL on a domain from list_domains, with an optional custom path (one is generated otherwise), tags, and conditional rules that send some clicks elsewhere: by country, language, operating system, browser, device, day, date or a percentage split. Returns the link's id and short URL. Counts toward the plan's routes limit.",
        annotations(read_only_hint = false, destructive_hint = false, idempotent_hint = false, open_world_hint = false)
    )]
    async fn create_link(&self, Extension(parts): Parts, Parameters(args): Parameters<CreateLinkArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("create_link", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::create_link(&ctx, args))).await)
    }

    #[tool(
        description = "Create up to 100 short links in one workspace at once, with the same fields as create_link. All are created or none: if any entry is invalid, taken or over the plan's routes limit, nothing is created and the error lists the failing entries by index.",
        annotations(read_only_hint = false, destructive_hint = false, idempotent_hint = false, open_world_hint = false)
    )]
    async fn bulk_create_links(&self, Extension(parts): Parts, Parameters(args): Parameters<BulkCreateLinksArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        let ws = args.workspace_id.clone();
        Ok(run_tool("bulk_create_links", &ctx.user.id, ws.as_deref(), tools::gated(&ctx, tools::bulk_create_links(&ctx, args))).await)
    }

    #[tool(
        description = "Change a link's destination URL, or replace its tags or its conditional rules (an empty list removes the rules). Fields not given stay as they are. Cannot change the short path, domain or status, or delete the link.",
        annotations(read_only_hint = false, destructive_hint = true, idempotent_hint = true, open_world_hint = false)
    )]
    async fn update_link(&self, Extension(parts): Parts, Parameters(args): Parameters<UpdateLinkArgs>) -> Outcome {
        let ctx = ToolCtx::from_parts(&parts)?;
        Ok(run_tool("update_link", &ctx.user.id, None, tools::gated(&ctx, tools::update_link(&ctx, args))).await)
    }
}

#[tool_handler(
    name = "shortas",
    instructions = "Create, update, search and analyze Shortas short links as the signed-in user. \
Tools act in the user's personal workspace unless a workspace_id from list_workspaces is given. \
Plan limits apply: an UPGRADE_REQUIRED error names the entitlement, its limit and current usage. \
A link's conditional rules are checked in order and the first match wins; update_link replaces all of them, \
so read them with get_link first and send the full list back."
)]
impl ServerHandler for ShortasMcp {}
