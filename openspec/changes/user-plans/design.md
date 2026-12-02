# Design

## Context

- Identity comes from Keycloak JWTs. The `users` table is a local copy upserted from validated tokens in `presentation/middleware/auth.rs` (re-upserted at most every `USER_DIRECTORY_TTL`). The only role the API checks is the realm role `admin` (`UserProfile::is_admin`).
- Ownership is split. `route_domains.owner_id` and `certificates.owner_id` point at a user. Routes and conversions belong to a workspace. A workspace has exactly one `Owner` membership, set when it is created; that role cannot be assigned later (`controllers/workspaces.rs`). `WorkspaceRepository::get_owner_user_id` already exists. Every user gets a personal workspace through `create_system_workspace`.
- Conversion effects already reach the redirect through two paths. `put_conversion` sends `active`, and the aggregator accepts events only for active conversions. The `route_coverage` SQL computes `route_properties.track_conversions` from conversions in `Activating`/`Active`, and `coverage_sync` delivers rows whose computed and sent values differ.
- A route's stored `status` (`Active` / `Blocked(reason)`) is shared by safety checks (`apply_safety_status`) and the user's `unblock`. It is sent to click-router with the route (`propagate_route`, `bulk_upsert`), and click-router serves `Blocked` routes through `BlockedModule`.
- There are no existing users, so the migration needs no backfill.

## Goals / Non-Goals

**Goals:**
- One place that answers "what is owner O entitled to, and how much do they use".
- Suspension and restoration that are idempotent and safe to re-run at any time.
- No plan awareness in `redirect/` or `workers/`.

**Non-Goals:**
- Caching entitlements. Checks run on write paths only, and each is a few indexed queries.
- An admin UI. Admin operations are API endpoints only in this change.

## Decisions

### Data model

```
plans(id, key UNIQUE, name, price_cents NULL, currency NULL,
      interval NULL, is_default, created_at, updated_at)
  -- partial unique index: one row WHERE is_default
plan_entitlements(plan_id, key, value JSONB, PRIMARY KEY(plan_id, key))
user_entitlement_grants(user_id, key, value JSONB, created_by, created_at,
      PRIMARY KEY(user_id, key))
users.plan_id NOT NULL REFERENCES plans(id)

route_domains, workspaces, user_workspaces, conversions:
  + suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE
  + plan_order TIMESTAMPTZ NOT NULL  -- initialised to created_at/joined_at
```

The `value` is JSON (`true`/`false`, a number, or `null` for unlimited) and is checked against the key's kind in code. Keys are a Rust enum (`EntitlementKey`) with a `kind()`. Unknown keys are rejected at the API boundary and ignored when read, so removing a key later is safe. *Alternative:* one column per key on `plans`. Rejected because every new key would need a migration on two tables (plans and grants).

The migration seeds a `free` plan (default) and a `pro` plan. Their values are placeholders to tune before launch.

### Resolution

`EntitlementService::resolve(owner_id) -> Entitlements` loads the owner's plan values, overlays grants (a grant replaces the plan value), and fills missing keys with the most restrictive value. `for_workspace(workspace_id)` resolves `get_owner_user_id`, then calls `resolve`. `usage(owner_id)` counts:

- `custom_domains`: `route_domains` where `owner_id = O AND NOT is_shared`
- `workspaces`: workspaces where O is `Owner`, excluding the personal workspace
- `workspace_members`: per workspace, non-Owner memberships plus pending invitations

Checks return `ApiError::UpgradeRequired { key, value, usage }`, mapped to HTTP 402 with a stable `code: "upgrade_required"`. *Alternative:* 403. Rejected because the dashboard needs to tell an upgrade apart from a permission problem without parsing the message.

To stop two concurrent creates both passing a check, each limit check and its insert run in one transaction holding `pg_advisory_xact_lock` on a hash of the owner id.

### Reconciliation

`PlanEnforcementService::reconcile(owner_id)` is the only code that sets or clears `suspended_by_plan`:

```
for each limited kind K (domains, workspaces, memberships per workspace):
    rows   = O's resources of kind K ORDER BY plan_order
    keep   = first limit(K) rows          (all, if unlimited)
    set suspended_by_plan = NOT in keep    (only rows whose value changes)
for conversions:
    set suspended_by_plan = NOT entitled(conversions) on all of O's workspaces' conversions
emit side effects for rows that changed (below)
```

