# Proposal

## Why

The landing page presents Shortas only as open-source software to self-host. It never says that a hosted service exists or what it costs. The backend already enforces a Free and a Pro plan, so visitors should be able to compare the hosted options and see how to start or get in touch.

## What Changes

- Add a pricing section to the landing page (`#pricing`) with three hosted options:
  - **Free**: the seeded Free plan's limits. The CTA goes to the dashboard.
  - **Pro**: 9 EUR per month and the seeded Pro plan's limits. The CTA "Start free" goes to the dashboard, because users cannot buy Pro themselves yet.
  - **Dedicated**: a single-tenant managed instance with custom pricing. The CTA "Contact sales" opens a `mailto:` to the sales address.
- Add a line under the options saying that self-hosting stays free under the MIT license, linking to the Open Source section.
- Add a "Pricing" link to the header navigation.
- Make the sales email address a runtime setting (`REACT_APP_SALES_EMAIL`, default `sales@shortas.work`), injected the same way as `REACT_APP_DASHBOARD_URL`.

Out of scope: payments or checkout, self-serve plan upgrades, a public plans API, and any change to plans, entitlements or their enforcement.

## Capabilities

### New Capabilities
- `landing-pricing`: how the public landing page presents the hosted plans, their limits, prices and calls to action, and the self-hosting alternative.

### Modified Capabilities
<!-- None: plan-entitlements and plan-enforcement are unchanged. -->

## Impact

- `ui/landing/src`: a new `Pricing` component, its stylesheet and its tests. `App.tsx`, `Header.tsx` and `config/runtimeEnv.ts` change.
- `ui/landing/entrypoint.sh`: writes `REACT_APP_SALES_EMAIL` into `env.js`.
- Compose files that set the landing environment (`ui/docker-compose.yml`, `infra/hetzner/docker-compose.app.yml`, `infra/hetzner-budget/docker-compose.yml`) can set the new variable.
- The plan values shown are copied from the seed migrations. If someone tunes those placeholders, the landing copy has to be updated by hand.
