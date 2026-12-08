# Design

## Context

The `shortas` login theme (`parent=keycloak`) overrides only `login.ftl` and `template.ftl`. Every other page renders Keycloak's base markup inside our template and is styled by the PatternFly overrides at the end of `login.css`. Two of those choices cause the registration bugs:

- `login.css` sets a global `label { display: block }`. Base `userProfileFormFields.ftl` outputs the required `*` as a bare text node after the `<label>` in the label wrapper, so the marker wraps to its own line.
- `login.js` runs on every page and focuses `#username`, or else `#password`. With `registrationEmailAsUsername: true` the register page has no `#username`, so focus lands on the password field. Its submit spinner and blur validation also only work on `#kc-form-login` and `.shortas-form-input`.

The account theme (`parent=keycloak.v3`) loads a 42-line `account.css` that recolours only buttons, links and the active nav item. There is no admin theme. `realm-export.json` is imported with `--import-realm`, which skips realms that already exist. A realm-setup container runs `mcp-setup.sh` and `profile-setup.sh` on every start in `infra/custom` and `infra/hetzner-budget`.

In the dashboard, `.container` is `max-width: 1400px; margin: 0 auto`. AI assistants and Settings override `maxWidth` inline (820px and 720px), which centres a narrow box. The route form uses `.rf-input`: padding `0.5rem 0.75rem`, `radius-lg`, inherited line-height. The conversion editor uses `.form-control`: padding `0.5rem 1rem`, `radius-md`, a shadow, and Bootstrap's line-height of 1.5. The editor's dropdowns are `.app-select-trigger` buttons with their own sizing.

## Goals / Non-Goals

**Goals:**
- Fix the sign-in page bugs by changing the shared template, CSS and JS, without copying Keycloak's per-page FTL files where we can avoid it.
- Make the branding of the account and admin consoles survive Keycloak upgrades, by overriding stable surface classes and theme properties rather than PatternFly's internal variable chains.
- Fix dashboard alignment and control sizing in shared CSS, so later pages get the right result by default.

**Non-Goals:**
- Rebuilding the account or admin console (no Keycloakify or custom React build).
- An email theme.
- Dark-mode support on Keycloak pages.
- Changing the dashboard's narrow-viewport behaviour (`dashboard-mobile-layout`).

## Decisions

