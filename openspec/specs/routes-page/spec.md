# routes-page Specification

## Purpose

Defines how the dashboard's Routes page lists a workspace's routes and lets users find, compare and open them: the route cards and their list and grid layouts, search, filters, sort and pagination, the rail beside route detail views, and the route analytics header.

## Requirements

### Requirement: Route cards
At `/routes`, the Routes page SHALL show the current workspace's routes as cards using the full width of the content area. Each card SHALL show the route's favicon (or a link icon when it has none), its link, its status, its short URL, its destination, its click count and an actions menu button. Selecting a card SHALL open that route's analytics view.

#### Scenario: Cards on desktop
- **GIVEN** a viewport wider than 900px and a workspace with routes
- **WHEN** the user opens `/routes`
- **THEN** route cards fill the content width, each showing link, status, short URL, destination and clicks, and no other route list is shown beside them

#### Scenario: Open a route
- **GIVEN** the route cards are shown
- **WHEN** the user selects the card for route `my-link`
- **THEN** the URL becomes `/routes/<id of my-link>` and its analytics are shown

### Requirement: Route list layouts
The Routes toolbar SHALL offer two layouts for the route cards: List, with one card per row, and Grid, with as many columns of cards as fit the content width. List SHALL be the default. The chosen layout SHALL be remembered on the device and used the next time the page opens. Both layouts SHALL show the same routes, in the same order, with the same pagination.

#### Scenario: Switch to the grid
- **GIVEN** a viewport 1440px wide showing the List layout
- **WHEN** the user selects Grid
- **THEN** the same routes are shown as cards in several columns

#### Scenario: Layout remembered
- **GIVEN** the user selected Grid
- **WHEN** the user opens `/routes` again later on the same device
- **THEN** the routes are shown in the Grid layout

### Requirement: Long values truncated on route cards
A route card's link, short URL and destination SHALL each stay on a single line. A value too long for the card SHALL be cut short with an ellipsis, and its full value SHALL be shown on hover.

#### Scenario: Long destination
- **GIVEN** a route whose destination is 300 characters long
- **WHEN** the route cards render
- **THEN** the card is as tall as a card with a short destination, the destination ends in an ellipsis, and hovering it shows the full URL

### Requirement: Route list pagination
The route list SHALL load routes from the server one page of 50 at a time. It SHALL show the range shown and the total number of matching routes, and SHALL let the user move between pages. Every route in the workspace SHALL be reachable through pagination.

#### Scenario: Workspace with more routes than one page
- **GIVEN** a workspace with 142 routes
- **WHEN** the user opens `/routes`
- **THEN** the list shows 50 routes and "1–50 of 142", and the user can go to pages 2 and 3

#### Scenario: Last page
- **GIVEN** a workspace with 142 routes
- **WHEN** the user goes to page 3
- **THEN** the list shows routes 101–142

### Requirement: Route count above the list
The heading above the route cards SHALL show the total number of routes matching the current search and filter.

#### Scenario: Filtered count
- **GIVEN** a workspace with 142 routes of which 3 are blocked
- **WHEN** the user filters by "Blocked"
- **THEN** the heading shows a count of 3

### Requirement: Route search
The Routes toolbar SHALL offer a search field that matches routes whose link or destination contains the entered text, ignoring case, across all of the workspace's routes. Search results SHALL be paginated like the unfiltered list.

#### Scenario: Search by destination
- **GIVEN** a route whose destination contains `shop.example.com`
- **WHEN** the user types `SHOP.example`
- **THEN** that route is listed, and routes matching neither link nor destination are not

#### Scenario: Search resets the page
- **GIVEN** the user is on page 3 of the list
- **WHEN** the user changes the search text
- **THEN** the list shows the first page of results

### Requirement: Route status filter
The Routes toolbar SHALL offer a status filter with the options All, Active, Inactive and Blocked. "Blocked" SHALL match every blocked route, whatever the reason it was blocked. The filter SHALL apply across all of the workspace's routes, not only the page shown.

#### Scenario: Filter blocked routes
- **GIVEN** a workspace with blocked routes on several pages
- **WHEN** the user selects "Blocked"
- **THEN** the list shows only blocked routes, starting from the first page

### Requirement: Route list sort
The Routes toolbar SHALL offer the sort orders Newest (the default), Oldest and Link A–Z, applied across all matching routes before pagination. The list SHALL NOT offer sorting by clicks.

#### Scenario: Default order
- **WHEN** the user opens `/routes`
- **THEN** the most recently created route is first

#### Scenario: Sort by link
- **GIVEN** routes `beta`, `alpha` and `gamma` spread across pages
- **WHEN** the user selects "Link A–Z"
- **THEN** `alpha` is the first route on page 1

