# Design

## Context

See proposal.md for motivation. Current state that shapes the approach:

- `plans` already carries `price_cents`, `currency` and `billing_interval`, marked informational. `users.plan_id` is the single place a plan is set, and `PlanRepository::set_user_plan` already queues a `ReconcileEntitlements` outbox message. That message drives `apply_suspensions`, so a downgrade suspends resources and an upgrade restores them, within 5 minutes and including the redirect service.
- `users.id` is the Keycloak `sub`. The API is Salvo, with public routes (health, shared domains, public invitations) mounted outside the `jwt_auth` hoop.
- `reqwest`, `hmac`, `sha2` and `base64` are already workspace dependencies. Polar has no Rust SDK.
- Shortas is MIT and self-hostable, so billing must not be required to run it.

## Goals / Non-Goals

**Goals:**
- One writer path for plan changes. Billing calls the same `set_user_plan` an admin does, so suspension and reconcile behave identically.
- Webhook handling that is correct under retries, duplicates and reordering.
- No Polar identifiers in the plan model, and no billing code paths active unless configured.

**Non-Goals:**
- A generic multi-provider billing abstraction. A thin Polar module is enough; if a second provider ever comes, extract the abstraction then.
- Mirroring Polar's orders, invoices or customers locally beyond what the plan card needs.
- Admin UI for subscriptions. Admins use Polar's dashboard.

## Decisions

### 1. Configuration gates everything
Add an optional `billing.polar` section to `Settings`:

```toml
[billing.polar]
api_url = "https://sandbox-api.polar.sh"   # https://api.polar.sh in production; requests pin Polar-Version
access_token = "..."                        # secret, from env
webhook_secret = "..."                      # secret, from env
success_url = "https://app.shortas.work/settings?checkout={CHECKOUT_ID}"
[billing.polar.products]
pro = "<polar product uuid>"                # plan key -> product id
```

Billing counts as configured only when `access_token` is non-empty. Compose files pass every `APP__BILLING__POLAR__*` variable, empty when unset, so an empty token means billing is off, and an empty product id links no plan. The `billing-sync` worker runs with `restart: on-failure`, because it exits successfully when billing is off. When billing is off, the billing controller is not mounted (so its routes are 404), and `GET /user/plan` reports `billing: { enabled: false }` so the dashboard hides billing controls. At startup the API checks that every plan key in `products` exists in `plans`. If one doesn't, it logs an error and disables checkout for that key instead of refusing to start.

*Alternative considered:* a `polar_product_id` column on `plans`. Rejected because sandbox and production need different IDs for the same plan, which config already handles per environment, and because it would bake a provider into the plan model.

### 2. Data model
New migration:

```
subscriptions
  user_id              TEXT PK  -> users(id)
  provider             TEXT     'polar'
  customer_id          TEXT     Polar customer id
  subscription_id      TEXT     Polar subscription id (latest one that matters)
  product_id           TEXT
  status               TEXT     raw Polar status (active, past_due, canceled, revoked, ...)
  current_period_end   TIMESTAMPTZ
  cancel_at_period_end BOOLEAN
  synced_at            TIMESTAMPTZ
```

One row per user, keyed by user. A user has at most one subscription that gives access, and the plan card only needs the current one. A user who never had a subscription has no row. Spec `billing` uses "no subscription" to mean an admin's assignment is left alone.

### 3. Tying Polar to a user: external customer id
Checkout is created with `external_customer_id = users.id`. Polar then carries our user id on the customer, so webhooks and portal sessions can be resolved without our own lookup table. It also means the customer link can't be broken by someone paying with a different email.

### 4. Webhook handling: verify, re-fetch, apply
`POST /api/v1/billing/polar/webhook` is a public route outside `jwt_auth` and outside the per-user rate limiter.

1. Verify the Standard Webhooks signature (`webhook-id`, `webhook-timestamp`, `webhook-signature`) with HMAC-SHA256 over `id.timestamp.body`, reject timestamps more than 5 minutes off, and compare in constant time. On any failure, respond 401 and change nothing.
2. Handle `subscription.*` events (and `customer.state_changed`, if subscribed). Read only the external customer id from the payload. Ignore other event types with a 2xx.
3. **Re-fetch** the customer's subscriptions from the Polar API and pick the one that gives access. In Polar a subscription cancelled at period end keeps status `active` with `cancel_at_period_end = true` until it ends, then becomes `canceled` (or `unpaid` after failed retries), so the spec's rule maps to status `active`, `trialing` or `past_due`. If several give access, use the latest started. If none does, use the most recent subscription.
4. In one transaction: upsert `subscriptions`, then call `set_user_plan` with the linked plan, or the default plan if nothing gives access. Skip the plan write if it's unchanged, so duplicate deliveries don't queue repeat reconciles.
5. Respond 2xx only after the commit. Any error returns 5xx so Polar retries.

