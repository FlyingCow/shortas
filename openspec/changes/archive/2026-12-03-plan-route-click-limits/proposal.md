# Proposal

## Why

Plans can limit custom domains, workspaces and members, but not the two things that drive cost and value most: how many short links an owner keeps and how much traffic they send. Without these limits a free plan is effectively unlimited on links and clicks, so the plans cannot be told apart where it matters.

## What Changes

- Add a `routes` limit entitlement: the number of routes an owner has across all the workspaces they own.
- Refuse creating a route (single or bulk) with upgrade required when it would exceed the owner's `routes` limit.
- When an owner's plan allows fewer routes than they have, suspend the newest routes beyond the limit. Suspended routes are served as blocked, can be swapped like domains, and come back when the plan allows. Deleting a route lets the oldest suspended route take its place.
- Add a `monthly_clicks` limit entitlement: clicks on the owner's routes in the current calendar month (UTC).
- Redirects never stop because of the click limit, and every click is still recorded. While an owner is over their monthly click limit, click and conversion analytics for their workspaces are refused with upgrade required. Analytics come back when the month resets or the limit rises above the usage.
- Show route usage and this month's click usage on the plan page, and lock the matching dashboard actions and analytics views.
- Seed values for the new keys on the `free` and `pro` plans.

## Capabilities

### New Capabilities
<!-- None: both limits extend the existing plan capabilities. -->

### Modified Capabilities
- `plan-entitlements`: the fixed key set gains `routes` and `monthly_clicks`. Usage visibility covers routes and this month's clicks. The dashboard locks route creation and analytics according to these keys.
- `plan-enforcement`: adds a route limit (refuse on create, suspend newest on downgrade, swap, restore) and a monthly click limit (analytics refused while over, redirects unaffected).

## Impact

- **API** (`api/`): `EntitlementKey` and its usage counting, route create/bulk-create checks under the owner lock, a new migration adding `suspended_by_plan` and `plan_order` to `routes`, reconcile and swap for routes, the served-status logic for suspended routes, a `POST /api/v1/routes/{id}/swap` endpoint, monthly click usage read from click-aggregator, and the gate on clickstream and conversion analytics endpoints.
- **Dashboard** (`ui/dashboard`): new labels and usage on the plan card, locked route creation, and an upgrade state for analytics views.
- **Redirect and workers**: unchanged. Suspended routes reach click-router as blocked routes through the existing propagation. Click counts come from the existing click-aggregator API.
- **Data**: migration only. No backfill is needed beyond initialising `plan_order` from `created_at`.
