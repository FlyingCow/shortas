# Tasks

## 1. Backend: sort order on the routes list

- [x] 1.1 Add a `sort` query parameter to `GET /routes` (`created_desc` by default, `created_asc`, `link_asc`). Reject unknown values with 400, and document the parameter in the endpoint's OpenAPI annotation. Verify with a controller test for the 400 case and the default.
- [ ] 1.2 Map each sort to a fixed `ORDER BY`, with `r.id` as tie-breaker, in `route_repo.rs` `list`. Verify with repository tests: page 1 under `link_asc` starts with the alphabetically first link, and two pages over equal `created_at` values neither overlap nor skip a route.
- [ ] 1.3 Verify with a repository test that `status=Blocked` returns routes blocked for different reasons.

## 2. Backend: click counts for a set of routes

- [x] 2.1 Add an optional route id filter to the click aggregator's `get_route_performance` (store trait, ClickHouse query with escaped `route_id IN (...)`, `/route-performance` handler), with the limit set to the number of ids. Verify with a unit test of the generated SQL, including escaping and the limit.
- [x] 2.2 Accept `routeIds` (comma-separated, at most 100) on the API's workspace top-routes endpoint and pass it through `click_aggregator.rs`. Verify with tests: the ids reach the aggregator, more than 100 ids returns 400, and omitting the parameter keeps today's behaviour.
- [x] 2.3 Add `sort` to `apiService.routes.list` and a `getRouteClicks(workspaceId, routeIds, from, to)` call to `api.ts`. Verify with `npm run typecheck` (or the project's equivalent) and an api test with mocked responses.

## 3. Page shell and shared query state

- [x] 3.1 Split `RoutesWithSidebar.tsx` into `RoutesPage` (URL to view, query state) and `RouteDetail` (the analytics header and body, moved unchanged), and move its inline CSS into `RoutesPage.css`. Keep `parseRoutesPath` and `routePath` exported. Verify that the existing URL, deep-link, workspace-switch and save-navigation tests pass unchanged.
- [x] 3.2 Add the `useRoutesPage` hook: it loads one page via `routes.list` (search, status, sort, page 50), then the click counts for that page's ids. It skips clicks while analytics are paused, shows 0 for missing ids and "–" when the clicks call fails, and debounces search by 300ms. A query change resets the page to 1; a workspace switch resets the query. Verify with hook tests for each of these.

## 4. Route list at `/routes`

- [x] 4.1 Build `RoutesList`: full-width route cards showing the favicon or a link icon, link, status, short URL, destination and clicks, with single-line values cut with an ellipsis and the full value on hover, and card selection opening `/routes/:id`. Verify with component tests for the card contents, truncation with `title`, and navigation.
- [x] 4.2 Build the page header and toolbar: New route in the header; search, status filter (All, Active, Inactive, Blocked), sort and clicks period (7D, 30D, 90D) in the toolbar; and the matching count in the heading above the cards. The New route button is disabled with an upgrade hint at the plan limit and hidden when read-only. Verify with component tests for each control's effect on the query and for the plan-limit and read-only cases.
- [x] 4.3 Add pagination showing "X–Y of N" with page controls. Verify with tests for a 142-route workspace: 50 routes on page 1, and routes 101–142 on page 3.
- [x] 4.4 Build the card actions menu (Copy URL, QR Code, Edit, Delete, Unblock for a blocked route, Swap for the Owner on a plan-suspended route), always visible and usable from the keyboard, without opening the card. Verify with tests for each permission combination and that the URL stays `/routes`. Reload the current page after Delete, Unblock or Swap.
- [x] 4.5 Remove the sidebar subtitle, footer stats and old card styles. Verify by searching the code that no `rs-route-card` or `rs-footer-stat` remains.
- [x] 4.6 Add the List and Grid layout switch to the toolbar: List by default, Grid in as many columns as fit, the choice saved in `localStorage` and restored on the next visit. Verify with component tests for both layouts and the switch, and a page test that the choice survives a remount.

## 5. Route rail beside detail views

- [x] 5.1 Build `RoutesRail`: link and status dot per entry, the current route highlighted, selection opening `/routes/:id`, an "All routes" control, a search field bound to the shared search, and "Load more" appending the next page until the total is reached. Verify with component tests for highlight, navigation, the shared search, and loading more.
- [x] 5.2 Render the rail on every non-list view above 900px, dimmed and inert on `/routes/new`, `/routes/:id/edit` and `/routes/:id/qr`. Verify with tests that rail entries don't navigate while editing.

## 6. Destination header

- [x] 6.1 Show the link and destination in the analytics header on single truncated lines with `title`, plus copy-destination (with copied confirmation) and open-in-new-tab (`rel="noopener noreferrer"`) controls. Verify with component tests for the copy, the anchor attributes, and that a 300-character destination gets the ellipsis class.

## 7. Narrow viewports

- [x] 7.1 At 900px and below, hide the rail, drop the short URL from list cards, show the grid in one column, keep link, status, clicks and the actions button visible, and wrap the toolbar. Verify with the existing narrow-viewport test approach and in the browser at 360px: no horizontal scroll on `/routes`, and every toolbar control is reachable.

## 8. Integration check

- [x] 8.1 Run the dashboard and API test suites. Then, against a workspace with more than 100 routes, check in the browser at desktop and 360px widths: paging reaches the last route; search, filter and sort carry over to the rail; clicks fill in for each page; a long destination leaves the header height unchanged; and the number of routes visible at high display scaling is recorded. Accepted result: at 1920×1080 at 200%, 2 cards are fully visible before scrolling in either layout (the header and toolbar take about 320px); at 2560×1440 at 200%, 5 in List and 4 in Grid.

## Workflow follow-up

- Archive the change once it is reviewed and merged, syncing the `routes-page` and `dashboard-mobile-layout` specs.
