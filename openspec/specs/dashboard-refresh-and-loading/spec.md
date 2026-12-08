# dashboard-refresh-and-loading Specification

## Purpose

Defines how dashboard pages offer a refresh and show that data is loading, so every data page has the same refresh control in the same place and a loading state never jumps between corners of the screen.

## Requirements

### Requirement: One refresh control under the page title
Every dashboard page or tab with a refresh action (Dashboard, Clickstream, route stats, conversion analytics and the conversion event log) SHALL use the same refresh control: a square outline icon button with a tooltip and an accessible name. The control SHALL sit in the first row of controls under the page or route title, directly after the period selector where the page has one. It SHALL NOT sit in the page header's top-right actions.

#### Scenario: Dashboard
- **WHEN** a user opens the Dashboard
- **THEN** the refresh button appears right after the period selector in the toolbar under the "Dashboard" title, and not next to the title

#### Scenario: Clickstream
- **WHEN** a user opens the Clickstream page
- **THEN** the toolbar with the period selector, filters and refresh button sits under the title, above the stats cards

#### Scenario: Same control everywhere
- **WHEN** a user compares the refresh buttons on Dashboard, Clickstream, route stats, conversion analytics and the conversion event log
- **THEN** they have the same icon, size and style, and each one announces "Refresh …" to screen readers

### Requirement: Reloads keep the data on screen
When a page that already shows data reloads it (refresh, period change, filter change, or a reload after an edit), the page SHALL keep showing its current data, dimmed, and the refresh button's icon SHALL spin until the new data arrives. The page SHALL NOT show a floating "Updating..." badge, and SHALL NOT replace its content with the page spinner.

#### Scenario: Refreshing the Dashboard
- **WHEN** a user clicks the Dashboard's refresh button
- **THEN** the stats and charts stay visible and dimmed, the refresh icon spins and the button is disabled, and no badge appears in the top-right corner

#### Scenario: Refreshing Clickstream
- **WHEN** a user clicks Clickstream's refresh button
- **THEN** the page keeps its stats and events visible while loading, instead of showing the page spinner

#### Scenario: Reload after adding a domain
- **WHEN** a user adds or verifies a domain and the Domains list reloads
- **THEN** the list stays on screen instead of flashing the page spinner

### Requirement: One first-load spinner position
A page's first load SHALL show the shared loading spinner with a message, centred in the page's content column (the same column as the page's own content), near the top of the content area.

#### Scenario: Wide viewport
- **WHEN** Domains, Workspaces, the Dashboard and a conversion are each opened on a 1920px-wide viewport
- **THEN** their loading spinners appear at the same horizontal position