### Requirement: Click counts on route cards
Each route card SHALL show the route's total clicks over a period chosen in the Routes toolbar: 7 days (the default), 30 days or 90 days. A route with no recorded clicks in that period SHALL show 0. While analytics are paused for the workspace, the cards SHALL NOT show click counts and the toolbar SHALL NOT offer the period.

#### Scenario: Change the period
- **GIVEN** the cards show clicks for 7 days
- **WHEN** the user selects 30 days
- **THEN** each card shows its route's clicks over the last 30 days

#### Scenario: Route without clicks
- **GIVEN** a route that received no clicks in the chosen period
- **WHEN** the route cards render
- **THEN** its card shows 0 clicks

### Requirement: Route actions menu
Each route card SHALL have an actions menu button, always visible, that opens the actions allowed for that route: Copy URL and QR Code always; Edit and Delete unless the workspace is read-only; Unblock for a blocked route; and, for the Owner, Swap for a route suspended by the plan. Opening the menu SHALL NOT open the route.

#### Scenario: Actions on an active route
- **GIVEN** a workspace that is not read-only and an active route
- **WHEN** the user opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit and Delete, and the URL stays `/routes`

#### Scenario: Read-only workspace
- **GIVEN** a workspace suspended by the Owner's plan
- **WHEN** the user opens a card's actions menu
- **THEN** it offers Copy URL and QR Code only

### Requirement: Create route from the page header
The Routes page header SHALL include a New route button that opens `/routes/new`. When the Owner's plan allows no more routes, the button SHALL be disabled and the page SHALL explain the limit. When the workspace is read-only, the button SHALL NOT be offered.

#### Scenario: Create a route
- **GIVEN** the plan allows more routes
- **WHEN** the user selects New route
- **THEN** the URL becomes `/routes/new`

#### Scenario: Route limit reached
- **GIVEN** the Owner's plan allows no more routes
- **WHEN** the user opens `/routes`
- **THEN** the New route button is disabled and an upgrade hint names the limit

### Requirement: Route rail beside detail views
Above 900px, every Routes view other than `/routes` SHALL show a narrow rail of routes beside its content. Each rail entry SHALL show the route's link and a status indicator, and the current route SHALL be highlighted. Selecting an entry SHALL open that route's analytics. The rail SHALL include a control that returns to `/routes`.

#### Scenario: Move between routes
- **GIVEN** a viewport wider than 900px on `/routes/<id of alpha>`
- **WHEN** the user selects `beta` in the rail
- **THEN** the URL becomes `/routes/<id of beta>`, its analytics are shown, and `beta` is highlighted in the rail

#### Scenario: Back to the list
- **GIVEN** the rail is shown
- **WHEN** the user selects the control to return to all routes
- **THEN** the URL becomes `/routes` and the route cards are shown

### Requirement: Rail follows the list's results
The rail SHALL list the same routes, in the same order, as the route list's current search, filter and sort, starting from the list's current page. The rail SHALL let the user load further pages of those results, and SHALL offer a search field that edits the same search as the list.

#### Scenario: Rail keeps the list's filter
- **GIVEN** the list is filtered to "Blocked"
- **WHEN** the user opens a blocked route
- **THEN** the rail lists only blocked routes

#### Scenario: Search from the rail
- **GIVEN** the rail is shown
- **WHEN** the user types `promo` in the rail's search field and then returns to `/routes`
- **THEN** both the rail and the list show only routes matching `promo`

#### Scenario: Load more in the rail
- **GIVEN** the rail shows a full page of 50 routes and more match
- **WHEN** the user selects "Load more" at the end of the rail
- **THEN** the next 50 matching routes are appended to the rail

### Requirement: Rail inactive while editing
While a route form or the QR designer is shown, the rail SHALL be visibly dimmed and SHALL NOT respond to selection.

#### Scenario: Editing a route
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/<id>/edit`
- **THEN** the rail is dimmed and selecting a rail entry does nothing

### Requirement: Destination shown on one line in the analytics header
The route analytics header SHALL show the route's destination on a single line, cut short with an ellipsis when it does not fit, with the full URL shown on hover. The header SHALL offer a control that copies the full destination and a control that opens it in a new browser tab. A long destination SHALL NOT change the header's height.

#### Scenario: Long destination
- **GIVEN** a route whose destination is 300 characters long
- **WHEN** the user opens `/routes/<id>`
- **THEN** the header shows the destination on one line ending in an ellipsis, and the stat tiles start at the same position as for a route with a short destination

#### Scenario: Copy the destination
- **GIVEN** the user is on `/routes/<id>`
- **WHEN** the user selects the copy-destination control
- **THEN** the full destination URL is copied to the clipboard and the control confirms it
