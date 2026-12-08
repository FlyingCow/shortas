# Proposal

## Why

Shortas has Free and Pro plans with real limits and a 9 EUR/month price on the landing page, but nobody can pay: an admin has to move each user to Pro by hand. Letting users subscribe to Pro on their own through Polar turns the existing plan system into revenue. Because Polar is the merchant of record, it also handles EU VAT and other sales tax.

## What Changes

- Users can subscribe to Pro monthly through Polar's hosted checkout, started from the dashboard or from the landing page's Pro option.
- The Polar subscription sets the user's plan: Pro while the subscription gives access (active, cancelled until the end of the paid period, or past due while Polar retries payment), and back to the default plan when Polar revokes it. Downgrades go through the existing suspension and reconcile logic.
- Polar webhooks are verified and handled idempotently. The system applies the subscription's current state rather than relying on the order events arrive in.
- Users manage their subscription (cancel, change card, invoices) in Polar's customer portal, linked from the dashboard plan card. The plan card shows whether the subscription renews or ends, and on which date.
- Billing is off unless Polar is configured. Self-hosted deployments behave exactly as today.
- **BREAKING (spec)**: a plan's price is no longer always informational. When billing is configured, the plan that a Polar product is linked to can be paid for. A user's plan can now change through their subscription as well as by an admin. Admin-assigned plans can be overwritten by the next subscription event, so grants stay the lasting override.
- **BREAKING (spec)**: on the landing page, Pro's call to action changes from "Start free" to a purchase call to action. It sends the visitor to the dashboard with an upgrade intent, which leads to checkout after sign-in.
- Out of scope: yearly billing, paid plans other than Pro, Dedicated self-checkout, usage-based billing, in-app plan switching between paid plans, and refunds or proration handled by Shortas.

## Capabilities

### New Capabilities
- `billing`: paid subscriptions through Polar. Covers configuration and the off-by-default switch, linking Polar products to plan keys, checkout, the upgrade intent after sign-in, webhook verification and state sync, subscription status on the plan card, and the customer portal.

### Modified Capabilities
- `plan-entitlements`: a plan's price can be charged when billing is configured. A user's plan can be set by their subscription as well as by an admin, and the subscription takes precedence.
- `landing-pricing`: Pro's call to action leads to buying Pro (dashboard with an upgrade intent) instead of "Start free", and the "no checkout" restriction is relaxed to "no payment details on the landing page".

## Impact

- **API** (`api/`): new billing settings in `settings.rs` and `api/config/*.toml`; new endpoints for checkout, customer portal and the Polar webhook (unauthenticated and signature-checked); a new `subscriptions` table and migration; a Polar REST client (no SDK: HTTP plus Standard Webhooks HMAC verification); plan changes go through the existing `set_user_plan` and its reconcile.
- **Dashboard** (`ui/dashboard/`): `plans/PlanCard.tsx` gets Upgrade, Manage billing and the renewal or end date; an `upgrade=pro` intent survives Keycloak sign-in and starts checkout; billing controls are hidden when billing is off.
- **Landing** (`ui/landing/`): `Pricing.tsx` Pro call to action and link.
- **External**: a Polar organization (sandbox and production), the Pro product, a webhook endpoint and secret, and an access token, all held as deploy-time secrets.
- **Specs**: `plan-entitlements` and `landing-pricing` change; `plan-enforcement` is unchanged because downgrades reuse it as it is.
