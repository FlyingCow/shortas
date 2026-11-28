# Proposal

## Why

A conversion's analytics, install view and event log can be reached only by clicking its name in the list, which looks like plain text, or by passing through the editor. The tab is not in the URL, so it cannot be linked to and is lost on reload or Back. Members have no visible action in the list at all.

## What Changes

- Each row in the conversion list gets Stats, Install and Events buttons that open the conversion on that tab, for every member of the workspace. Edit and the lifecycle actions stay limited to Owners and Admins.
- Each detail tab gets its own URL: `/conversions/:id/analytics`, `/conversions/:id/install` and `/conversions/:id/events`. `/conversions/:id` opens Install for a draft and Analytics otherwise, as today.
- Switching tabs changes the URL, so Back, reload and shared links keep the tab.
- After saving or cancelling, the editor returns to the conversion as it does today.

## Capabilities

### New Capabilities

### Modified Capabilities
- `conversion-definitions`: adds a requirement for reaching a conversion's analytics, install view and event log from the list and by URL.

## Impact

- Dashboard only: `ui/dashboard/src/components/conversions/` (`Conversions.tsx` routes, `ConversionList.tsx`, `ConversionDetail.tsx`, `Conversions.css`) and their tests.
- `ConversionsTile` links keep working through `/conversions/:id`.
- No API changes.
