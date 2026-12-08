# Proposal

## Why

The Routes page fits only about three routes on screen at high display scaling. The sidebar spends roughly 310px on its header, filters and footer, and each route card repeats the link and boxes the destination. The route analytics header prints the destination URL without limit, so a long URL pushes the stats down. The list also loads the first 100 routes only and silently drops the rest.

## What Changes

- `/routes` becomes a full-width, server-paginated list of compact route cards (50 per page). Each card shows the link, status, short URL, destination on one line and click count. A switch chooses between a List layout (one card per row, the default) and a Grid layout (as many columns as fit), and the choice is remembered on the device. The page header has a New route button, and a toolbar has search, status filter, sort (Newest, Oldest, Link A–Z) and a period for the click counts (7D, 30D, 90D).
- Route actions (Copy URL, QR Code, Edit, Unblock, Swap, Delete) move into a per-card actions menu whose button is always visible.
- Route detail views (`/routes/:id`, `/edit`, `/qr`, and `/routes/new`) show a narrow rail of route links beside the content. The rail shows the list's current results and can load more of them. It replaces the 380px sidebar.
- The route analytics header shows the destination on a single truncated line, with the full URL on hover and buttons to copy it and to open it in a new tab.
- The sidebar's subtitle and its footer stats (Total, Active) are removed. The heading above the cards carries the route count.
- The page searches through the routes list endpoint instead of the Elasticsearch search endpoint, so search results are full routes and are paginated like the rest of the list.
- Backend: the routes list endpoint accepts a sort order. The workspace top-routes endpoint accepts a set of route ids so the page can fetch clicks for one page of routes.

## Capabilities

### New Capabilities
- `routes-page`: The Routes page's route cards and their list and grid layouts, search, filters, sort and pagination, the per-route click counts, the route rail beside detail views, and the route analytics header.

### Modified Capabilities
- `dashboard-mobile-layout`: Above 900px, `/routes` shows the route list alone and detail views show the rail instead of the side-by-side list. Route card actions with hover reveal are replaced by an actions menu on each card that is visible on every device, and the route list must fit 360px viewports.

## Impact

- `ui/dashboard/src/components/RoutesWithSidebar.tsx` is largely rewritten. It will likely be split into the route list, the rail and the detail view, and its tests will be updated.
- `ui/dashboard/src/services/api.ts` gains a `sort` parameter on `routes.list`, and the click call takes route ids. The page no longer uses `routes.search`.
- `api/src/presentation/controllers/routes.rs` and `api/src/infrastructure/repositories/route_repo.rs` gain a sort order.
- `api/src/presentation/controllers/clickstream.rs`, `api/src/infrastructure/http_clients/click_aggregator.rs` and `redirect/click-aggregator-api` (the top-routes query) gain a route ids filter.
- Out of scope: sorting by clicks, sparklines, and showing conditional routes in the detail view.
