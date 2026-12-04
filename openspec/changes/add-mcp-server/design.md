# Design

## Context

See proposal.md for motivation and specs/mcp-server/spec.md for the required behavior.

Relevant current state of the `api` crate:

- All `/api/v1` routes sit behind `JwtAuth` (Keycloak JWKS, issuer and `aud = shortas-api` validated, `auth.rs:181-182`) and the shared `RateLimiter`.
- Route creation, update and bulk create enforce domain access, shared-workspace ownership and the `routes` limit inside `RouteService` (`route_service.rs:131`, `:312`). Bulk create is already all-or-nothing against the limit (plan-enforcement spec).
- Some authorization lives in controllers, not services:
  - route search checks workspace access in the controller (`routes.rs:737-750`);
  - clickstream analytics resolve workspace scope and apply the `monthly_clicks` gate in controller helpers (`clickstream.rs:60-200`: `validate_workspace_id`, `resolve_owner_filter`, `require_analytics_for_*`, `authorize_*_analytics`).
- QR codes are rendered only in the dashboard (`qr-code-styling`), which uploads the result to object storage at `{owner}/{route}/qr.svg`. `MinioService::get_qr_download_url` (`minio_service.rs:202`) already returns a presigned download URL for it, or `None` when none was saved.
- Keycloak runs 23.0.6 (custom, Hetzner) and 22.0 (AWS Terraform default), configured with options removed in 25+ (`KC_HOSTNAME_PORT`, `KC_HOSTNAME_STRICT`, `KC_PROXY=edge`), a custom login theme (`parent=keycloak`, overriding `login.ftl`/`template.ftl`) and a custom account theme. The dashboard uses `keycloak-js ^23.0.3`. The realm has two clients (`shortas-api`, `shortas-dashboard`), no client scopes and no client-registration policies in the export. Nothing is live, so the realm can be re-imported rather than migrated.
- The rate limiter keys buckets on the authenticated user ID (`rate_limiter.rs:80`), falling back to IP only for unauthenticated requests.

## Goals / Non-Goals

**Goals:**
- One authorization path: MCP requests are validated by the same `JwtAuth` code as REST requests.
- MCP tools and REST endpoints share the same authorization and plan checks; no check exists only in one surface.
- Tool contracts designed for agents (few, task-shaped, small responses), not mirrors of REST DTOs.

**Non-Goals:**
- Exposing the REST API generically (OpenAPI-to-tools generation).
- MCP resources, prompts, sampling or server-initiated notifications in v1; tools only.
- API keys or personal access tokens.
- Rendering QR codes on the server.
- A separate rate limit for MCP traffic.

## Decisions

### 1. In-process MCP server in the `api` crate, using `rmcp`

Mount the MCP service at `/mcp` in the existing salvo app, with tool handlers that call `application/services` through the existing `AppState`.

- *Why*: tools get the service-layer checks (ownership, plan limits) for free and share one deploy, one auth stack and one connection pool.
- *Alternative*: a separate MCP binary calling the REST API over HTTP. More isolated, but adds a network hop, duplicates DTO mapping and still needs the same OAuth work. Rejected.
- *Alternative*: generating tools from the OpenAPI document. Gives roughly 80 endpoint-shaped tools with REST semantics; poor for agents and would expose admin/destructive endpoints by default. Rejected.
- `rmcp` provides the Streamable HTTP server transport as a tower service; it is mounted into salvo via salvo's tower compatibility layer. If that adapter proves awkward, the fallback is serving `/mcp` from a small hyper/axum service on the same listener (spiked in tasks group 2).
- Run the transport **stateless** (no server-held session state between requests) so any API instance behind the load balancer can serve any request.
- **Spike result (rmcp 3.12.1, salvo 0.84):** the tower adapter works; no fallback needed. Specifics the implementation must keep:
  - Enable salvo's `tower-compat` feature and mount with `TowerServiceCompat::<salvo::http::ReqBody, _, _, _>::compat(service)` as the route's goal (the request body type must be named explicitly).
  - Stateless = `NeverSessionManager` plus `StreamableHttpServerConfig::default().with_legacy_session_mode(false)`; `with_json_response(true)` keeps simple tool calls as plain JSON responses. The 2026-07-28 protocol version is always stateless anyway.
  - `allowed_hosts` defaults to loopback only (DNS-rebinding protection). Deployed environments must set it to the API's public host names, so it becomes part of the `mcp` settings.
  - salvo moves its request `extensions` into the hyper request it hands to the tower service, and rmcp exposes them to tools via `Extension<http::request::Parts>`. A hoop after `JwtAuth` copies the `UserProfile` from the `Depot` into the request extensions; tools read it from `parts.extensions`.
  - The `WWW-Authenticate` challenge is added by a hoop placed before `JwtAuth` that inspects the response after `call_next`, so `JwtAuth` itself is unchanged.
  - Verified end to end with the official MCP TypeScript SDK client (1.32.2, the client library MCP Inspector uses): 401 challenge, metadata discovery, DCR, PKCE login with consent, token with refresh token, `tools/list`, and a `ping` tool that saw the signed-in user. Claude.ai and Claude Desktop connect from Anthropic's infrastructure and cannot reach a local stack, so they are verified on staging (tasks group 8).

