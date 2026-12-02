# Proposal

## Why

Shortas has no way to give different users different capabilities. The only feature controls are global environment switches (`APP__CONVERSIONS__ENABLED`, `APP__REDIRECT__CLICK_IDS_ENABLED`), so every account gets everything, with no limits. Plans are needed to set up free and paid tiers, and to give individual customers custom terms. Billing will come later and build on them.

## What Changes

- Add **plans**: a name, an optional display price (amount, currency, interval), and a set of typed **entitlements**. One plan is marked as the default.
- Entitlements are a fixed set of keys defined in code. Each key holds either an on/off value or a count limit. The first keys are `conversions` (on/off), `custom_domains`, `workspaces` and `workspace_members` (counts).
- Every user has exactly one plan. New users get the default plan the first time the API sees them.
- Admins can give a user **grants** that override a single entitlement value on top of their plan.
- Entitlements are **resolved through the owner**. A workspace's entitlements are its Owner's. A user's own domains use that user's entitlements.
- The API **checks entitlements when something is created**. Creating or activating beyond an entitlement is refused with an `upgrade_required` error that names the key.
- **Downgrades apply to existing resources.** When an owner's entitlements shrink, anything beyond the new limits is suspended by the plan: the oldest N stay active, the rest are suspended. Plan suspension is recorded separately from the user's own state, so an upgrade restores exactly what the plan suspended.
- Owners can **swap** a plan-suspended resource with an active one of the same kind.
- Admin API to manage plans, assign a user's plan and manage grants. A user-facing endpoint shows the caller's plan, entitlements and usage.
- The redirect service and aggregator do not learn about plans. Effects reach them through existing paths: conversion coverage and route upserts. The global environment switches stay as global switches for operations.

Out of scope: payments and checkout, grace periods before suspension, usage quotas over time (such as links per month), and transferring workspace ownership.

## Capabilities

### New Capabilities
- `plan-entitlements`: plans, entitlement keys and values, the default plan, assigning plans, user grants, resolving entitlements through the owner, and showing plan and usage to users.
- `plan-enforcement`: checks at creation time, suspending resources over a limit after a plan change, the oldest-N rule, restoring on upgrade, and swapping suspended resources.

### Modified Capabilities
- `conversion-definitions`: creating and activating a conversion requires the owner's `conversions` entitlement. A conversion suspended by the plan behaves like a paused one until the plan allows it again, and the user's own status is kept.

## Impact

- **Database** (`api/migrations`): new `plans`, `plan_entitlements` and `user_entitlement_grants` tables. A required `users.plan_id`. A `suspended_by_plan` marker on `conversions`, `route_domains`, `workspaces` and `user_workspaces`.
- **API** (`api/src`): an entitlement resolver service; checks in the conversion, domain, workspace and invitation services; a step that recomputes suspensions after plan changes; the default plan assigned in the JWT user upsert (`presentation/middleware/auth.rs`); admin and user endpoints.
- **Route propagation**: routes on a plan-suspended domain are sent to click-router as `Blocked` without changing their stored status. A domain suspension change re-sends the domain's routes through the outbox.
- **Dashboard** (`ui/dashboard`): plan and usage display, `upgrade_required` handling, suspended badges and the swap action.
- **Redirect/workers**: no code changes.
