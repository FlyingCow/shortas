# Design

## Context

- Plans are implemented by the archived `user-plans` change: `EntitlementKey` (`domain/entities/plan.rs`), `EntitlementService` for resolution and usage, `PlanEnforcementService::reconcile` → `PlanRepository::apply_suspensions` (`RECONCILE_*` SQL in `plan_repo.rs`), swaps that exchange `plan_order`, and `plan_limits::{lock, check}` for limit checks under a per-owner advisory lock.
- Routes live in `routes` (one row per switch; `switch = 'main'` is the route, other switches are its variants built by `build_family`). The workspace is the text column `route_properties.workspace_id`. `RouteService::resolve_route_owner` sets `route_properties.owner_id` to the workspace's Owner, so ClickHouse records each click under the workspace Owner's id.
- `served(route, domain)` in `route_service.rs` already turns a route on a plan-suspended domain into `Blocked(Reasoned("plan"))` without touching the stored status. `propagate_route` and `sync_domain_routes` use it.
- `RouteRepository::bulk_create` currently creates routes one transaction at a time, so a failure partway leaves some routes created.
- Analytics are served by `controllers/clickstream.rs` (and conversion analytics in `controllers/conversions.rs` / `conversion_stats.rs`), which proxy click-aggregator-api. `ClickAggregatorClient::get_daily_stats(owner_id, …, from_date, to_date)` returns per-day totals.

## Goals / Non-Goals

**Goals:**
- Route limit and suspension reuse the existing reconcile/swap/served machinery, with routes as one more suspendable kind.
- Click usage is computed on read from click-aggregator. Being over the limit is a state derived at request time, not a stored flag, so the month reset and limit changes need no job.

**Non-Goals:**
- Any change in `redirect/` or `workers/`.
- Dropping or sampling clicks over the limit, or blocking redirects.
- Alerts or emails when nearing a limit.

## Decisions

### Keys

Add `EntitlementKey::Routes` (`routes`) and `EntitlementKey::MonthlyClicks` (`monthly_clicks`), both `Limit`. The dashboard's `EntitlementKey` union and labels gain them too. A missing value resolves to 0 as for every limit. So the migration MUST seed both keys on every existing plan, or every user would lose route creation and analytics at deploy.

### Route counting and the create check

Usage = `main`-switch routes whose `route_properties.workspace_id` is a workspace where the owner has the `Owner` membership, personal workspace included, active and suspended alike. `RouteRepository::create` already opens a transaction. It takes `plan_limits::owner_lock(owner)`, counts, and calls `plan_limits::check(Routes, limit, used + n - 1)` before inserting. The limit is passed in by the service from the workspace Owner's entitlements.

`bulk_create` becomes one transaction: lock, count, check `used + batch_len <= limit` once, then insert all. This gives the spec's all-or-nothing import, and changes the current partial-success behavior for any failure in a batch, which is acceptable and simpler to explain. *Alternative:* check up front outside the transaction, then insert one by one. Rejected because concurrent creates could both pass.

A route moved to another workspace is not a create and is not checked. Ownership of routes only changes through workspace membership rules that already exist.

### Route suspension

Migration adds `routes.suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE` and `routes.plan_order TIMESTAMPTZ NOT NULL DEFAULT NOW()` (set to `created_at`), with an index on `(plan_order, id)`. Only `main` rows carry meaning. Variants follow their main route when served.

- `RECONCILE_ROUTES` ranks the owner's `main` routes by `(plan_order, id)` and flips `suspended_by_plan` for rows past the limit, returning changed ids. It is added to the loop in `apply_suspensions`, and `SuspensionChanges` gains `routes`.
- For each changed route, `apply_suspensions` queues a new outbox message `SyncRoute { route_id }` in the same transaction. Its handler loads the route and its domain and calls `propagate_route`. *Alternative:* reuse `SyncDomainRoutes`. Rejected because it would re-send every route on a shared domain to change a few.
- `served` blocks when `domain.suspended_by_plan || route.suspended_by_plan`, with the same `"plan"` reason. Stored `status` is untouched, so unblock and safety blocks behave as for domains.
- `SuspendableKind::Route` is added to `swap`, scoped to `main` routes in workspaces the owner owns. Endpoint: `POST /api/v1/routes/{id}/swap { "with": <active route id> }`, Owner only, like domain swap.
- Deleting a route queues `ReconcileEntitlements { owner }` in the delete transaction. Reconcile then restores the oldest suspended routes, as the spec requires. Domain deletion is left as it is.
- A suspended route stays editable. `update` keeps `suspended_by_plan` and `plan_order` (the columns are not in its `SET` list), and propagation always goes through `served`.