**1. Fix the required marker in CSS, not by overriding `userProfileFormFields.ftl`.**
Make the label wrapper (`.pf-c-form__label` / `kcLabelWrapperClass` from the parent theme's properties) a flex row with a small gap, keeping labels inside it inline. Style the marker with the theme's error colour via the wrapper. The `*` is a bare text node, so the CSS can target the wrapper but not the asterisk itself.
*Alternative:* override `userProfileFormFields.ftl` to wrap `*` in a span. That works, but it copies a large, frequently changed base template we would then have to track across Keycloak upgrades. Use it only if the CSS fix fails at 360px.

**2. Make focus and submit handling in `login.js` apply to any form.**
On load, focus the first visible, enabled, empty `input` (text, email, password or tel, excluding hidden ones) in the page's main form. Drop the username/password special case. The login page then still focuses email or password, as before. Attach the busy state and the disable to every form's `[type=submit]`. Apply blur validation only to inputs marked `required` or `aria-required`, on any class.
*Alternative:* `autofocus` attributes in FTL overrides. Base pages don't set them consistently, and fixing that would mean overriding every page.

**3. Override FTL only for `login-config-totp.ftl`, and only if CSS can't fix it.**
The update-password and OTP-verify pages are short PatternFly forms that the existing override block styles. The configure-TOTP page's ordered list, QR image and app list need targeted CSS (`#kc-totp-settings`, `#kc-totp-secret-qr-code`, `#kc-totp-supported-apps`), which is the first choice. Override that one template only if its markup can't reach a clean layout.

**4. Brand the account console through `theme.properties`, plus a wider CSS layer.**
Set `logo=/img/shortas-logo.svg` (served from the theme's resources) and `logoUrl` in `theme.properties`. Extend `account.css` to cover the masthead, nav, page sections, form controls, cards and typography. Use the same font and colour tokens as `login.css`, copied as a small shared `:root` block, because Keycloak themes cannot import from each other's resources.

**5. Add a new `keycloak-theme-admin` theme (`parent=keycloak.v2`, `styles=css/admin.css`, `logo`) and set it from a setup script.**
Mount it at `/opt/keycloak/themes/shortas/admin`. Set `adminTheme: "shortas"` in `realm-export.json` for new environments. Also add `theme-setup.sh` to the realm-setup container, which PUTs `adminTheme` on both the `master` and `shortas` realms and skips realms already set. The script is needed because `--import-realm` never updates existing realms and the export doesn't include `master`. Keep the admin CSS deliberately light: masthead, logo, primary buttons, links, active nav.
*Alternative:* set the `KC_SPI_THEME_ADMIN_DEFAULT` environment variable. It covers new realms but not `master` in every version, and it hides the setting in the compose files, away from the other setup steps.

**6. Narrow pages: inner wrapper inside a plain `.container`.**
Add `.page-narrow { max-width: 820px; }` (no auto margins) in `DesignSystem.css`. AI assistants and Settings render `<div class="container"><div class="page-narrow">…`, and the inline `maxWidth` styles go away. The left edge then always matches other pages, including when the 1400px container centres on very wide screens.
*Alternative:* `margin-left: 0` on the narrow container. It aligns only while the viewport is under 1400px plus the sidebar, and above that it drifts left of the other pages.

**7. One control size, defined on `.form-control` and adopted by `.rf-input`.**
Before choosing values, measure the computed heights of `.form-control`, `.rf-input` and `.app-select-trigger` on the route form, conversion editor and Domains. The route form is the reference, because it is the form users compare against. Set `.form-control` to the route form's padding, radius and an explicit line-height, and make `.rf-input` share those values. Give the block dropdown trigger the same height. Dialog-scoped overrides (`.policy-editor`, `.inline-edit-form`) and `.form-control-sm` stay as they are.
*Alternative:* fix only the conversion editor with `.cv-form .form-control`. That's quicker, but Domains and Workspaces would keep a third size.

**8. The refresh button is the reload indicator.**
A shared `RefreshButton` (icon only, like the one route stats already had) sits after the period selector in the first control row under the title. While a page reloads data it already shows, the icon spins and the content dims via `.content-refreshing`. The fixed-position "Updating..." badges go away. The full `LoadingSpinner` is for first loads only, rendered inside `.container` so it centres in the same column on every page.
*Alternative:* keep a floating badge but put it in one place on all pages. It still covers content and sits far from the control the user just clicked.

**9. Email in the account console menu: change the console's token, not the console.**
The v3 account console names the user from its own token: first and last name when both are there, otherwise `preferred_username`, which is the email in this realm. `theme-setup.sh` removes the default `profile` scope from the `account-console` client and gives it its own `preferred_username` mapper. The console's pages read profile data from the account API, so only the menu changes. Other clients keep `profile`.
*Alternative:* override the `fullName` message. It only receives the first and last name, so it cannot show the email.

## Risks / Trade-offs

- [The global `.form-control` change shifts controls on every page] → Measure before and after on Domains, Workspaces, Settings, the route form and the conversion editor, and check the dialogs that rely on scoped overrides.
- [Keycloak upgrades rename PatternFly classes (PF4 to PF5 in v2 login, PF5 to PF6)] → Use only surface-level selectors. The account and admin CSS files list the Keycloak version they were checked against.
- [Theme `logo` property support differs between account v3 and admin v2] → Check in Keycloak 26.8.2. If one ignores it, fall back to a CSS `background-image` on the masthead brand.
- [Every environment must run the admin-theme setup] → Resolved while implementing: all three compose files (`infra/custom`, `infra/hetzner`, `infra/hetzner-budget`) have a realm-setup container, and each one now runs `theme-setup.sh`.
- [The first-empty-field focus could jump to a field below the fold on error pages] → Only form inputs count, so alert messages never take focus, and the error case is already covered by a spec scenario.

## Migration Plan

All changes are static theme files, compose mounts, an idempotent setup script and dashboard CSS. Deploy by restarting Keycloak, which re-runs realm setup, and redeploying the dashboard. Roll back by reverting the commit. `adminTheme` falling back to an unmounted theme name makes Keycloak use the default theme, so a partial rollback can't lock operators out.
