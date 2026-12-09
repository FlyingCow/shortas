# Spec Delta

## MODIFIED Requirements

### Requirement: Route cards
At `/routes`, the Routes page SHALL show the current workspace's routes as cards using the full width of the content area. Each card SHALL show a selection checkbox, the route's favicon (or a link icon when it has none), its link, its status, its short URL, its destination, its click count and an actions menu button. Selecting a card outside its checkbox and actions menu SHALL open that route's analytics view on its own, without the route rail.

#### Scenario: Cards on desktop
- **GIVEN** a viewport wider than 900px and a workspace with routes
- **WHEN** the user opens `/routes`
- **THEN** route cards fill the content width, each showing a checkbox, link, status, short URL, destination and clicks, and no other route list is shown beside them

#### Scenario: Open a route
- **GIVEN** the route cards are shown
- **WHEN** the user selects the card for route `my-link`
- **THEN** the URL becomes `/routes/<id of my-link>`, its analytics are shown, and no route rail is shown

### Requirement: Route rail beside detail views
Above 900px, the Routes page SHALL show a narrow rail of routes beside the content only while comparing routes. A Routes view that is not part of a comparison SHALL NOT show the rail. Each rail entry SHALL show the route's link and a status indicator, and the current route SHALL be highlighted. Selecting an entry SHALL open that route's analytics and keep the comparison. The rail SHALL include a control that returns to `/routes`.

#### Scenario: Move between routes
- **GIVEN** a viewport wider than 900px comparing `alpha` and `beta`, showing `alpha`
- **WHEN** the user selects `beta` in the rail
- **THEN** `beta`'s analytics are shown, `beta` is highlighted in the rail, and the rail still lists `alpha` and `beta`

#### Scenario: Single route has no rail
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/<id of alpha>` without a comparison
- **THEN** `alpha`'s analytics are shown and no route rail is shown

#### Scenario: Back to the list
- **GIVEN** the rail is shown
- **WHEN** the user selects the control to return to all routes
- **THEN** the URL becomes `/routes`, the route cards are shown, and the compared routes are still selected

### Requirement: Rail inactive while editing
While a route form or the QR designer is shown during a comparison, the rail SHALL be visibly dimmed and SHALL NOT respond to selection. A route form or QR designer opened outside a comparison SHALL be shown without the rail.

#### Scenario: Editing a route
- **GIVEN** a viewport wider than 900px comparing `alpha` and `beta`
- **WHEN** the user opens Edit for `alpha`
- **THEN** the rail is dimmed and selecting a rail entry does nothing

#### Scenario: Editing outside a comparison
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/<id>/edit` without a comparison
- **THEN** the form is shown and no route rail is shown

## ADDED Requirements

### Requirement: Select routes on the route cards
Ticking a route card's checkbox SHALL select that route without opening it, and unticking it SHALL deselect it. The selection SHALL be kept while the user changes page, search, filter, sort or layout, and while the user visits other Routes views. Changing workspace SHALL clear it.

#### Scenario: Tick a card
- **GIVEN** the route cards are shown
- **WHEN** the user ticks the checkbox on `alpha`'s card
- **THEN** `alpha` is selected and the URL stays `/routes`

#### Scenario: Selection across pages
- **GIVEN** `alpha` on page 1 is selected
- **WHEN** the user goes to page 2 and ticks `beta`
- **THEN** both `alpha` and `beta` are selected, and `alpha`'s checkbox is ticked on returning to page 1

#### Scenario: Workspace change clears the selection
- **GIVEN** routes are selected
- **WHEN** the user switches to another workspace
- **THEN** no routes are selected

### Requirement: Selection bar
While at least one route is selected, the route list SHALL show the number of selected routes and a control that clears the selection. While two or more routes are selected, it SHALL also show a Compare button. With fewer than two selected, no Compare button SHALL be shown.

#### Scenario: One route selected
- **GIVEN** no routes are selected
- **WHEN** the user ticks `alpha`
- **THEN** the list shows "1 selected" and a clear control, and no Compare button

#### Scenario: Two routes selected
- **GIVEN** `alpha` is selected
- **WHEN** the user ticks `beta`
- **THEN** the list shows "2 selected" and a Compare button

#### Scenario: Clear the selection
- **GIVEN** three routes are selected
- **WHEN** the user selects the clear control
- **THEN** no routes are selected and the selection bar is hidden

### Requirement: Compare selected routes
Selecting Compare SHALL open the analytics of the first selected route with the rail listing exactly the selected routes, in the order they were selected, and no others. The comparison SHALL be addressed by the URL, so that opening the same URL again restores it, including routes that are not on the list's current page.

#### Scenario: Start a comparison
- **GIVEN** `beta`, `alpha` and `gamma` were selected in that order
- **WHEN** the user selects Compare
- **THEN** `beta`'s analytics are shown and the rail lists `beta`, `alpha`, `gamma` and no other route

#### Scenario: Reopen a comparison link
- **GIVEN** the URL of a comparison of `alpha` and `beta`, where `beta` is not on the list's first page
- **WHEN** the user opens it in a new tab
- **THEN** the analytics of the route in the URL are shown and the rail lists `alpha` and `beta`

### Requirement: Comparison rail lists only the compared routes
The rail shown during a comparison SHALL NOT offer a search field or a control to load more routes. The list's search, filter and sort SHALL NOT change which routes it lists.

#### Scenario: List filter does not affect the comparison
- **GIVEN** the list is filtered to "Blocked" and the user compares two active routes
- **WHEN** the comparison opens
- **THEN** the rail lists both active routes and offers no search field or "Load more"

### Requirement: Switching compared routes keeps the analytics in place
When the user moves to another route from the rail, the analytics view SHALL keep its scroll position and chosen period, and SHALL keep showing the previous route's figures, visibly marked as updating, until the new route's figures arrive. Figures that arrive for a route the user has already left SHALL NOT be shown.

#### Scenario: Switch while scrolled down
- **GIVEN** a comparison of `alpha` and `beta`, scrolled down to `alpha`'s charts with the 30 days period chosen
- **WHEN** the user selects `beta` in the rail
- **THEN** the view stays at the same scroll position with the 30 days period, shows `alpha`'s figures as updating, and then shows `beta`'s figures there

#### Scenario: Slow answer for the route left behind
- **GIVEN** a comparison of `alpha` and `beta` where `alpha`'s figures are still loading
- **WHEN** the user selects `beta` and `beta`'s figures arrive before `alpha`'s
- **THEN** `beta`'s figures stay shown when `alpha`'s arrive

## REMOVED Requirements

### Requirement: Rail follows the list's results
**Reason**: The rail is now shown only for a comparison and lists the routes the user selected, not the list's search results.
**Migration**: Select the routes to move between on `/routes` and use Compare; to browse by search, use the route list.
