# Tasks

## 1. Conversion list rows

- [x] 1.1 In `ConversionList.tsx`, remove the Stats, Events and Edit row buttons so that a row offers Install plus `LifecycleActions` (Owners/Admins) and only Install for Members. Verify that the row-button tests in `Conversions.test.tsx`, updated for both roles, pass.
- [x] 1.2 Style `.cv-name` in `Conversions.css` as a link (colour, hover and focus underline). Verify by hand in the running dashboard, and check that a test clicking the name opens the conversion on Analytics, or on Install for a draft.
- [x] 1.3 Confirm that Edit is still in the `ConversionDetail` header for Owners and Admins on non-archived conversions. Verify with an existing or added test in `Conversions.test.tsx`.

## 2. Standard dropdowns on the analytics view

- [x] 2.1 Replace the four filter `<select>`s in `ConversionAnalytics.tsx` with `<Dropdown compact>`, using an "All <plural>" empty option and the existing labels. Verify that updated `ConversionAnalytics.test.tsx` tests select a country through the Dropdown and see the stats requested with `country`.
- [x] 2.2 Replace the currency `<select>` with `<Dropdown compact>` in the toolbar, kept outside the filters panel. Verify that a test with two currencies switches currency through the Dropdown and that the figures change.
- [x] 2.3 Add an opt-in `searchable` mode to `Dropdown` (search box, label filter, Enter picks the first match, "No matches", cleared on close) and turn it on for the four filters. Verify with the new `Dropdown.test.tsx` cases and the "filters can be searched" test in `ConversionAnalytics.test.tsx`.
- [x] 2.4 Add an `ids` filter to `GET /routes` (controller parsing with a 100-ID limit, `RouteFilters`, list and count SQL) and to `apiService.routes.list`. Verify with the `parse_route_ids` unit tests, `cargo test`, and the query against the local Postgres.
- [x] 2.5 Look up route names by ID for the routes on show, 100 at a time, instead of loading the first 100 routes. Verify with the "route names are looked up by ID" test (150 routes, two batches).
- [x] 2.6 Give `Dropdown` an `onSearch`/`searching` server mode and make the Route filter search on the server, scoped to the conversion's routes. Verify with the server-search tests in `Dropdown.test.tsx` and `ConversionAnalytics.test.tsx`.
- [x] 2.7 Fix two `Dropdown` bugs found in the browser: the trigger showed "Select…" while server results left out the selected value, and a right-aligned menu ran off the left edge of a phone screen. Verify with the "keeps the selected label" test and in the browser at 390px.

## 3. Filters popover

- [x] 3.1 Move the Filters button into a right-aligned wrapper at the end of `.cva-toolbar`, and render the filters as an absolutely positioned panel under it (`role="dialog"`), in `ConversionAnalytics.tsx` and `Conversions.css`. Verify by hand that opening the panel does not move the page content, and add a test that the panel opens and closes from the button and keeps its `aria-expanded` state.
- [x] 3.2 Close the panel on an outside `mousedown` (ignoring `.app-select-menu`) and on Escape, returning focus to the button. Verify with tests: picking a filter value leaves the panel open, clicking outside closes it, and Escape closes it while the filters stay applied.
- [x] 3.3 Keep Clear inside the panel and the active count on the button. Verify that a test with two active filters shows "Filters (2)" and that Clear resets them.
- [x] 3.4 Add the narrow-screen style (full width under the toolbar, two-column grid) below 640px. Verify by hand at phone width in the browser.

## 4. Integration

- [x] 4.1 Run the dashboard test suite (`cd ui/dashboard && CI=true npm test`) and the type check/build (`npm run build`), and verify both pass.
- [x] 4.2 Walk through the list and the analytics view as an Admin and as a Member in the running dashboard. Verify the row buttons, link navigation, the dropdowns and the popover behaviour against the scenarios in the specs.
