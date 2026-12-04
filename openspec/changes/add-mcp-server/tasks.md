# Tasks

## 1. Upgrade Keycloak to 26.x

- [x] 1.1 Bump the Keycloak image to the current 26.x release in `infra/custom/docker-compose.yml` and `infra/hetzner/docker-compose.platform.yml`, replacing `KC_HOSTNAME_PORT`/`KC_HOSTNAME_STRICT` with hostname v2 settings; verify `docker compose up` in `infra/custom` starts Keycloak cleanly and re-imports the `shortas-dev` realm from `realm-export.json`
- [x] 1.2 Port the custom login theme (`infra/custom/keycloak/keycloak-theme`) to the 26.x base templates; verify the login, signup, password-reset and email-verification pages render with Shortas branding on the local stack
- [x] 1.3 Port the custom account theme to the current account console, or drop it in favor of the stock console; verify the account page loads for a signed-in user
- [x] 1.4 Upgrade `keycloak-js` in `ui/dashboard` to the release matching 26.x; verify dashboard login, token refresh and logout work against the local stack and the dashboard tests pass
- [x] 1.5 Verify the API accepts dashboard tokens from the upgraded Keycloak (issuer and `aud = shortas-api` unchanged) by loading the dashboard's routes and stats pages locally
- [x] 1.6 Replace `KC_PROXY=edge` with `KC_PROXY_HEADERS=xforwarded` and hostname v2 in the Hetzner compose files (`infra/hetzner`, `infra/hetzner-budget`); verify `docker compose config` resolves both files with the example env and no removed Keycloak option remains

## 2. Spike: MCP client registration and rmcp-in-salvo

- [x] 2.1 On the upgraded dev realm, check whether the 26.x release supports Client ID Metadata Documents (supported or preview) and, if so, enable it; verify by authorizing with a client whose ID is an HTTPS metadata URL
- [x] 2.2 Enable anonymous DCR with policies for public clients + PKCE S256, `authorization_code`/`refresh_token` only, consent required, HTTPS/loopback redirect URIs; verify a compliant registration succeeds with `curl` and a confidential-client registration is refused
- [x] 2.3 Add the `shortas-mcp` realm default client scope with an audience mapper adding `shortas-api`; verify a token obtained by a CIMD or DCR client decodes with `aud` containing `shortas-api`
- [x] 2.4 Build a throwaway `/mcp` endpoint in the `api` crate with `rmcp` Streamable HTTP (stateless) mounted in salvo behind `JwtAuth`, exposing one `ping` tool; verify Claude Desktop (or MCP Inspector) completes discovery, registration, login and a `ping` call against the local stack
- [x] 2.5 Write the spike findings (CIMD availability, final DCR policy set or Trusted Hosts fallback, salvo mounting approach) into design.md Decisions 1 and 3 and confirm with the user before continuing

## 3. Move controller-held authorization into the application layer

- [x] 3.1 Extract workspace access validation and owner-filter resolution from `clickstream.rs` and route search in `routes.rs` into an application-layer access helper; controllers call it; verify `cargo test -p api` passes unchanged
- [x] 3.2 Extract the `monthly_clicks` analytics gate (`require_analytics_for_*`, `authorize_*_analytics`) into the application layer; controllers call it; verify the existing clickstream gating tests pass unchanged
- [x] 3.3 Add a personal-workspace resolver (user ID → personal workspace ID) with unit tests for a user with only a personal workspace and a user in several workspaces

## 4. MCP endpoint and auth surface

- [x] 4.1 Add `rmcp` (server, streamable-http transport) and `schemars` (re-exported by rmcp as `rmcp::schemars`) to the workspace and `api` crate; verify `cargo build -p api` succeeds
- [x] 4.2 Add `mcp` settings (`enabled`, public resource URL, scopes) to `settings.rs` and `api/config/*.toml`, default disabled; verify `/mcp` returns 404 when disabled in a salvo test
- [x] 4.3 Mount the stateless `/mcp` service behind `JwtAuth` and the existing `RateLimiter`, passing the authenticated `UserProfile` into tool context; verify with salvo tests that `initialize` with a valid test token succeeds and advertises tools, and that a user over their rate limit gets HTTP 429 on `/mcp`
- [x] 4.4 Return `401` with `WWW-Authenticate: Bearer resource_metadata="..."` for unauthenticated, expired or wrong-audience requests to `/mcp` only; verify with tests for missing, expired and wrong-audience tokens, and that REST 401 responses are unchanged
- [x] 4.5 Add public `GET /.well-known/oauth-protected-resource` returning `resource` and `authorization_servers` from settings; verify with a salvo test of the JSON body
- [x] 4.6 Add the error mapping from `ApiError` to MCP tool error results, keeping entitlement key, limit and usage for upgrade-required errors; verify with unit tests for validation, forbidden, not-found, conflict and upgrade-required errors
- [x] 4.7 Add per-tool tracing spans (tool, user, workspace, outcome, duration) and a per-tool call counter; verify spans appear in test log output

