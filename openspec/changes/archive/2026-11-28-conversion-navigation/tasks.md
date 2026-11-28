# Tasks

## 1. URL tabs

- [x] 1.1 Add `/conversions/:id/:tab` routes for analytics, install and events, with `/conversions/:id` choosing Install for drafts and Analytics otherwise, and an unknown tab redirecting to `/conversions/:id`; verify tests for each URL, the default for a draft and an active conversion, and the unknown tab
- [x] 1.2 Make the tab buttons navigate, and make the install view's "test sent" switch go to the events URL; verify a test that switching tabs changes the URL and Back restores the previous tab

## 2. List row buttons

- [x] 2.1 Add Stats, Install and Events buttons to every row, in an Actions column shown to every role, with Edit and lifecycle actions still limited to Owners and Admins; verify tests for an Admin and a Member
- [x] 2.2 Style the conversion name as a link; check the list at 360px and in light and dark themes; verify no horizontal scroll and that the buttons have text labels or accessible names
