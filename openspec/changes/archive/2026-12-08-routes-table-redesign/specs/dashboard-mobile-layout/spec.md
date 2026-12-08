# Spec Delta

## MODIFIED Requirements

### Requirement: Routes views are addressable by URL
Each Routes page view SHALL have its own URL: `/routes` for the list, `/routes/new` for creating a route, `/routes/:id` for a route's analytics, `/routes/:id/edit` for editing it, and `/routes/:id/qr` for its QR designer. Browser back and forward navigation SHALL move between these views.

#### Scenario: Open create form updates the URL
- **GIVEN** the user is on `/routes`
- **WHEN** the user taps "New route"
- **THEN** the URL becomes `/routes/new` and the create form is shown

#### Scenario: Back returns to the previous view
- **GIVEN** the user opened `/routes/:id` from the list
- **WHEN** the user uses the browser or gesture back navigation
- **THEN** the URL becomes `/routes` and the list is shown

#### Scenario: Deep link to a route not in the loaded list
- **GIVEN** a route exists but is not among the routes currently loaded in the list
- **WHEN** the user opens `/routes/:id` for that route
- **THEN** that route's analytics are shown

#### Scenario: Unknown route id
- **GIVEN** no route exists with the given id
- **WHEN** the user opens `/routes/:id`
- **THEN** the user is redirected to `/routes`

#### Scenario: Workspace switch returns to the list
- **GIVEN** the user is viewing `/routes/:id`
- **WHEN** the user switches the current workspace
- **THEN** the URL becomes `/routes`

### Requirement: Routes page shows one pane at a time on narrow viewports
At viewport widths of 900px and below, the Routes page SHALL show only the route list at `/routes`, and only the detail pane at full viewport width on any other Routes URL, without the route rail. Above 900px, `/routes` SHALL show the route list alone at full content width, and every other Routes URL SHALL show the route rail beside the detail pane.

#### Scenario: Create route on a phone
- **GIVEN** a viewport 375px wide on `/routes`
- **WHEN** the user taps "New route"
- **THEN** the create form fills the viewport width and neither the route list nor the rail is shown

#### Scenario: List shown by default on a phone
- **GIVEN** a viewport 375px wide
- **WHEN** the user opens `/routes`
- **THEN** the route list fills the viewport width

#### Scenario: Desktop list
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes`
- **THEN** the route list fills the content width and no detail pane is shown

#### Scenario: Desktop unchanged
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/new`
- **THEN** the route rail and the create form are shown side by side

## ADDED Requirements

### Requirement: Route actions menu visible on every device
Each route in the route list SHALL have an actions menu button that is visible without any prior interaction, on devices with and without hover capability.

#### Scenario: Touch device shows the actions button
- **GIVEN** a touch-only device on `/routes`
- **WHEN** the route list renders
- **THEN** each route shows its actions menu button, and opening it offers QR Code, Copy URL, Edit and Delete

#### Scenario: Pointer device shows the actions button
- **GIVEN** a device with hover capability
- **WHEN** the route list renders
- **THEN** each route shows its actions menu button without hovering over the route

### Requirement: Route list fits narrow viewports
At viewport widths down to 360px, the route list at `/routes` SHALL render without horizontal page scrolling. Its toolbar controls, layout switch and pagination SHALL stay within the viewport, and each route SHALL still show its link, status, click count and actions menu button.

#### Scenario: Route list on a small phone
- **GIVEN** a viewport 360px wide and a workspace with routes that have long destinations
- **WHEN** the user opens `/routes`
- **THEN** the page does not scroll horizontally, and each route shows its link, status, clicks and actions menu button

#### Scenario: Toolbar on a small phone
- **GIVEN** a viewport 360px wide
- **WHEN** the user opens `/routes`
- **THEN** the search field, status filter, sort, clicks period, layout switch, New route button and pagination controls are all within the viewport width

## REMOVED Requirements

### Requirement: Route card actions visible on touch devices
**Reason**: Route cards with hover-revealed action buttons are replaced by new route cards with an always-visible actions menu button.
**Migration**: See "Route actions menu visible on every device".
