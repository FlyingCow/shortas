# Design

## Context

The landing page (`ui/landing`) is a Create React App single page built from section components (`Hero`, `Features`, `OpenSource`, ...). Each has its own CSS file and a `*.test.tsx` written with Testing Library. Runtime settings reach the page through `env.js`: `entrypoint.sh` writes `window.__APP_ENV__` from the container environment, and `config/runtimeEnv.ts` reads it, falling back to build-time `process.env`.

The Free and Pro plans live in the API database. The migrations `20240110000000_plans.sql`, `20240111000000_plan_route_click_limits.sql` and `20240112000000_plan_mcp.sql` seed their values and label them as placeholders. No unauthenticated endpoint exposes the plans.

## Goals / Non-Goals

**Goals:**
- A pricing section that matches the page's existing look and component conventions.
- A sales address set per deployment, so a self-hosted copy of the landing page never points at our sales inbox by accident.

**Non-Goals:**
- Keeping the displayed limits in sync with the database automatically.
- Analytics or tracking on the pricing CTAs.

## Decisions

**Hard-code the plan values in the component.** The three options sit in a typed array in `Pricing.tsx`, and a comment names the seed migrations they mirror.
- *Alternative:* a new public `GET /plans` endpoint fetched by the landing page. That keeps the numbers in sync, but it adds an API surface, a loading and error state, and a CORS path to a static marketing page. It would also need a rule for which plans are public, since admins can create plans that aren't for sale. It isn't worth that while there are only two plans, and the landing page often runs without the API in front of it.
- The Dedicated option exists only in the landing page. It is not a row in `plans`, and an admin sets up a dedicated customer by hand.

**Add `getSalesEmail()` to `runtimeEnv.ts`, defaulting to `sales@shortas.work`.** It follows the same pattern as `getDashboardUrl()`. `entrypoint.sh` gains a `REACT_APP_SALES_EMAIL` line in `env.js`, and the compose files that already pass `REACT_APP_DASHBOARD_URL` get the new variable. The CTA is `mailto:<address>?subject=Shortas%20Dedicated%20instance`, so incoming mail is easy to sort.
- *Alternative:* hard-code the address. It's simpler, but every self-hosted copy would advertise our inbox.

**Dedicated card copy uses only claims the product supports today:** a single-tenant instance on its own infrastructure (the Terraform in `infra/`), limits sized to the customer (per-plan or per-user values, including unlimited), custom domains with automatic TLS, and direct support. It does not mention SSO, because none exists.

**Place the section between `HowItWorks` and `Stats`.** By then the visitor has seen the features and the open-source pitch, so the self-host note under the cards points back to content they have already read. The header gets a "Pricing" link after "Open Source", using the same `onClick` handler that closes the mobile menu.

## Risks / Trade-offs

- [The displayed limits drift from the database when someone tunes the placeholder seeds] → The component comment names the migrations, and the doc comment on `EntitlementKey` in `api/src/domain/entities/plan.rs` points back at `Pricing.tsx`. The pointer can't go in the migrations: sqlx checksums applied migration files, so editing even a comment makes existing databases refuse to start.
- [Visitors click "Start free" on Pro expecting to pay and find no upgrade path] → The Pro card says "Start on Free and upgrade from the dashboard". The dashboard already shows upgrade hints at limits.
- [A `mailto:` does nothing for visitors with no mail client] → The address is also shown as text on the card, so it can be copied.

## Migration Plan

This is a static frontend change. Deploying it rebuilds the landing image. An empty or unset `REACT_APP_SALES_EMAIL` falls back to the default, so existing deployments need no config change. To roll back, redeploy the previous image.
