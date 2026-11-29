# Spec Delta

## MODIFIED Requirements

### Requirement: Segments
The view SHALL let a member filter every figure by route, country, device and browser, applying the filter to clicks and conversions alike.

#### Scenario: Country filter
- **WHEN** a member filters by Germany
- **THEN** the key figures, trends, funnel and breakdowns count only clicks from Germany and their conversions

#### Scenario: Unattributed events with a filter
- **WHEN** a filter is applied
- **THEN** the unattributed count is hidden, because those events cannot be segmented

#### Scenario: Filters collapsed
- **WHEN** a member opens the view, at any screen width
- **THEN** the filters are hidden behind a "Filters" button at the right end of the toolbar that shows how many filters are active

#### Scenario: Filters popover
- **WHEN** a member clicks the Filters button
- **THEN** the filters open in a panel anchored under the button, aligned to its right edge, over the page without moving its content

#### Scenario: Filters apply at once
- **WHEN** a member picks a value in the open filters panel
- **THEN** the figures update and the panel stays open

#### Scenario: Closing the filters
- **WHEN** a member clicks outside the panel, presses Escape or clicks the Filters button again
- **THEN** the panel closes and the chosen filters stay applied

#### Scenario: Clearing filters
- **WHEN** at least one filter is active and the member clicks Clear in the panel
- **THEN** every filter is removed

#### Scenario: Narrow screens
- **WHEN** the view is narrower than a phone breakpoint and the filters are open
- **THEN** the panel spans the width of the page below the toolbar

## ADDED Requirements

### Requirement: Analytics controls
The view's currency choice and filters SHALL use the dashboard's standard dropdown control, and the period SHALL be chosen with the same button group as the dashboard's other analytics pages.

#### Scenario: Filter dropdown
- **WHEN** a member opens the Country filter
- **THEN** it shows "All countries" and each country with data in the period, with a check on the selected one

#### Scenario: Searching a filter
- **WHEN** a member opens the Country, Device or Browser filter and types part of a choice
- **THEN** only the matching choices remain, Enter picks the first of them, and the search is empty the next time the filter opens

#### Scenario: Searching routes
- **WHEN** a member types part of a route's link or destination in the Route filter
- **THEN** the matching routes are found among all of the workspace's routes, or among the conversion's own routes when it lists them, not only those already loaded

#### Scenario: Route names
- **WHEN** the workspace has more than 100 routes
- **THEN** every route on the view and in the Route filter is shown by its link, not by its ID

#### Scenario: No match
- **WHEN** the search matches no choice
- **THEN** the filter says there are no matches

#### Scenario: Currency dropdown
- **WHEN** the period has revenue in more than one currency
- **THEN** a currency dropdown appears in the toolbar, outside the filters panel
