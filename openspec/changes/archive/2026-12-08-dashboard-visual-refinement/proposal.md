# Proposal

## Why

Several screens around the dashboard look broken or inconsistent. Keycloak's registration form puts the required-field asterisks on their own line and focuses the password field instead of the first field. Keycloak pages other than the login page (password change, two-factor setup, the account console, the admin console) only partly carry the Shortas brand, or not at all. Inside the dashboard, the conversion editor's text controls are larger than those on other pages. The AI assistants and Settings pages also float in the middle of the content area instead of lining up with every other page. Refresh buttons differ in look and position from page to page, and loading shows up in different places: a floating badge in the top-right corner on some pages, a page-replacing spinner on others.

## What Changes

- Keycloak login-theme forms (register, reset/update password, OTP setup and verification, error/info pages) lay out correctly. Each required-field marker sits on the same line as its label, and the first empty input in the form gets focus on page load.
- Every Keycloak login-theme page carries Shortas branding, including the update-password, configure-TOTP and OTP pages. Their content (QR code, authenticator app list, device-name field, radio/select controls) is styled to match.
- The Keycloak account console (`keycloak.v3`) gets a full Shortas brand pass: logo, colours, typography, controls and navigation, beyond today's button and link recolour.
- The account console's top-right user menu shows the user's email instead of their first and last name.
- The Keycloak admin console gets a Shortas admin theme with logo, colours and controls, and the `shortas` realm and the master realm use it.
- The conversion create/edit form's text inputs, textareas and dropdowns match the size and look of text controls elsewhere in the dashboard.
- The AI assistants and Settings pages align their content with the left edge used by other pages. Both use the same content width (the AI assistants page's current 820px).
- Every data page uses one refresh button, placed under the page title after the period selector. Reloads keep the data on screen, dimmed, with the refresh icon spinning. The first-load spinner sits in the same place on every page.
- Settings' Change Password link opens the account console's "Signing in" page instead of Personal info, and the Social Logins link, which led to an empty page, is removed.

## Capabilities

### New Capabilities
- `auth-pages-branding`: How Shortas-branded Keycloak pages (login theme, account console, admin console) look and behave, including form layout, required-field markers and initial focus.
- `dashboard-page-layout`: How a dashboard page's content column is placed and sized within the app shell, including narrow-content pages such as AI assistants and Settings.
- `dashboard-form-controls`: Consistent size and look of text inputs, textareas and dropdowns across dashboard pages and forms.
- `dashboard-refresh-and-loading`: The shared refresh control, where it sits, and how first loads and reloads show progress.

### Modified Capabilities
<!-- None: dashboard-mobile-layout covers narrow-viewport behaviour, which this change keeps as is. -->

## Impact

- `infra/custom/keycloak/keycloak-theme/` (login theme): `template.ftl`, `resources/css/login.css`, `resources/js/login.js`, and possibly page-specific `.ftl` overrides for the OTP and update-password pages.
- `infra/custom/keycloak/keycloak-theme-account/` (account theme): `theme.properties`, `resources/css/account.css`, and logo assets.
- A new admin theme directory under `infra/custom/keycloak/`, mounted at `/opt/keycloak/themes/shortas/admin` in `infra/custom/docker-compose.yml`, `infra/hetzner/docker-compose.platform.yml` and `infra/hetzner-budget/docker-compose.yml`. Plus `adminTheme` in `realm-export.json`, and a setting for the master realm, which the realm export does not cover.
- `ui/dashboard/src/components/conversions/ConversionEditor.tsx` and `Conversions.css`, plus the shared `.form-control` rules in `DesignSystem.css` if those rules are the source of the mismatch.
- `ui/dashboard/src/components/AiAssistants.tsx` and `SettingsUnified.tsx` (page wrappers), plus a shared narrow-content class in `DesignSystem.css`.
- A new `RefreshButton` component, used by `DashboardUnified.tsx`, `ClickstreamUnified.tsx`, `RoutesWithSidebar.tsx`, `conversions/ConversionAnalytics.tsx` and `conversions/EventLog.tsx`. Page-level spinners in `Domains.tsx`, `Workspaces.tsx` and the conversion pages move into the page column. Duplicate spinner rules in `App.css` are removed.
- No API, data or dependency changes.
