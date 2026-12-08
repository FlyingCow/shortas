# Tasks

## 1. Sign-in page form fixes

- [x] 1.1 In `keycloak-theme/resources/css/login.css`, lay out the PatternFly label wrapper as an inline flex row so the bare `*` marker follows its label; verify on `infra/custom` that every required marker on the registration page sits beside its label at 1440px and 360px.
- [x] 1.2 In `keycloak-theme/resources/js/login.js`, replace the username/password focus logic with "first visible, enabled, empty text input in the main form"; verify registration focuses First name, login focuses email (or password when email is pre-filled), and a registration re-render after an error focuses the empty password.
- [x] 1.3 In `login.js`, apply the submit busy state and disable to every form's submit button, and blur validation to `required`/`aria-required` inputs of any class; verify that submitting registration and forgot-password disables the button and shows the spinner.

## 2. Sign-in page branding coverage

- [x] 2.1 Style the update-password page (inputs, logout-other-sessions checkbox, buttons) in `login.css`; verify by triggering Change Password from dashboard Settings and comparing against the login page.
- [x] 2.2 Style the configure-TOTP page (setup steps list, QR code, supported app list, manual key, code and device-name inputs) using its `#kc-totp-*` ids; override `login-config-totp.ftl` only if CSS can't produce a clean layout (design decision 3); verify by enabling an authenticator for a test user at 1440px and 360px.
- [x] 2.3 Style the OTP verification page (code input, credential selector when several exist); verify by signing in as the test user from 2.2.
- [x] 2.4 Check the forgot-password, info, error and required-action pages for unstyled elements and fix them in `login.css`; verify each page renders inside the branded shell with no default-browser controls.

## 3. Account console branding

- [x] 3.1 Add a Shortas logo asset and set `logo`/`logoUrl` in `keycloak-theme-account/theme.properties`, with a CSS masthead fallback if Keycloak 26.8.2 ignores the property; verify the account console masthead shows the Shortas logo.
- [x] 3.2 Extend `account.css` with the shared Shortas tokens and overrides for masthead, nav, page headings, cards, form controls and buttons, noting the Keycloak version they were checked against; verify Personal info, Signing in and Linked accounts pages match the brand.

## 4. Admin console branding

- [x] 4.1 Create `infra/custom/keycloak/keycloak-theme-admin/` (`theme.properties` with `parent=keycloak.v2`, `styles`, `logo`; `resources/css/admin.css`; logo asset) covering masthead, primary buttons, links and active nav; verify by mounting it locally and opening the admin console.
- [x] 4.2 Mount the admin theme at `/opt/keycloak/themes/shortas/admin` in `infra/custom/docker-compose.yml`, `infra/hetzner/docker-compose.platform.yml` and `infra/hetzner-budget/docker-compose.yml`; verify with `docker compose config` for each file.
- [x] 4.3 Set `"adminTheme": "shortas"` in `realm-export.json`, and add an idempotent `theme-setup.sh` to the realm-setup container that sets `adminTheme` on `master` and `shortas`; verify a fresh `infra/custom` start and a restart both leave both realms on the Shortas admin theme, and that the second run reports no change.
- [x] 4.4 Decide how `infra/hetzner` (which has no realm-setup container) gets the admin theme set, either by adding the container or by documenting a one-time step in the infra docs, and apply that choice; verify the chosen path against that compose file.

## 5. Dashboard page layout

- [x] 5.1 Add `.page-narrow { max-width: 820px; }` to `DesignSystem.css`, wrap AI assistants and Settings content in it inside a plain `.container`, and remove their inline `maxWidth`; verify at 1440px and 1920px that both page titles line up with the Domains title, and at 375px that there is no horizontal scroll.
- [x] 5.2 Update `AiAssistants.test.tsx` and `SettingsUnified.test.tsx` if they assert on the wrapper; verify `npm test -- --watchAll=false` passes in `ui/dashboard`.

## 6. Dashboard form controls

- [x] 6.1 Measure the computed height, padding, font size and radius of `.form-control`, `.rf-input` and the block `.app-select-trigger` on the route form, conversion editor and Domains, and record the values in this task; verify the numbers come from the running dashboard.
  - Measured at 1440px before the fix (font 14px everywhere). Route form `.rf-input`: 39px tall, padding 8px/12px, radius 6px, line-height 21px. Block dropdown trigger (route form and conversion editor): 40px. Conversion editor `input.form-control`: 47px, padding 12px/12px, radius 0. The legacy `.form-group input` rule (padding 0.75rem, radius 0) outranks `.form-control`, and the editor wraps its inputs in `.form-group`. Conversion editor `textarea.form-control`: padding 8px/16px, radius 4px.
- [x] 6.2 Align `.form-control` (with an explicit line-height) and `.rf-input` on the route form's metrics in `DesignSystem.css`/`RouteForm.css`, make textareas share them, and give the block dropdown trigger the same height; verify that the conversion editor's Name input, step inputs, origins textarea and Short domain dropdown match the route form's URL input and line up in the Basics grid.
- [x] 6.3 Re-check Domains, Workspaces, Settings and the dialogs that use `.policy-editor`/`.inline-edit-form` scoped overrides for regressions; verify that `npm test -- --watchAll=false` passes and there are no visual changes beyond the intended control size.

## 8. Follow-up: left-aligned pages and Settings header

- [x] 8.1 Drop `.container`'s auto margins in `DesignSystem.css` so every page's content starts next to the sidebar; verify at 1920px that Domains, AI assistants and Settings titles start at the same position one content padding from the sidebar, and at 375px that there is no horizontal scroll.
- [x] 8.2 Add a "Settings" page header (title and subtitle) to `SettingsUnified.tsx`, with a test for the heading; verify `npm test -- --watchAll=false` passes in `ui/dashboard`.

## 9. Follow-up: refresh button and loading states

- [x] 9.1 Add a shared `RefreshButton` (square outline icon button, spinning while loading) and use it on Dashboard, Clickstream, route stats, conversion analytics and the event log, after the period selector in the first control row under the title; move Clickstream's toolbar above its stats; verify each page in the running dashboard.
- [x] 9.2 Replace the floating "Updating..." badges and Clickstream's page-replacing spinner with dimmed content (`.content-refreshing`); keep Domains and Workspaces on screen when they reload after an edit; wrap page-level first-load spinners in `.container`; remove duplicate spinner CSS from `App.css`; verify `npm test -- --watchAll=false` passes.

## 10. Follow-up: Settings account links

- [x] 10.1 Point Change Password at the v3 account console's `/account-security/signing-in` (it used the old `#/security/signingin` hash route, which opened Personal info) and remove the Social Logins link, since no identity provider is configured; update `SettingsUnified.test.tsx`; verify in the running account console that the link opens "Signing in" with password and two-factor sections.

## 11. Follow-up: email in the account console user menu

- [x] 11.1 In `theme-setup.sh`, remove the default `profile` scope from the realm's `account-console` client and give it its own `preferred_username` mapper, so the user menu falls back to the username (the email); update the compose comments and `infra/hetzner/README.md`; verify the setup runs twice without changes the second time, and that the menu shows the email while Personal info still shows first and last name.

## 7. Integration check

- [ ] 7.1 On a fresh `infra/custom` stack, run through register, then sign in, Settings, Change Password, set up an authenticator, sign out, OTP sign-in, account console, and admin console; verify every screen is branded and matches the specs in this change.

## Workflow follow-up

- Archive the change after review, which syncs the three new specs into `openspec/specs/`.
