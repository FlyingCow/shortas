# Tasks

## 1. Settings and data model

- [x] 1.1 Add an optional `billing.polar` section to `api/src/settings.rs` (api_url, access_token, webhook_secret, success_url, products map of plan key to product id), with secrets readable from env; verify with a settings unit test that it is `None` when absent and parses a full example
- [x] 1.2 Add commented-out `[billing.polar]` examples to `api/config/development.toml` and `production.toml` that point at Polar sandbox and production; verify the API still starts with the section absent (`cargo run -p api` reaches the health check)
- [x] 1.3 Add a migration creating the `subscriptions` table (design Decision 2) and verify it applies cleanly with `sqlx migrate run` on a fresh database and on one with existing users
- [x] 1.4 Add a `Subscription` entity and a `SubscriptionRepository` trait plus a Postgres implementation (get by user, upsert, list due for resync), with a mock behind the `mocks` feature; verify with repository tests for upsert idempotency and the due-for-resync query

## 2. Polar client and access rule

- [x] 2.1 Implement a thin Polar REST client in `api/src/infrastructure` (create checkout with product, external customer id and success URL; create customer session by external customer id; list a customer's subscriptions by external customer id) using `reqwest`; verify with tests against a local mock HTTP server covering success, 4xx and 5xx
- [x] 2.2 Implement the "gives access" rule and the selection of the current subscription (status `active`, `trialing` or `past_due`, where cancelled-at-period-end stays `active`; latest wins; otherwise the most recent) as a pure function; verify with unit tests for each status and for multiple subscriptions
- [x] 2.3 Implement Standard Webhooks verification (HMAC-SHA256 over `id.timestamp.body`, 5-minute timestamp tolerance, constant-time compare, multiple `v1,` signatures, trying both the `whsec_` base64 key and the legacy raw-secret key); verify with unit tests for valid, tampered body, wrong secret, stale timestamp and missing headers

## 3. Billing sync service

- [x] 3.1 Implement `BillingService::sync_user(user_id)`: fetch the customer's subscriptions from Polar, select the current one, and in one transaction upsert `subscriptions` and call `set_user_plan` with the linked plan, or the default plan when nothing gives access, skipping the write when the plan is unchanged. Verify with service tests using mocks for: activation, cancelled within period, past_due, revoked, unknown product (plan unchanged, logged), and a repeated sync queuing no second reconcile
- [x] 3.2 Verify the out-of-order and admin-precedence scenarios of spec `billing`: after a revocation, a sync triggered by an older activation event leaves the user on the default plan; an admin's change on a subscribed user is overwritten by the next sync; a user without a subscription row is never touched. Do this with service tests
- [x] 3.3 Validate the configured plan keys against `plans` at startup and disable checkout for unknown keys with an error log; verify with a test that a misconfigured key logs and is excluded from `purchasable`

## 4. API endpoints

- [x] 4.1 Add `POST /api/v1/billing/polar/webhook` as a public route outside `jwt_auth` and the user rate limiter. It verifies the signature (401 on failure), handles `subscription.*` and `customer.state_changed` by syncing the external customer id, returns 2xx for other events, and returns 5xx when the sync fails. Verify with controller tests for each branch
- [x] 4.2 Add an authenticated `POST /api/v1/billing/checkout { plan }`, which returns `{ url }`, 409 when a subscription already gives access, 422 for a plan with no linked product and 502 when Polar fails; verify with controller tests
- [x] 4.3 Add an authenticated `POST /api/v1/billing/portal`, which returns `{ url }`, or 404 without a subscription row; verify with controller tests
- [x] 4.4 Mount the billing controller only when `billing.polar` is configured; verify with a router test that all three billing routes return 404 when unconfigured
- [x] 4.5 Extend `GET /user/plan` with a `billing` block (`enabled`, `purchasable`, `subscription`) and support `?sync=1`, rate-limited per user, which calls `sync_user` first; verify with controller tests for enabled, disabled and sync behaviour
- [x] 4.6 Add an admin plan view hint when the user has a subscription ("managed by billing; use a grant for a lasting override") in the `plan_admin` response; verify with a controller test that the flag is present only for subscribed users
- [x] 4.7 Update the OpenAPI annotations for the new endpoints and fields and document billing configuration and the webhook URL in `api/README.md`; verify that the generated OpenAPI document lists the endpoints

## 5. billing-sync worker

- [x] 5.1 Scaffold `workers/billing-sync` (clap args, config loading, tracing with Loki, following `notification-worker`), depending on the `api` crate, and add it to the workspace members; verify that `cargo build -p billing-sync` succeeds
- [x] 5.2 Implement the loop: on each interval (default daily, configurable), list users due for resync and call `sync_user` for each, logging failures per user without stopping the run; exit cleanly with an info log when `billing.polar` is absent. Verify with tests using mocks for a mixed batch with one failing user, and for the unconfigured exit
- [x] 5.3 Add a Dockerfile and config files, register the image in `.github/workflows/docker-publish.yml`, and add the service to `infra/hetzner/docker-compose.app.yml` and `infra/hetzner-budget/docker-compose.yml` with the Polar secrets in the `.env.example` files; verify that `docker build` succeeds and `docker compose config` validates
- [ ] 5.4 Decide whether the AWS terraform (`infra/aws`) gets the worker now or is left out, and record that in the PR description; verify that the decision is stated there

## 6. Dashboard

- [x] 6.1 Extend the plan types and API service in `ui/dashboard/src/services` with the `billing` block and the checkout and portal calls; verify with service unit tests
- [x] 6.2 Update `plans/PlanCard.tsx`: show an Upgrade to Pro action for Free users when billing is enabled; for subscribers, show renews on or ends on with the date and a Manage billing action; show a past-due prompt to update the payment method; show no billing controls when billing is disabled. Verify with component tests for each state
- [x] 6.3 Handle the return from checkout on `/settings?checkout=…`: show "Confirming payment…", call `GET /user/plan?sync=1`, and poll until the plan changes or about a minute passes, then show a fallback message. Verify with a component test using fake timers
- [x] 6.4 Handle the `?upgrade=<plan>` intent: store it in `sessionStorage` before any auth redirect; after sign-in with billing enabled, start checkout and redirect; on 409, go to the plan card; ignore it when billing is disabled or the plan is unknown. Verify with tests for each branch
- [x] 6.5 Make sure upgrade hints shown to members in another Owner's workspace do not offer checkout for the Owner's plan; verify with a test in the plan hints component
- [ ] 6.6 Check the plan card's billing states in dark mode and at mobile width (per spec `dashboard-mobile-layout`); verify with screenshots in the PR

## 7. Landing page

- [x] 7.1 Change Pro's call to action in `ui/landing/src/components/Pricing.tsx` to "Get Pro", linking to `<dashboard>/?upgrade=pro`; update `Pricing.test.tsx` for the new label and link and keep the Free and Dedicated assertions; verify that the landing tests pass

## 8. End-to-end verification in Polar sandbox

- [ ] 8.1 Create the sandbox organization, a Pro product at 9 EUR/month, a webhook pointing at staging and an access token; configure staging and verify that a real sandbox webhook passes signature verification, then save it as a test fixture for task 2.3
- [ ] 8.2 Run the full flow on staging: landing "Get Pro", sign up, checkout with a test card, return, plan card shows Pro and the renewal date. Cancel in the portal (Pro stays, with an end date), revoke (drops to Free, over-limit resources suspended within 5 minutes), and a failed renewal card (past due shown, Pro kept). Record the results in the PR
- [ ] 8.3 Run a deployment with no billing config and verify that no billing UI or endpoints exist and admin plan assignment works as before

## Workflow follow-up

- Production rollout per design.md Migration Plan: configure Polar, deploy the API, worker and dashboard, then deploy the landing change last.
- Archive the change after review and rollout, and check that the `billing`, `plan-entitlements` and `landing-pricing` main specs read correctly.
