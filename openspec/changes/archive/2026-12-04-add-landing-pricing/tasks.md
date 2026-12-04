# Tasks

## 1. Sales address setting

- [x] 1.1 Add `REACT_APP_SALES_EMAIL` to the `Window['__APP_ENV__']` type and a `getSalesEmail()` in `ui/landing/src/config/runtimeEnv.ts` that falls back to `sales@shortas.work` when unset or empty. Verify with a test that covers the default, a runtime `env.js` value and a build-time value.
- [x] 1.2 Write `REACT_APP_SALES_EMAIL` into `env.js` in `ui/landing/entrypoint.sh` using `escape_js`. Verify that running the script's `env.js` generation with the variable set produces the expected line.
- [x] 1.3 Pass `REACT_APP_SALES_EMAIL` (defaulting to `sales@shortas.work`) in `ui/docker-compose.yml`, `infra/hetzner/docker-compose.app.yml` and `infra/hetzner-budget/docker-compose.yml`, and list it in `ui/landing/README.md`. Verify `docker compose config` shows the variable for the landing service.

## 2. Pricing section

- [x] 2.1 Create `ui/landing/src/components/Pricing.tsx` with a typed array of the three options (Free, Pro, Dedicated), with values copied from the seed migrations and a comment naming them. Verify a `Pricing.test.tsx` asserts each option's price and limits as listed in the spec.
- [x] 2.2 Wire the CTAs: Free "Get started" and Pro "Start free" go to `getDashboardUrl()`, and Dedicated "Contact sales" goes to `mailto:<getSalesEmail()>?subject=Shortas%20Dedicated%20instance`, with the address also shown as text. Verify tests assert each `href`, the visible address and that a configured address replaces the default.
- [x] 2.3 Add the "Most popular" badge to Pro only, and the self-host note under the cards linking to `#open-source`. Verify tests assert exactly one badge and the note's link.
- [x] 2.4 Style `Pricing.css` with the existing section classes (`section`, `section-eyebrow`, `section-title`, `btn`), three columns on wide screens and stacked below the existing 900px breakpoint. Verify visually with `npm start` at desktop and phone widths that there is no horizontal scroll.
- [x] 2.5 Add a doc comment on `EntitlementKey` in `api/src/domain/entities/plan.rs` pointing at `Pricing.tsx`, leaving the migrations untouched (sqlx checksums applied files). Verify `git diff` touches only comment lines in `plan.rs`, no migration changed, and `cargo check -p api` passes.

## 3. Page wiring

- [x] 3.1 Render `<Pricing />` between `HowItWorks` and `Stats` in `App.tsx`. Verify `App.test.tsx` finds the `#pricing` section.
- [x] 3.2 Add a "Pricing" nav link to `#pricing` after "Open Source" in `Header.tsx`, closing the mobile menu on click. Verify `Header.test.tsx` asserts the link's `href` and that clicking it closes the mobile menu.

## 4. Integration check

- [x] 4.1 Run `npm test -- --watchAll=false` and `npm run build` in `ui/landing`. Both pass.
- [x] 4.2 Build and run the landing container with and without `REACT_APP_SALES_EMAIL`. Verify "Contact sales" uses the configured address and the default respectively, and that the header link scrolls to the section.
