# Tasks

## 1. Confirm

- [x] 1.1 Confirm the chart list and that revenue rules match `conversion-tracking`; verify design.md records the answer

## 2. Statistics queries

- [x] 2.1 Add summary and time series with previous period; verify tests for empty periods, currencies, and refunds dated by the original conversion
- [x] 2.2 Add `incomplete_from`; verify tests for the 72-hour minimum, a lag above it, and too little history
- [x] 2.3 Add the funnel from trackable clicks, with median time between steps, and time to convert; verify tests for skipped steps, repeat events and inferred clicks left out of timings
- [x] 2.4 Add route, geographic, device, browser and source breakdowns; verify unattributed, test and rejected rows are excluded
- [x] 2.5 Add route, country, device and browser filters to every query; verify the denominator and numerator are filtered alike and unattributed events are left out
- [x] 2.6 Add route and workspace summaries; verify a late conversion counts on its click date and workspace revenue adds per currency across conversions
- [x] 2.7 Measure queries on a seeded data set; verify timings are recorded and rollups are decided on

## 3. Management API

- [x] 3.1 Add authorized endpoints with filters; verify member and non-member tests
- [x] 3.2 Document endpoints and figure definitions, including incomplete dates and refund dating, in `docs/api/index.md`; verify examples run

## 4. Conversion analytics view

- [x] 4.1 Add key figures, period, currency and segment filters; verify tests for no data, unavailable rate and the unattributed count hidden under a filter
- [x] 4.2 Add trend charts with incomplete dates marked; verify tests and no dual axis
- [x] 4.3 Add the funnel with completion and median time per step; verify the tooltip separates observed and inferred, and a dash below 5 timed clicks
- [x] 4.4 Add the remaining breakdowns; verify sorting and empty states
- [x] 4.5 Check at 360px and in light and dark themes; verify no horizontal scroll, filters behind one button, and that every chart has text labels

- [x] 4.6 Collapse the segment filters behind the "Filters" button at every width, closed by default with the active count on the button; fix the stylesheet order so `.btn` no longer overrides the toggle's rules; verify a test that clicking the button shows and hides the filters, and a desktop check in the browser

## 5. Dashboard and routes

- [x] 5.1 Add the dashboard tile; verify with and without conversions
- [x] 5.2 After `mobile-routes-page` lands, add the route analytics section; verify with and without conversions, and at 360px

## 6. Integration

- [x] 6.1 Generate clicks, events and refunds through the real pipeline; verify each figure, filtered and unfiltered, against a hand-computed result