### 2. Auth: reuse `JwtAuth`, add the RFC 9728 surface (confirmed)

- `/mcp` is wrapped by the same `JwtAuth` and `RateLimiter` hoops. Because the limiter keys on user ID after `JwtAuth`, each customer has one bucket shared by their dashboard and MCP traffic (300 requests/min, burst 60), even though hosted MCP clients such as Claude.ai send all customers' requests from the vendor's IPs. Over-limit requests get the same HTTP 429 as the REST API. No MCP-specific limit is added. On auth failure for `/mcp` only, the response carries `WWW-Authenticate: Bearer resource_metadata="https://<api-host>/.well-known/oauth-protected-resource"` (REST endpoints keep their current 401 body).
- `/.well-known/oauth-protected-resource` is a public static JSON route built from settings: `resource` = public MCP URL, `authorization_servers` = [Keycloak issuer], `scopes_supported`, `bearer_methods_supported: ["header"]`.
- The authenticated `UserProfile` is passed into the rmcp request context, so tool handlers get `user_id` exactly as controllers do.
- *Audience* (confirmed): tokens issued to MCP clients carry the same `aud = shortas-api` as dashboard tokens, via a realm **default client scope** (e.g. `shortas-mcp`) containing an audience mapper. This keeps a single validation rule in `JwtAuth`; no separate MCP audience.

### 3. Keycloak: upgrade to 26.x, then client metadata documents with DCR as fallback

MCP clients (Claude.ai, Claude Desktop, Cursor) must be able to register themselves. Nothing is live, so Keycloak is upgraded to the current 26.x release first and the realm re-imported from `realm-export.json`.

