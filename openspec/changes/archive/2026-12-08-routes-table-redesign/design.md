# Design

## Context

The whole Routes page is one component, `RoutesWithSidebar.tsx` (about 2000 lines, with inline CSS). It is mounted for every `/routes/*` URL and works out its view from the pathname with `parseRoutesPath`. It loads `GET /routes?page=1&pageSize=100` once and filters status in the browser. Searches go to the Elasticsearch endpoint `/routes/search`, which returns partial routes; these are mapped into `RouteDto`s with placeholder fields.

The server side already covers most of what server pagination needs:

- `GET /routes` (`route_repo.rs` `list`) supports `page`, `pageSize` (at most 100), `status` (exact match), `search` (case-insensitive substring match on link or destination), `workspaceId` and `ids`. It returns `pagination.totalCount`. The order is hard-coded to `created_at DESC`.
- Route status is stored as `Blocked` whatever the blocking reason (`RouteStatus::Blocked(_) => "Blocked"`), so exact matching on status already finds every blocked route.
- The workspace top-routes endpoint in `api` calls the click aggregator's `/route-performance`. That endpoint runs a `GROUP BY route_id` query over `click_stream_route_performance_mv`, filtered by workspace and dates, ordered by clicks and limited. It cannot filter by route.

## Goals / Non-Goals

**Goals:**
- Fetch exactly one page of routes and one batch of click counts per list view, with no reads that grow with the workspace's size.
- Keep the route list, the rail and the detail views in step through a single query state.
- Split the page into components small enough to test separately.

**Non-Goals:**
- Putting the list's query state (search, filter, sort, page) into the URL. The view URLs stay as the spec defines them, and the query state lives only for the session.
- Changing or removing the Elasticsearch search endpoint. Other clients may still use it; this page simply stops calling it.
- Adding a database index for search.

## Decisions

### 1. One routes query state shared by the list and the rail

The page component keeps a single `RoutesQuery` of `{ search, status, sort, page }`, plus the clicks period and the layout. It passes the query to both the list and the rail. Because one component is mounted for every `/routes/*` URL, the state survives moving between `/routes` and `/routes/:id`. "Back to all routes" therefore returns to the same page, with the same filters. A switch of workspace resets the query to its defaults.

*Alternative: query parameters in the URL (`/routes?page=3&status=blocked`).* Shareable links would be nice, but every detail URL would have to carry the parameters, or the rail would lose them. Possible later; not needed now.

### 2. Component split

```
RoutesPage            URL -> view; owns RoutesQuery, period, data loading
  RoutesList          header, toolbar, cards, actions menu, pages (/routes)
  RoutesRail          compact list, rail search, "Load more"     (other views)
  RouteDetail         analytics header + body (moved as-is, plus header fix)
  RouteForm, QRCodeDesigner                                       (unchanged)
```

A hook, `useRoutesPage(query)`, loads one page of routes and its click counts. The rail keeps its own list of loaded pages. It starts with the list's current page and appends to it when "Load more" is used, until `totalCount` is reached. A change to the query resets that list. Inline CSS moves into a `RoutesPage.css`, reusing `DesignSystem.css` primitives such as `.page-header`, `.toolbar`, `.search-box`, `.badge`, `.btn` and `.range-group`, so the page matches Domains and Clickstream.

### 3. Sort parameter on `GET /routes`

Add `sort` with the values `created_desc` (the default), `created_asc` and `link_asc`. The repository maps each value to a fixed `ORDER BY` with `match`, so request text never reaches the SQL. Each order ends with `r.id` as a tie-breaker, so pages stay stable when timestamps or links are equal. Unknown values are rejected with 400.

### 4. Search through `GET /routes?search=`

The list and rail use the list endpoint's existing `search` filter. Results are then full routes, correctly paginated, with a real `totalCount`, and the placeholder mapping code goes away. Matching becomes a plain case-insensitive substring match on link or destination, instead of Elasticsearch's ranked matching, which is what the spec asks for. Input stays debounced by 300ms.

*Alternative: keep Elasticsearch.* It would need complete results and accurate pagination from the search endpoint. That's more work, and its ranked order would conflict with the sort control.

### 5. Click counts for a page: a `routeIds` filter on route performance

- **Aggregator:** `get_route_performance` takes an optional list of route ids. It adds `route_id IN (...)`, with each id escaped like the existing filters, and the limit becomes the number of ids.
- **API:** the workspace top-routes endpoint takes `routeIds`, comma-separated, at most 100. The workspace authorisation is unchanged, and the `workspace_id` condition stays, so ids from other workspaces return nothing.
- **UI:** after a page loads, one call fetches counts for that page's ids and the selected period. Missing ids show 0. The call is skipped while analytics are paused. A failed clicks call shows "–" on each card and does not block the list.

Cards render as soon as routes arrive, and click counts fill in afterwards.

### 6. Actions menu

A small dropdown menu component, with keyboard support (Enter/Space to open, arrow keys, Escape to close). It reuses the positioning approach of the existing `Dropdown` if that fits. Swap, today an inline `<select>` on the card, becomes a sub-list in the menu, shown only to the Owner for a route suspended by the plan. The menu's clicks stop propagation, so they never open the card.

### 7. Destination header

The destination becomes a single line with `white-space: nowrap; overflow: hidden; text-overflow: ellipsis`, inside a flex row with `min-width: 0`. A `title` attribute carries the full URL. The copy button copies the full value. Open-in-new-tab is an anchor with `target="_blank" rel="noopener noreferrer"`. The same truncation applies to the link heading.

### 8. Route cards, in a list or a grid

Both layouts render the same card markup: an icon tile (favicon or a link icon), the link with its status badge, the short URL and `→ destination` on single truncated lines, the click count, and the actions button. Every card is a shared `.card`, with the same background, border, radius, shadow and spacing as the Workspaces cards. The List layout lays a card out as one row. The Grid layout uses `grid-template-columns: repeat(auto-fill, minmax(min(100%, 340px), 1fr))`, as the Workspaces grid does, and turns each card into a small grid (icon, link and actions on top; short URL and destination below; clicks in a footer), with the details wrapper set to `display: contents` so its parts join the card's grid. The page passes the layout to the list and saves it in `localStorage` under `shortas.routesLayout`. An unreadable or unknown value falls back to List.

*Alternative: a table with Link, Destination, Status and Clicks columns.* It was built first and fits the most routes on screen, but it looked out of place beside the rest of the dashboard, so it was replaced.

### 9. Narrow viewports

At 900px and below, the rail is never rendered. List cards drop the short URL and keep the link, status, destination, clicks and actions button. The grid falls to a single column. The toolbar wraps. The existing back control on detail views stays.

## Risks / Trade-offs

- [The substring search has no index] → The number of routes per workspace is capped by plans, and the filter already runs today for API clients. Add a trigram index if it turns out slow.
- [Pages shift while being browsed, as routes are created or deleted] → Accepted for a dashboard list. After a delete, the current page reloads.
- [A deep link to a route outside the rail's loaded pages has no highlighted entry] → The detail view loads it by id as it does today, and the rail simply shows no highlight.
- [Search results now come from Postgres rather than Elasticsearch, so their order changes] → They follow the selected sort, which is what the spec asks for.

## Migration Plan

Backend first: the `sort` and `routeIds` parameters are optional and default to today's behaviour, so the current UI keeps working. Then the UI. Rolling back means redeploying the previous UI; the backend additions can stay.
