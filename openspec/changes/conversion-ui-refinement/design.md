# Design

## Context

- `ConversionList.tsx` renders the Stats, Install and Events links from a `VIEWS` array, plus Edit and `LifecycleActions`, in one `cv-actions` cell.
- `ConversionAnalytics.tsx` puts the period `range-group`, a native currency `<select>` and a `Filters` toggle into `.cva-toolbar`. Opening the filters shows `#cva-filters` as a full-width row inside the toolbar, which pushes the page down.
- `components/Dropdown.tsx` is the dashboard's standard select. Its menu is rendered in a portal on `document.body` with `position: fixed`.
- No right-anchored popover exists in the dashboard yet.

## Goals / Non-Goals

**Goals:**
- Use one control vocabulary across the analytics toolbar (`Dropdown` and `range-group`).
- Make the filters popover usable together with the `Dropdown` menus inside it.

**Non-Goals:**
- A general-purpose popover component for the rest of the app. Extract one only when a second user appears.
- Changing what the filters do, or how filter choices are computed.
- Changing the detail page tabs or URLs.

## Decisions

### List rows
- Keep `VIEWS` reduced to Install, or inline the single link. Remove the Edit link from the row; it stays in `ConversionDetail`'s header.
- Style `.cv-name` as a link (primary colour, underline on hover and focus), because it is now the main way to open a conversion.

### Dropdowns
- Replace each filter `<select>` with `<Dropdown compact>`. Its options are `{ value: '', label: 'All <plural>' }` followed by the existing values, labelled through the current `label()` helper. A filter's field label stays visible above its dropdown.
- Every filter dropdown is searchable, because a workspace can have many routes. `Dropdown` gets an opt-in `searchable` prop: a sticky search box at the top of the menu, focused when it opens. It narrows the options by a case-insensitive substring of their label, Enter picks the first match, and the search clears when the menu closes. Country, Device and Browser search on the client over the choices already loaded (the values with data in the period). Alternative considered: a separate combobox component. Rejected because one opt-in prop keeps a single dropdown look across the app.
- The Route filter searches on the server, because a workspace can have far more routes than are loaded. `Dropdown` takes an `onSearch` callback (and a `searching` flag); with it, the dropdown doesn't filter, and the caller passes the results as options. The view debounces the text (250 ms), calls `GET /routes?workspaceId=&search=&pageSize=20` (the existing ILIKE match on link and destination), and ignores stale responses. A conversion that lists its routes passes them as `ids` (up to 100) and also filters the results on the client, so a search never offers a route the conversion doesn't cover. Results may include routes without data in the period; picking one shows empty figures.
- Route names were loaded once from the first 100 routes of the workspace, so later routes showed their IDs. `GET /routes` gets an `ids` filter (comma-separated UUIDs, at most 100, `r.id = ANY($6)` in the list query). The view asks only for the IDs it shows and hasn't asked for yet (breakdown rows, filter choices, the selected route), 100 at a time. Alternative considered: paging through every route. Rejected because its cost grows with the workspace rather than with what is shown.
- Replace the currency `<select>` with `<Dropdown compact>` in the toolbar. Currency stays outside the popover because it changes how figures are shown rather than which data is counted.
- Keep the period as `range-group`. Alternative considered: a period dropdown. Rejected because the main dashboard and Clickstream use the button group.

### Filters popover
- Put the Filters button in a `position: relative` wrapper pushed to the right end of the toolbar (`margin-left: auto`). The panel is `position: absolute; top: 100%; right: 0` with a fixed width (about 18rem), a card background, a border, a shadow and a z-index above the charts.
- The panel is a plain absolutely positioned child rather than a portal. The toolbar has no overflow clipping, so a portal isn't needed, and a child is simpler for focus and outside-click handling.
- Outside click: a `mousedown` listener on `document`, active only while the panel is open. It closes the panel when the target is outside both the wrapper and any `Dropdown` menu. `Dropdown` menus live in a portal, so they are not inside the wrapper: the listener must ignore targets inside the Dropdown menu element. The menu already carries the `app-select-menu` class, so check `target.closest('.app-select-menu')`. Without this, picking a filter value would close the panel.
- Escape: a `keydown` listener closes the panel and returns focus to the Filters button. An Escape that a `Dropdown` menu handles to close itself should not also close the panel, so check `defaultPrevented`, or whether the Dropdown is open, before closing.
- Keep the `aria-expanded` and `aria-controls` wiring on the button. The panel gets `role="dialog"` and `aria-label="Filters"`, and focus moves to its first control when it opens.
- Below 640px the panel becomes full width under the toolbar (`left: 0; right: 0; width: auto`), with the existing two-column grid.

## Risks / Trade-offs

- [Portal menus are treated as outside clicks] → Ignore targets inside the `Dropdown` menu, and add a test that picks a value and checks the panel is still open.
- [The panel covers the key figures while open] → It is meant as an overlay. Values apply live and the panel closes with one click outside.
- [A `Dropdown` menu opened inside the absolutely positioned panel could be placed wrongly] → `Dropdown` positions its menu from the trigger's on-screen position, so that works. Verify by hand at the bottom of the viewport.
