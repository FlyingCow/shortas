# Proposal

## Why

Each row in the conversion list now carries up to six buttons (Stats, Install, Events, Edit and the lifecycle actions), which crowds the table and hides what matters. On the analytics view the period, currency and filters use native selects that look unlike the rest of the dashboard, and the opened filters push the whole page down instead of staying beside the Filters button.

## What Changes

- The conversion list drops the Stats, Events and Edit row buttons. A row keeps Install and, for Owners and Admins, the lifecycle actions. The conversion's name is styled as a link and remains the way to open it (Analytics, or Install for a draft). Edit stays in the conversion's page header.
- The analytics view uses the dashboard's standard dropdown for the currency and every filter instead of native selects, and each filter can be searched, since a workspace may have many routes. The Route filter searches all of the workspace's routes on the server, and routes are always shown by name, however many there are. The period stays a button group, as on the other analytics pages.
- The Filters button sits at the right end of the analytics toolbar and opens the filters in a popover anchored under it, right-aligned, over the page rather than pushing it down. Choices apply at once; the popover closes on an outside click, Escape or the Filters button. On narrow screens it spans the width below the toolbar.
- Per-view URLs (`/conversions/:id/analytics|install|events`) are unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities
- `conversion-definitions`: the list-navigation requirement no longer offers Stats and Events per row; rows offer Install, and the name opens the conversion.
- `conversion-analytics`: the filter requirement describes filters opened in a popover under the Filters button.

## Impact

- Dashboard: `ui/dashboard/src/components/conversions/` (`ConversionList.tsx`, `ConversionAnalytics.tsx`, `Conversions.css`) and their tests (`Conversions.test.tsx`, `ConversionAnalytics.test.tsx`); `components/Dropdown.tsx` gains an opt-in `searchable` mode (styles in `DesignSystem.css`, tests in `Dropdown.test.tsx`); existing dropdowns are unaffected.
- Management API: `GET /routes` gains an optional `ids` filter (comma-separated route IDs, at most 100) in `presentation/controllers/routes.rs`, `RouteFilters` and the Postgres route list query. Existing callers are unaffected.