- [x] 4.8 Add the `mcp` flag entitlement (migration: Pro on, Free off; dashboard plan card row) and refuse every tool call without it, before the tool runs, with an upgrade-required error naming `mcp`; verify with tests that a plan without it refuses every tool and changes nothing while `tools/list` still works, that `get_plan_usage` reports it, and the database tests against the migrated schema

## 5. Read tools

- [x] 5.1 Implement `list_workspaces` and `list_domains` (including shared domains); verify with tests that a user only sees their own workspaces and usable domains
- [x] 5.2 Implement `search_links` and `get_link` with workspace defaulting, 100-result cap and paging; verify with tests for default-personal workspace, shared-workspace results, inaccessible workspace refused and inaccessible link not found
- [x] 5.3 Implement `get_link_stats` (totals, daily series, top-10 country/device/browser, default last 30 days) and `get_workspace_top_links`; verify with tests including the `monthly_clicks` upgrade-required error
- [x] 5.4 Implement `get_conversion_summary` (workspace or single link); verify with tests including upgrade-required for an owner without the `conversions` entitlement
- [x] 5.5 Implement `get_plan_usage`; verify with a test that the result includes the `routes` limit and current count and clicks this month
- [x] 5.6 Implement `get_qr_code` via `RouteService::get_by_id` and `MinioService::get_qr_download_url`; verify with tests for a saved QR (presigned URL and expiry returned), no saved QR (non-error result with no URL and a dashboard hint) and an inaccessible link (not-found error)
- [x] 5.7 Mark all read tools, `get_qr_code` included, `readOnlyHint: true` and verify via a `tools/list` test

## 6. Write tools

- [x] 6.1 Implement `create_link` (generated or custom path, optional tags, workspace defaulting) via `RouteService::create`; verify with tests for success returning the short URL, link conflict, route-limit upgrade-required, plan-suspended workspace refused, and no `workspace_id` for a user without a personal workspace refused with the "open the dashboard" error and nothing created
- [x] 6.2 Implement `bulk_create_links` with the 100-entry cap, all-or-nothing creation and errors mapped to input indices; verify with tests for 20 created in input order, 101 refused with nothing created, one conflicting entry refusing the whole batch, and a batch exceeding the route limit
- [x] 6.3 Implement `update_link` (destination, tags; omitted fields unchanged; status never changed); verify with tests for destination change, a blocked link staying blocked, inaccessible link and suspended workspace
- [x] 6.4 Verify with a `tools/list` test that exactly the 12 v1 tools are exposed and none deletes links or manages domains, workspaces, members, conversions or plans

## 7. Keycloak realm and routing for MCP

- [x] 7.1 Apply the spike's realm configuration (DCR policies, `shortas-mcp` scope, consent screen text naming Shortas link access) with an idempotent `infra/custom/keycloak/mcp-setup.sh` run by the `infra/custom` realm setup container after the `realm-export.json` import (see design, Decision 3); verify on a freshly imported realm that MCP client registration and login work and that the script is safe to re-run
- [x] 7.2 Run `mcp-setup.sh` from the `keycloak-realm-setup` containers of `infra/hetzner` and `infra/hetzner-budget`, and document it with enabling MCP in their READMEs; verify the compose files render (staging check in 8.2)
- [x] 7.3 Make `/mcp` and `/.well-known/oauth-protected-resource` reachable on the Hetzner API host: Caddy already proxies the whole host, so add `APP__MCP__ENABLED` (`MCP_ENABLED`, default off) and `APP__MCP__RESOURCE_URL=https://${API_HOSTNAME}/mcp` to the API services and env examples (staging check in 8.2)

## 8. Customer docs and end-to-end verification

- [ ] 8.1 Write customer-facing docs in `docs/` for connecting Claude.ai, Claude Desktop and Cursor to `https://<api-host>/mcp`, listing the v1 tools, that QR codes must first be designed in the dashboard, and what is not supported; verify by following them on staging
- [ ] 8.2 End to end on staging with Claude Desktop and Claude.ai: check `keycloak-realm-setup` logged its `mcp:` lines and that discovery and the 401 challenge work on the API host, then connect, consent, create a link, bulk create 20 links, search, update, fetch stats, fetch a saved QR code and one not yet saved, and hit a plan limit; verify each matches the spec scenarios
- [ ] 8.3 Enable `mcp.enabled` in production and verify discovery and a read tool call with a real account

## Workflow follow-up

- Archive the change once it is in production and reviewed, then verify `openspec/specs/mcp-server/spec.md` exists with its Purpose.
- AWS is deferred (not a priority). The Keycloak 26.8.2 image default, `KC_PROXY_HEADERS` and `KC_BOOTSTRAP_ADMIN_*` changes are already in `infra/aws/terraform/modules/ecs` and pass `terraform validate`, but were never planned or deployed. Before AWS is used: the Keycloak task definition needs a start command (`start --import-realm`) and a working health check (enable health, management port 9000, no `curl` in the image); verify with `terraform plan`; apply the MCP realm changes; route `/mcp` and `/.well-known/oauth-protected-resource` in the ALB.
