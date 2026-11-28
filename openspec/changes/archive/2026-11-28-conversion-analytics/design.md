# Design

## Context

See proposal.md for motivation. `conversion_events`, `conversion_refunds` and `trackable_clicks_daily_mv` come from `conversion-tracking`. Since `conversion-late-attribution`, an event can change from unattributed to attributed for up to 72 hours after receipt; reading `conversion_events FINAL` always returns its current status. The attribution window is 1 to 90 days, 30 by default. The dashboard uses recharts and an existing `WorldMap`. Existing stats endpoints go through the Management API, which checks workspace membership, to click-aggregator-api, which is private.

## Goals / Non-Goals

**Goals:** one definition of each figure, shared by all views.

**Non-Goals:** cohort tables, multi-touch, goals, currency conversion, exports, referrer, funnels across conversions (D9).

## Confirmed with the user

- Revenue counts the final step only.
- The chart list in D4, with segment filters applying to the whole page and the median time beside each funnel step.
- Incomplete dates use the measured time to convert (D6).
- The funnel starts at trackable clicks, can be segmented and shows time between steps (D3, D7).
- Refunds fall on the original conversion's date (D8).
- No funnels across conversions; steps of one conversion are used instead (D9).

## Decisions

### D1. Query events directly
Read `conversion_events FINAL`, filtered by workspace and conversion. Materialized views were rejected: they process inserts, so replaced rows would be counted twice, and averages and distinct counts do not sum.

### D2. Cohort by click date
Rates, funnel and time to convert use the click's date. Conversion and revenue totals use the event date. Labels state which. The denominator is `trackable_clicks_daily_mv` filtered to covered routes.

### D3. Funnel
The first stage is trackable clicks from the denominator in D2. Then compute the furthest current step per click and count clicks at or beyond each step. Observed counts come from the events themselves; the difference is inferred.

For each click and step, the funnel query also takes the first `occurred_at`. The time for a step is the median of (first time at this step minus first time at the previous stage) over clicks observed at both. The previous stage of step 1 is the click, using `click_at`. Medians use `quantileExact(0.5)`.

### D4. Charts

| Figure | Form |
|---|---|
| Segment filters | Route, country, device, browser; apply to the whole page; collapsed behind one "Filters" button at every width, closed by default, the button showing the active count |
| Key figures | Tiles with change |
| Conversions and rate | Two stacked line charts, shared dates; rate dotted over incomplete dates |
| Revenue | Area, one currency at a time |
| Funnel | Horizontal bars from trackable clicks; completion % and median time from the previous stage beside each bar; observed and inferred in the tooltip; labels wrap under the bars at 360px |
| Time to convert | Histogram: <1h, 1-24h, 1-3d, 3-7d, 7d+ |
| Routes | Sortable table with inline bars |
| Countries | Existing world map |
| Devices, browsers | Ranked bars |
| Source | Stacked bar |
| Unattributed | Count below the breakdowns; hidden when a filter is applied |

### D5. Endpoints
Under `/conversions/{id}/stats/`: `summary`, `timeseries`, `funnel`, `time-to-convert`, `routes`, `geographic`, `devices`, `browsers`, `sources`; plus a route summary and a workspace summary. Every endpoint takes optional `route_id`, `country`, `device` and `browser` filters. `summary` and `timeseries` return `incomplete_from`, the first incomplete click date (D6). Parameters are bound or escaped as in the existing store, and ranges are limited to 366 days.

### D6. Incomplete dates
`incomplete_from` = today minus the lag, where the lag is the 90th percentile of `occurred_at - click_at` for attributed final-step events of this conversion in the last 90 days, ignoring segment filters. The lag is at least 72 hours (the late-attribution horizon) and at most the attribution window. With fewer than 50 such events, the window is used.

Proposed defaults, not confirmed separately: the 90-day sample, the 50-event minimum, and ignoring filters (so the marker does not jump as filters change).

*Alternatives:* the attribution window alone, which marks a whole 30-day view as incomplete. A rate by event date, which is never incomplete but no longer means "of these clicks, how many converted".

### D7. Segments
Event rows carry `route_id`, `country`, `device_family` and `user_agent_family` from the click, and `trackable_clicks_daily_mv` has the same columns, so one filter applies to numerator and denominator alike. Browser means `user_agent_family`. Unattributed events have no click data and are left out of segmented results.

### D8. Refund dates
Applied refund amounts come from `conversion_refunds.applied` and are dated with `original_occurred_at` for event-date totals and `original_click_at` for click-date figures. They take the original's route, country, device and browser for breakdowns and filters. A refund whose original is unattributed reduces total net revenue only. Past periods can change when a refund arrives; this is accepted along with the other cohort-based changes.

The workspace summary spans conversions, but `conversion_refunds` takes one `conversion_id`. The workspace summary runs the per-conversion query for each active conversion, in parallel, and adds the results per currency. This keeps one implementation of the refund rules. Workspaces have few conversions; if that stops being true, a workspace-wide refund query is the follow-up.

### D9. No funnels across conversions
Two conversions could only be joined on `click_id`. A signup and a later purchase made through a different click, or with no click, cannot be linked, so a cross-conversion funnel would undercount without showing it. Steps of one conversion give the same funnel with the same limit stated in one place.

## Risks / Trade-offs

- [`FINAL` is slow at volume] → Measured in 2.7 (below): no rollup for now.
- [Recent rates look low] → Marked incomplete (D6).
- [Attributed figures change for up to 72 hours] → Covered by the 72-hour minimum in D6. Totals and revenue do not change.
- [Past revenue changes when refunds arrive] → Accepted (D8). The figure definitions in the docs say so.
- [Coverage changed during the period] → The trackable flag is recorded per click; a narrowed route filter applies to the whole period, and the UI says so.
- [Median time between steps from few clicks] → Shown only when at least 5 clicks are observed at both stages; otherwise a dash.
- [Conflicts with `mobile-routes-page`] → Route work is last.

## Measurements (task 2.7)

Seeded one workspace with 1,000,000 trackable clicks over 90 days on 50 routes, 50,000 converting clicks with view, cart and purchase events (150,000 events) and 2,000 refunds. Local single-node ClickHouse 26.9 on the S3 (MinIO) storage policy, through `ConversionStatsStore`. Reproduce with `CONVERSION_STATS_MEASURE=1 cargo test -p click-aggregator-api measure -- --ignored --nocapture`.

| Query | Cold | Warm |
|---|---|---|
| Summary, 30 days (both periods, lag) | 375 ms | 291 ms |
| Summary, 30 days, country filter | 273 ms | 268 ms |
| Time series, 30 / 90 days | 123 / 122 ms | 141 / 132 ms |
| Funnel, 30 / 90 days | 30 / 37 ms | 31 / 36 ms |
| Time to convert, 30 days | 24 ms | 22 ms |
| Routes, countries, sources, 30 days | 118-143 ms | 122-129 ms |

**Decision:** no rollup. Every query is well under a second at this volume. Production volumes were not checked; the local data holds a few events per conversion. `conversion_events` is ordered by workspace and conversion, so cost grows with one conversion's events, not the table. Revisit if a conversion passes about 5 million events, or the summary passes one second.

## Migration Plan

No data migration. Deploy click-aggregator-api, the Management API, then the dashboard. Rollback: redeploy the previous dashboard.