- **Upgrade scope**: image tags in `infra/custom`, `infra/hetzner` and the AWS `keycloak_image` default; replace removed hostname/proxy options with hostname v2 (`KC_HOSTNAME` as a full URL) and `KC_PROXY_HEADERS=xforwarded`; port the custom login theme to the 26.x base templates and the custom account theme to the current account console (or drop it if it no longer applies); bump the dashboard's `keycloak-js`. Done and verified (dashboard login, signup, password reset, email) before any MCP work depends on it.
- **Client ID Metadata Documents (CIMD)** are preferred: the client's ID is an HTTPS URL to its metadata, so nothing accumulates in the realm and the consent screen can name the client reliably. Whether the chosen 26.x release supports CIMD, and as a supported or preview feature, is verified in the spike rather than assumed.
- **Anonymous DCR** (RFC 7591) stays enabled for clients that do not use CIMD (and as the whole mechanism if the spike finds CIMD unavailable), constrained by client-registration policies: public clients with PKCE `S256` only, grant types `authorization_code` and `refresh_token` only, only the `shortas-mcp` default scope, consent required, redirect URIs limited to HTTPS plus loopback (`127.0.0.1`/`localhost`) for desktop clients.
- Clients discover Keycloak through its realm discovery metadata. The spike verifies discovery, registration and login end to end with Claude.ai and Claude Desktop before any tool work starts.
- **Spike result (Keycloak 26.8.2):**
  - **CIMD is experimental** (`cimd:v1`, below preview, unsupported in production) and so is `resource-indicators:v1`. Neither is enabled; anonymous DCR is the only registration mechanism. Keycloak ignores the `resource` parameter MCP clients send, without error.
  - **Registration policies:** the anonymous `trusted-hosts` policy is removed (it refuses every outside registration). Kept: consent required, full scope disabled, allowed protocol mapper types, allowed client scopes (realm defaults), and max clients (Keycloak default 200; see Open Questions).
  - **Client policies**, both with condition `client-updater-context` = `ByAnonymous` + `ByRegistrationAccessToken` (so a client cannot register compliantly and then update itself out of compliance):
    - profile `mcp-dcr`: `pkce-enforcer`, `reject-implicit-grant`, `reject-ropc-grant` and `consent-required` (all auto-configure); `secure-redirect-uris-enforcer` with loopback v4/v6 and private-use schemes allowed, `allow-http-scheme` on and `oauth-2-1-compliant` off; and `secure-client-uris-pattern` on `redirectUris`/`postLogoutRedirectUris` allowing only `https://…`, `http://` on `127.0.0.1`/`[::1]`/`localhost` (any port), and private-use schemes other than http(s)/javascript/data/file/vbscript. The redirect enforcer alone cannot express "HTTPS or loopback HTTP": with HTTP off it refuses all loopback URIs, with HTTP on it accepts any HTTP host, and its OAuth 2.1 mode refuses `localhost`, loopback ports and `cursor://`-style schemes that real MCP clients register. The pattern executor closes that gap.
    - policy `mcp-dcr-public-only`: same condition plus `client-access-type` = confidential → `reject-request`. Registrations that omit `token_endpoint_auth_method` default to confidential and are therefore refused.
  - **Device grant:** client policies cannot stop a client from registering `device_code`, so the `device-flow` feature is disabled server-wide (`KC_FEATURES_DISABLED=device-flow`); no Shortas client uses it.
  - **Audience/consent:** realm default client scope `shortas-mcp` with an `oidc-audience-mapper` adding `shortas-api` and consent text "Read and change your Shortas links and see their analytics". DCR clients get it automatically; their tokens carry `aud = shortas-api` and the API accepts them, including after refresh.
  - Verified: compliant HTTPS, loopback (v4/v6, `localhost`, any port) and private-use registrations succeed; confidential, omitted auth method, non-loopback HTTP, look-alike hosts (`localhost.evil.com`), wildcards, `javascript:` and a self-update to confidential are refused; registered clients are public, consent-required, full-scope off, standard flow only, PKCE S256 required.
- **Applying it (task 7.1):** the configuration lives in `infra/custom/keycloak/mcp-setup.sh`, an idempotent admin-API script run on every start by the existing one-shot realm setup containers (`keycloak-smtp-setup` in `infra/custom`, `keycloak-realm-setup` in `infra/hetzner` and `infra/hetzner-budget`), not in `realm-export.json`. The export is deliberately minimal: listing `clientScopes` or `defaultDefaultClientScopes` in an import replaces Keycloak's built-in scopes (profile, email, roles, ...) instead of adding to them, and the anonymous registration policies are created by Keycloak with the realm, so removing `trusted-hosts` needs a step after import anyway. One script also keeps local dev and every Hetzner environment identical, including realms that already exist. It owns the realm's client policies and profiles and replaces them on each run. Verified on a realm freshly imported from `realm-export.json`: refusals and acceptances as above, PKCE required, consent shown with the Shortas text, token `aud` includes `shortas-api`.
- *Alternative*: stay on 22/23 with DCR only. Rejected: no CIMD path, removed config options would need replacing later anyway, and upgrading now costs no data migration.
- *Alternative*: a pre-registered client per supported MCP product. Breaks "any MCP client" and requires per-vendor coordination. Rejected as primary path.

### 4. Lift controller-only checks into the application layer (confirmed)

Before tools are written, move the controller-held authorization into reusable application-layer functions that both controllers and tools call:

- workspace access validation + owner filter resolution (from `clickstream.rs` and `routes.rs` search);
- the `monthly_clicks` analytics gate (`require_analytics_for_*`);
- personal-workspace resolution for tools called without `workspace_id`.

Controllers are refactored to call them with no behavior change (existing controller tests must still pass). This is the main guard against an MCP tool silently skipping a check.

### 5. Tool layer shape

