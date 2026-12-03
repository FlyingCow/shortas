# Tasks

## 1. Keys and data

- [x] 1.1 Add `EntitlementKey::Routes` (`routes`) and `EntitlementKey::MonthlyClicks` (`monthly_clicks`) as limits in `domain/entities/plan.rs`, including `ALL`, `as_str` and `kind`. Verify: existing round-trip and kind tests in `plan.rs` cover both keys and pass (`cargo test -p api plan::`).
- [x] 1.2 Add a migration that adds `routes.suspended_by_plan` and `routes.plan_order` (initialised from `created_at`) with an index on `(plan_order, id)`, seeds `routes`/`monthly_clicks` for `free` (50 / 10000) and `pro` (5000 / 500000), and inserts `null` for both keys on every other plan. Verify: `sqlx migrate run` on a fresh database succeeds, and `GET /api/v1/admin/plans` shows both keys on each plan.

## 2. Route limit on create

- [x] 2.1 Add route usage counting (main routes in workspaces the owner owns, active and suspended) to `PlanRepository` and to `plan_limits`, for use inside a transaction. Verify: repository test with routes in a personal and a second owned workspace returns the combined count and excludes variants.
- [x] 2.2 In `RouteRepository::create`, take the owner lock and check the `routes` limit passed from `RouteService` (workspace Owner's entitlements) before insert. Verify: a service test at the limit returns `UPGRADE_REQUIRED` naming `routes` with limit and usage, and a create below the limit succeeds.
- [x] 2.3 Make `bulk_create` a single transaction that checks `used + batch_len` once under the owner lock and inserts all routes or none. Verify: a test importing 10 routes with 5 slots left creates none and returns upgrade required, and a test with a failing row creates none.

## 3. Route suspension

- [x] 3.1 Add `RECONCILE_ROUTES` to `apply_suspensions`, extend `SuspensionChanges` with `routes`, and include it in the reconcile log. Verify: repository test where 80 routes on a limit of 50 suspend the 30 with the highest `plan_order`, and raising the limit to unlimited restores them all.
- [x] 3.2 Add the `SyncRoute { route_id }` outbox message, queue it for each changed route in `apply_suspensions`, and handle it in `outbox_processor` by re-propagating the route. Verify: an outbox round-trip test for the new type, and a processor test that sends the route to click-router.
- [x] 3.3 Make `served` block a route whose own `suspended_by_plan` is set, with reason `"plan"`, leaving the stored status alone. Verify: tests that a suspended route is sent as Blocked, that unblock on it still sends Blocked, and that a restored safety-blocked route keeps its safety reason.
- [x] 3.4 Keep `suspended_by_plan` and `plan_order` out of route update writes, and expose `suspendedByPlan` on route DTOs. Verify: a test that updating a suspended route keeps it suspended, and the route JSON includes the field.
- [x] 3.5 Queue `ReconcileEntitlements` for the route's workspace Owner in the route delete transaction (single and bulk). Verify: a test that deleting an active route at the limit queues reconcile, and that reconcile restores the oldest suspended route.
- [x] 3.6 Add `SuspendableKind::Route` to `swap` and `POST /api/v1/routes/{id}/swap` (Owner only). Verify: controller test that the Owner swaps a suspended and an active route and both are re-sent, and that a non-Owner (even a workspace Admin) is refused with not found, as for domain swaps.

## 4. Monthly clicks and analytics gate

- [x] 4.1 Add `EntitlementService::click_usage(owner)` that sums `get_daily_stats` for the owner from the first day of the current UTC month to today, cached per (owner, month) for 60 s in `moka`, and returns unknown on aggregator failure. Verify: unit tests for the month window (including the 1st of a month), the sum, the cache, and fail-open on error.
- [x] 4.2 Add `require_analytics(owner)` that refuses with upgrade required for `monthly_clicks` only when usage is strictly greater than the limit. Verify: unit tests for under, equal, over, unlimited and unknown usage.
- [x] 4.3 Call the gate from every clickstream handler (stats, daily, hourly, geographic, devices, browsers, top routes/destinations, raw clickstream, legacy route and workspace paths), resolving the owner from route, workspace or caller. Verify: controller tests for a workspace-scoped and a route-scoped request over the limit (402 `monthly_clicks`) and a request to another owner's workspace that is still served.
- [x] 4.4 Call the gate from the conversion analytics endpoints for the workspace Owner. Verify: a conversion stats test over the limit returns 402 `monthly_clicks`.

## 5. Usage endpoints

- [x] 5.1 Add `routes` (used, suspended) and `monthly_clicks` (used, `resetsAt`) to `GET /api/v1/user/plan`. Verify: controller test of the response shape with known counts.
- [x] 5.2 Add the Owner's `routeUsage` and `clickUsage` to `GET /api/v1/workspaces/{id}/entitlements`. Verify: controller test that a member sees the Owner's usage.

## 6. Dashboard

- [x] 6.1 Add `routes` and `monthly_clicks` to the `EntitlementKey` type and labels in `utils/plans.ts`, plus the usage types. Verify: `plans.test.ts` covers the labels and `hasRoom` for both keys.
- [x] 6.2 Show route usage and monthly click usage with the reset date on `PlanCard`. Verify: a component test renders "40 of 50" for routes and "7,200 of 10,000" with the reset date for clicks.
- [x] 6.3 Lock create-route and import on the routes page when the workspace Owner has no room, show a "Suspended by plan" badge on suspended routes, and add the Owner's swap action. Verify: `RoutesWithSidebar` tests for the locked state, the badge, and a swap call.
- [x] 6.4 Show an upgrade panel with click usage and reset date instead of charts in the analytics views (`DashboardUnified`, `ClickstreamUnified`, route and conversion analytics) when the Owner is over the click limit or a request returns 402 for `monthly_clicks`. Verify: component tests for both triggers.

## 7. Verification

- [x] 7.1 End to end with docker-compose: put a user on a plan with `routes` 2, create 2 routes, see the third refused; lower to 1 and confirm via click-router that the newer route serves the plan-blocked page within 5 minutes; delete the older route and confirm the other redirects again. Verify: observed responses recorded in the PR description.
- [x] 7.2 End to end: set `monthly_clicks` to 3, click a route 4 times, and confirm every click redirects, analytics return 402 with usage 4, the plan page shows 4 of 3, and a grant of 10 restores analytics on the next request. Verify: observed responses recorded in the PR description.
- [x] 7.3 Run `cargo test` for `api/` and the dashboard test suite. Verify: both pass.

## Workflow follow-up

- After deploy, enqueue `ReconcileEntitlements` for all users (re-save each plan) so existing owners over the new route limit are suspended.
- Archive the change once verified.
