# Tasks

## 1. Data model and default plan

- [x] 1.1 Add migration `api/migrations/20240110000000_plans.sql`: `plans` (partial unique index on `is_default`), `plan_entitlements`, `user_entitlement_grants`, `users.plan_id NOT NULL`, `suspended_by_plan` + `plan_order` on `route_domains`, `workspaces`, `user_workspaces`, `conversions`; seed `free` (default) and `pro`. Verify the migration applies on an empty database and `cargo build -p api` passes
- [x] 1.2 Add `EntitlementKey` enum with `kind()` (flag / limit), `EntitlementValue`, `Plan` and `Entitlements` entities in `domain/entities`, with unit tests for parsing, kind checks and most-restrictive defaults. Verify with `cargo test`
- [x] 1.3 Add `PlanRepository` (plans, plan values, grants, user plan) trait and Postgres implementation. Verify with repository tests covering one-default enforcement and refusing to delete a plan in use
- [x] 1.4 Assign the default plan on insert in `UserRepository::upsert`, leaving `plan_id` untouched on conflict. Verify with a test that a re-upsert keeps an admin-assigned plan

## 2. Entitlement resolution

- [x] 2.1 Implement `EntitlementService::resolve`, `for_workspace` and `usage` (shared domains and personal workspace excluded; members plus pending invitations). Verify with unit tests for grant override, restrictive grant, missing key, and owner-not-member resolution
- [x] 2.2 Add `ApiError::UpgradeRequired { key, value, usage }` mapped to 402 with `code: "upgrade_required"` in `error_handler`. Verify with a handler test of the response body
- [x] 2.3 Add `GET /api/v1/user/plan` and `GET /api/v1/workspaces/{id}/entitlements` (any member). Verify with controller tests, including a non-member getting not found

## 3. Checks at creation time

- [x] 3.1 Check `custom_domains` on domain create under a per-owner advisory lock. Verify with tests: at limit refused, shared domains uncounted
- [x] 3.2 Check `workspaces` on workspace create, exempting `create_system_workspace`. Verify with tests including first sign-in with a limit of 0
- [x] 3.3 Check `workspace_members` on invite and on invitation accept. Verify with tests: pending invitations counted, accept over limit leaves the invitation pending
- [x] 3.4 Check `conversions` on conversion create and activate in `conversion_service`. Verify with tests for both refusals

## 4. Reconciliation and propagation

- [x] 4.1 Add outbox message types `ReconcileEntitlements { owner_id }` and `SyncDomainRoutes { domain_id }` and their handlers in `outbox_processor`. Verify with outbox entity tests
- [x] 4.2 Implement `PlanEnforcementService::reconcile` (ordering by `plan_order`, idempotent, changes only rows whose flag differs). Verify with tests: downgrade 4→1 domains suspends the 3 newest, upgrade restores, a re-run is a no-op
- [x] 4.3 Conversions: exclude `suspended_by_plan` in `route_coverage`, send `active = Active && !suspended_by_plan` in `put_conversion`, and redeliver changed conversions and notify `coverage_sync` from reconcile. Verify with tests that a paused conversion stays paused after lose-and-regain
- [x] 4.4 Domains: send an effective `Blocked(Reasoned("plan"))` status from `propagate_route` and `bulk_upsert` for routes on suspended domains, and re-send a domain's routes in batches from `SyncDomainRoutes`. Verify with tests that `unblock` on such a route still sends blocked and restore keeps safety blocks
- [x] 4.5 Workspaces and memberships: refuse writes in suspended workspaces, and treat suspended memberships as no access in `get_membership`/`user_has_access` while listing them as suspended. Verify with route_service and workspace controller tests

## 5. Admin API and swap

- [x] 5.1 Add admin endpoints (`is_admin` only): plan CRUD with key/kind validation, `PUT /admin/users/{id}/plan`, `PUT|DELETE /admin/users/{id}/grants/{key}`, each enqueueing `ReconcileEntitlements` in the same transaction (plan value edits fan out per user). Verify with controller tests including forbidden for non-admins and unknown-key rejection
- [x] 5.2 Add Owner-only swap endpoints for domains, workspaces and memberships that exchange `plan_order` and reconcile. Verify with tests that the choice persists through a limit rise and fall
- [x] 5.3 Document the plan, entitlement, admin and swap endpoints and the `upgrade_required` error in `api/README.md`. Verify the documented paths match the router

## 6. Dashboard

- [x] 6.1 Add plan types and service calls in `ui/dashboard/src/services`, and handle 402 `upgrade_required` with a message naming the entitlement. Verify with a component test
- [x] 6.2 Load the current workspace's entitlements in `WorkspaceContext` on workspace change and the caller's plan once, expose a `useEntitlement(key)` hook, and reload both after a 402. Verify with `WorkspaceContext.test.tsx` cases for switching workspace and reload after 402
- [x] 6.3 Add a locked-with-upgrade-hint state and apply it to the Conversions nav and page (`LayoutUnified.tsx`, `App.tsx`), invite, add-domain and new-workspace actions, and route editing in suspended workspaces. Verify with component tests that each is locked when not entitled and unlocked when entitled
- [x] 6.4 Show plan, entitlements and usage (including over-limit counts) on the user's profile/settings view. Verify with a component test
- [x] 6.5 Show "suspended by plan" badges and the swap action in `Domains.tsx`, the workspace list and member list, and on conversions. Verify with component tests

## 7. Integration check

- [x] 7.1 With the local stack running, move a user with 2 domains and an active conversion to a plan allowing 1 domain and no conversions, and verify within 5 minutes that the newer domain's links return the blocked response and redirects stop carrying click IDs. Then restore the plan and verify both come back