### Monthly click usage

`EntitlementService::click_usage(owner) -> ResourceUsage` calls `get_daily_stats(owner_id = owner, from = first day of current UTC month, to = today)` and sums the clicks. Owner filtering works because clicks are stored under the workspace Owner's id. The result is cached per owner for 60 seconds in a `moka` TTL cache (already a dependency of `api/`), because analytics pages fire several requests at once. The cache key includes the month, so a reset is never served stale.

If click-aggregator is unreachable, the check **fails open**: analytics calls would fail anyway, and the plan page shows usage as unknown. *Alternative:* fail closed. Rejected because it would turn an aggregator outage into an upgrade prompt.

### Analytics gate

One helper, `EntitlementService::require_analytics(owner)`, refuses with `upgrade_required("monthly_clicks", limit, usage)` when `limit` is set and `usage > limit`. That is strictly greater, so a user exactly at the limit still sees analytics. Every analytics handler calls it for the owner its query is scoped to:

- `routeId` given → the route's workspace Owner (or `route.properties.owner_id`).
- `workspaceId` given → that workspace's Owner.
- neither → the caller (the query is already pinned to `owner_id = caller`).
- Legacy `routes/<id>/…` and `workspaces/<id>/…` paths and the conversion analytics endpoints use the same rules.

This lives next to `resolve_owner_filter` in `clickstream.rs` so each handler gets the gate with the owner resolution it already does. The gate is computed on each request, so a plan change, a grant, or a new month take effect on the next request with no reconcile.

### API surface

- `GET /api/v1/user/plan`: usage gains `routes` (`used`, `suspended`) and `monthly_clicks` (`used`, `suspended: 0`, plus `resetsAt`, the first instant of next month UTC).
- `GET /api/v1/workspaces/{id}/entitlements`: gains `routeUsage` and `clickUsage` of the Owner, so members can see why creation or analytics are locked.
- Route DTOs gain `suspendedByPlan`.

### Dashboard

- `utils/plans.ts`: new keys and labels ("Routes", "Clicks this month").
- Plan card: rows for routes and monthly clicks, the latter with the reset date.
- Routes page: create/import locked when `hasRoom(routes, routeUsage.used)` is false. Suspended routes show a "Suspended by plan" badge and a swap action for the Owner.
- Analytics views (`DashboardUnified`, `ClickstreamUnified`, route/conversion analytics): when the workspace entitlements show clicks over the limit, or a request returns 402 for `monthly_clicks`, render an upgrade panel with usage and reset date instead of charts.

### Seed values

Migration sets `routes`: free 50, pro 5,000; `monthly_clicks`: free 10,000, pro 500,000. These are placeholders like the existing seeds.

## Risks / Trade-offs

- [Routes created before owner resolution existed may carry a non-Owner `owner_id` in ClickHouse, so their clicks are not counted] → acceptable. There are no production users yet (per `user-plans`). Usage can only be undercounted, never over.
- [Click usage lags ingestion by a few seconds plus the 60 s cache] → the limit is a soft analytics gate, not billing. A minute of lag is harmless.
- [Daily stats include the whole current UTC day] → that is exactly the month-to-date window. No timezone handling beyond UTC is needed.
- [A reconcile after a large downgrade queues one `SyncRoute` per changed route] → each is one small click-router call, processed by the existing outbox. Plan changes are rare admin actions.
- [Bulk import becomes all-or-nothing for every error, not only the limit] → a behavior change for imports with a bad row. The dashboard already reports the error, and the user fixes and retries.
- [Analytics over the limit hide all history, not only this month] → this is the chosen behavior. It comes back automatically at the month reset.

## Migration Plan

1. Migration: add the two `routes` columns and index, and insert `routes`/`monthly_clicks` values for `free` and `pro`. For every other existing plan (created by hand since `user-plans`) it inserts `null` (unlimited) for both keys, so those users do not resolve to 0. All inserts use `ON CONFLICT DO NOTHING`.
2. Deploy the API, then the dashboard. Redirect and workers are unchanged.
3. Enqueue `ReconcileEntitlements` for every user once after deploy (an admin re-save of each plan does this today), so existing owners over the new route limit are suspended.
4. Rollback: redeploy the previous API. Old code ignores the new columns and keys, but routes already sent as plan-blocked stay blocked until re-sent. Before rolling back, set `routes` to unlimited on all plans and let reconcile restore them.