It is triggered by an outbox message `ReconcileEntitlements { owner_id }`, written in the same transaction as any plan assignment or grant change. Changing a plan's own values enqueues one message per user on that plan. The outbox gives retries and the 5-minute bound. Reconcile is idempotent, so retries and duplicate messages are harmless. *Alternative:* reconcile inline in the admin request. Rejected because a failed propagation would leave the plan saved and the effects only half applied.

### Ordering and swap

"Oldest first" means ascending `plan_order`, which starts as the creation time. A swap of suspended A with active B **exchanges their `plan_order` values** in one transaction, then runs reconcile for the owner. The choice is then simply the ordering, so it persists through later plan changes without extra state. *Alternative:* a separate "pinned" flag. Rejected because pins can outnumber the limit and need their own conflict rules.

### Side effects in the existing paths

- **Conversions**: `route_coverage` adds `AND NOT c.suspended_by_plan`, and `put_conversion` sends `active = status == Active && !suspended_by_plan`. Reconcile marks affected conversions for redelivery through the existing conversion delivery path and calls `coverage_sync.notify()`. `status` is never touched.
- **Domains**: the route's stored `status` is left alone. `propagate_route` and `bulk_upsert` send an *effective* status of `Blocked(Reasoned("plan"))` when the route's domain is suspended. A domain whose flag changes enqueues `SyncDomainRoutes { domain_id }`, which re-sends all of its routes in batches. This keeps a user's `unblock` from lifting a plan suspension, and keeps a restore from wiping a safety block.
- **Workspaces**: API only. The route, conversion and invitation write paths check `workspace.suspended_by_plan`. Routes keep redirecting.
- **Memberships**: `get_membership` and `user_has_access` treat suspended memberships as no access. The member's workspace list shows the workspace as suspended rather than hiding it.

### Default plan assignment

`UserRepository::upsert` sets `plan_id` from the default plan on insert only (`ON CONFLICT ... DO UPDATE` leaves `plan_id` alone). Personal workspace creation is exempt from the `workspaces` check.

### API surface

- `GET /api/v1/user/plan`: plan, resolved entitlements, usage, suspended counts.
- `GET /api/v1/workspaces/{id}/entitlements`: the Owner's resolved entitlements, for any member.
- `POST /api/v1/{domains|workspaces}/{id}/swap` and `POST /api/v1/workspaces/{id}/members/{user_id}/swap` with `{ "with": <active id> }`: Owner only.
- Admin (`is_admin`): CRUD `/api/v1/admin/plans`, `PUT /api/v1/admin/users/{id}/plan`, `PUT|DELETE /api/v1/admin/users/{id}/grants/{key}`.

## Risks / Trade-offs

- [A reconcile for an owner with many domains re-sends many routes] → batch `SyncDomainRoutes` through `bulk_upsert`, which already exists. Plan changes are rare admin actions.
- [Editing a popular plan's values fans out one message per user] → acceptable at the current scale. Revisit with a batched job when user counts grow.
- [The effective blocked status means click-router can disagree with the stored route status] → the dashboard shows the domain's suspension next to the route status. Stored status keeps meaning "user/safety state" only.
- [Suspended members lose access with no warning] → the grace period and notifications are deferred to the billing change. Admins change plans deliberately until then.
- [Advisory locks serialize one owner's creates] → negligible contention per owner.

## Migration Plan

1. Migration creates the plan tables, seeds `free` (default) and `pro`, adds `users.plan_id NOT NULL` (no rows exist), and adds the `suspended_by_plan` and `plan_order` columns.
2. Deploy the API. Redirect and workers are unchanged.
3. Rollback: redeploy the previous API. The new columns are ignored by old code, and routes re-sent with a plan block keep it until reconciled or re-sent. Before rolling back, set every user to an unlimited plan and let reconcile clear the suspensions.

## Open Questions

- Seed values for `free` and `pro` (limits and prices). These only change migration data.
- Whether certificate renewal (cert-bot) should skip suspended domains. Routes are blocked either way. Skipping renewal only saves issuance and could be added later without changing these specs.