- One `mcp` module under `presentation/` with one handler per tool; inputs are dedicated `serde` + `schemars` structs (agent-facing names, `snake_case`, documented fields), outputs are compact JSON returned as structured content plus a short text summary.
- Domain errors map to tool results with `isError: true` (spec: "Tool errors are reported as tool results"); `upgrade_required` errors keep the entitlement key, limit and usage in both the message and structured content.
- Tool annotations: read tools `readOnlyHint: true`; write tools `destructiveHint: false`, `idempotentHint: false` (`update_link` idempotent).
- `bulk_create_links` rejects more than 100 entries before touching the service, then calls `RouteService::bulk_create`; per-entry errors are mapped back to input indices.
- `get_link_stats` composes the existing route stats, time series, geo, device and browser queries into one response, truncating breakdowns to the top 10 to bound response size.
- `get_qr_code` checks access via `RouteService::get_by_id`, then calls `MinioService::get_qr_download_url` with the route's owner ID. `Some` → return the presigned SVG URL and its expiry; `None` → a non-error result stating no QR code has been saved and that it can be designed in the dashboard. No rendering and no new dependency.

### 5a. MCP access is a plan entitlement

`mcp` is a flag entitlement (seeded on for Pro, off for Free) checked against the **caller's own** plan and grants, not the plan of the workspace's owner: the feature is the person's use of an assistant, whichever workspace it acts in. A Pro owner's Free members therefore need their own Pro plan or an `mcp` grant.

The check runs at the start of every tool call (`tools::gated`), not at the HTTP layer: sign-in, `initialize` and `tools/list` succeed for everyone, so the client connects normally and the agent receives an upgrade-required tool error it can explain ("upgrade to Pro"), rather than an opaque 403 that clients show as a broken connector. The gate runs before the tool reads or writes anything.

### 6. Observability

Every tool call logs a span with tool name, user ID, workspace ID, outcome and duration, and increments a per-tool counter, so MCP traffic is distinguishable from dashboard traffic.

## Risks / Trade-offs

- [Custom login/account themes break on Keycloak 26.x] → port them in the upgrade group and verify login, signup, password reset and account pages before continuing; the account theme can fall back to the stock console.
- [Removed hostname/proxy options cause wrong issuer URLs or redirect loops behind the ALB/reverse proxy] → hostname v2 settings per environment; verify the token `iss` matches `JwtAuth`'s configured issuer in each environment.
- [CIMD unavailable or preview-only in the chosen 26.x release] → DCR with strict policies covers all clients; CIMD can be enabled later without changing the API.
- [DCR policies cannot express the intended constraints] → fall back to a Trusted Hosts allow-list of known MCP client callback hosts.
- [Anonymous DCR lets anyone create clients in the realm, which accumulate] → strict policies (public + PKCE only, consent forced, limited scope); add a periodic cleanup of MCP clients unused for 90 days as a follow-up.
- [Tokens for MCP clients share the `shortas-api` audience, so a leaked MCP token works on the REST API too] → same user, same permissions, so no privilege gain; short access-token lifetime for the `shortas-mcp` scope.
- [An agent can create many links quickly] → the per-user rate limit (300/min, shared with the dashboard) and `routes` plan limit apply; 100-link batch cap; no delete tools.
- [An agent's traffic uses up the user's shared rate-limit bucket and slows their dashboard] → accepted; 300/min is well above interactive agent use. Revisit with per-tool metrics if it happens.
- [No QR code until the customer designs one in the dashboard] → accepted; the tool says so plainly so the agent can point the customer there.
- [Controller refactor (Decision 4) could change REST behavior] → refactor first, in its own tasks, guarded by the existing controller tests before any MCP code depends on it.
- [rmcp ↔ salvo integration friction] → spiked before tool work; fallback described in Decision 1.

## Migration Plan

1. Upgrade Keycloak to 26.x in every environment and re-import the realm (nothing is live; no user migration).
2. Ship the controller refactor (no behavior change).
3. Apply MCP realm changes (CIMD/DCR, `shortas-mcp` scope, consent) to dev, then staging; verify with Claude Desktop.
4. Deploy the API with `/mcp` and the metadata route behind a setting (`mcp.enabled`), off in production.
5. Add `/mcp` and `/.well-known/oauth-protected-resource` to ALB/reverse-proxy routing.
6. Enable in production; publish connection docs.

Rollback: set `mcp.enabled = false` (routes return 404); MCP realm changes can stay, as they only affect MCP clients. The Keycloak upgrade is not rolled back with the MCP feature.

## Open Questions

- Access-token and refresh-token lifetimes for the `shortas-mcp` scope (e.g. 5 min / 30 days).
- Max registered clients: Keycloak's anonymous `max-clients` policy counts every client in the realm and defaults to 200. If clients register per user or per install, this caps customers; it needs a higher limit and the unused-client cleanup (see Risks) before launch.