Because the payload is used only to find which user to sync, duplicate and out-of-order deliveries all converge on Polar's current state. That's the order-independence the spec requires, with no need to compare event versions.

*Alternative considered:* applying each event's payload directly with a `modified_at` guard. It saves one API call per event, but replays and the "cancelled but still paid" window become ordering-sensitive. Webhook volume is tiny, so the extra call is worth it.

### 5. Checkout and portal endpoints (authenticated)
- `POST /api/v1/billing/checkout { plan: "pro" }` returns `{ url }`. It refuses with 409 if the user already has a subscription that gives access, and with 422 if the plan has no linked product. It creates a Polar checkout with the product, `external_customer_id` and `success_url`.
- `POST /api/v1/billing/portal` returns `{ url }`. It creates a Polar customer session by external customer id and returns the portal URL. It returns 404 if the user has no `subscriptions` row.
- `GET /user/plan` gains a `billing` block: `enabled`, `purchasable` (plan keys), and `subscription { status, plan_key, current_period_end, cancel_at_period_end }` or null.

### 6. Returning from checkout
`success_url` points at the dashboard `/settings` page, where the plan card lives, with the checkout id. The webhook can arrive after the user does. The dashboard shows a "Confirming payment…" state and polls `GET /user/plan` every few seconds for up to about a minute, until the plan is Pro. To avoid depending only on the webhook, `GET /user/plan?sync=1` triggers the same re-fetch-and-apply as the webhook, rate-limited per user.

### 7. Upgrade intent across Keycloak sign-in
The landing page links to `<dashboard>/?upgrade=pro`. On load, the dashboard stores the intent in `sessionStorage` before any auth redirect, then clears it and acts on it once authenticated and `billing.enabled` is true: it calls checkout and sets `window.location` to the returned URL. If checkout returns 409 (already subscribed), it lands on the plan card instead. An unknown plan or disabled billing drops the intent silently. Storing the intent avoids depending on Keycloak preserving query strings through registration.

### 8. Admin precedence
Nothing extra is needed. The webhook calls `set_user_plan` unconditionally for users with a subscription row, so an admin's change lasts until the next sync. The admin plan UI shows a note when the user has a subscription ("Plan is managed by billing; use a grant for a lasting override").

### 9. Re-sync in a new `billing-sync` worker
A new `workers/billing-sync` binary runs the safety-net re-sync on an interval (daily by default, configurable). It selects users whose `subscriptions` row is not in a final state, or whose `current_period_end` has passed, and runs the same re-fetch-and-apply service as the webhook. It depends on the `api` crate as a library, the way `notification-worker` already does, so the sync logic, Polar client and `set_user_plan` have one implementation. It reads the same `billing.polar` settings and exits cleanly, doing nothing, when they are absent, so self-hosted compose files can include it or leave it out.

*Alternative considered:* a tokio interval inside the API. Rejected because every API replica would run it unless leader election was added, and a separate process keeps Polar API traffic and its failures out of the request-serving process.

## Risks / Trade-offs

- [Polar's webhook signing key depends on when the endpoint was created: a standard `whsec_` base64 key for endpoints created from 8 Sept 2026, the raw secret string's bytes for older ones.] → Verification tries both keys, as Polar's SDKs do. A real sandbox delivery is added as a test fixture (task 8.1).
- [The webhook is missed or the endpoint is down for longer than Polar keeps retrying.] → `?sync=1` on return, plus the `billing-sync` worker (Decision 9).
- [A refund or chargeback revokes access mid-period, so the user drops to Free and resources get suspended.] → This is intended. Suspension is reversible and the user's choices (swaps) are kept.
- [Polar is down when a user clicks Upgrade.] → Checkout returns 502 and the dashboard shows a retry message. Existing subscribers are unaffected, because plans are read from our database.
- [Merchant-of-record fees are higher than Stripe's.] → Accepted in exchange for Polar handling VAT and sales tax. Revisit if volume grows.
- [An admin comp is silently overwritten.] → The admin UI note (Decision 8) points admins to grants.

## Migration Plan

1. Ship the migration and code with billing unconfigured. Behavior is unchanged everywhere.
2. In Polar sandbox: create the organization, the Pro product (9 EUR/month), a webhook pointing at staging, and a token. Configure staging and run the full flow, including cancel, revoke and a failed card.
3. In production, configure Polar and deploy the dashboard. Deploy the landing change ("Get Pro") last, so its link never points at a dashboard without billing.
4. Rollback: remove the `billing.polar` config. Endpoints disappear, plans stay as they were last set, and admins can manage plans as before. Existing subscriptions keep charging in Polar until cancelled there, so communicate before rolling back.

Users already on Pro through an admin assignment have no `subscriptions` row and are left alone (spec `billing`, "Admin assignment without a subscription").
