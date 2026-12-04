# Proposal

## Why

Customers increasingly work from AI clients (Claude.ai, Claude Desktop, Cursor) and want to create links and read their performance there, without switching to the dashboard. Today the only way into Shortas is the dashboard or hand-written REST calls with a Keycloak token, so an agent cannot act on a customer's behalf. A remote MCP server, authorized through the customer's existing Keycloak login, makes Shortas usable from any MCP client.

## What Changes

- Add a remote MCP endpoint (`/mcp`, Streamable HTTP) to the management API. Using its tools is a plan feature: a new `mcp` entitlement flag, on for Pro and off for Free.
- Authorize MCP clients with OAuth 2.1 using Keycloak as the authorization server: the API publishes protected-resource metadata, answers unauthenticated MCP requests with a challenge pointing to it, and accepts the same Keycloak access tokens the API already validates.
- Upgrade Keycloak from 22/23 to the current 26.x release in every environment (nothing is live yet), so MCP clients can register through current standards.
- Configure Keycloak so MCP clients can register and obtain tokens for the API (client registration, audience mapping, consent screen).
- Expose a curated v1 tool set:
  - Read: `list_workspaces`, `list_domains`, `search_links`, `get_link`, `get_link_stats`, `get_workspace_top_links`, `get_conversion_summary`, `get_plan_usage`.
  - Write: `create_link`, `bulk_create_links`, `update_link`, `get_qr_code`.
- `get_qr_code` hands out the QR code the customer saved from the dashboard; the server does not render QR codes.
- Tools act as the signed-in user, with the same workspace access, plan limits and analytics gating as the dashboard; plan refusals reach the agent as clear upgrade-required tool errors.
- Out of scope for v1: deleting links (single or bulk), domain management, creating or changing conversions, invitations, workspace management and all admin endpoints.

## Capabilities

### New Capabilities
- `mcp-server`: the remote MCP interface to Shortas: how MCP clients are authorized, which tools exist and what each does, and how tool calls are scoped to the user's workspaces and plan.

### Modified Capabilities
- `plan-entitlements`: adds the `mcp` flag to the fixed set of entitlement keys, seeded on for Pro and off for Free. Plan enforcement and analytics gating otherwise apply unchanged to MCP tool calls.

## Impact

- **Code**: `api` crate: new MCP module in the presentation layer, a protected-resource metadata route, a `WWW-Authenticate` challenge for `/mcp`, and tool handlers that call `application/services`. Workspace access checks that currently live in controllers (route search, clickstream) must be shared with the MCP tools rather than duplicated.
- **Dependencies**: `rmcp` (official Rust MCP SDK) with its Streamable HTTP server transport.
- **Auth / infra**: Keycloak upgrade to 26.x in `infra/custom`, `infra/hetzner` and the AWS Terraform image default, including hostname/proxy settings, the custom login and account themes, and the dashboard's `keycloak-js`; realm changes (client metadata documents and/or dynamic client registration, audience mapper, consent), reflected in `infra/custom/keycloak/realm-export.json` and each environment's realm; ALB/reverse-proxy routing for `/mcp` and `/.well-known/oauth-protected-resource`.
- **Operations**: a new traffic source on the API subject to the existing rate limiter; MCP calls should be distinguishable in logs and metrics.
- **Data**: migration seeding the `mcp` entitlement for the Free and Pro plans; the dashboard's plan card lists it.
- **Docs**: customer-facing instructions for connecting an MCP client.
