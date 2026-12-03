# Spec Delta

## MODIFIED Requirements

### Requirement: Entitlement keys
Entitlement keys SHALL be a fixed set defined by the system. Each key SHALL be either a flag (on or off) or a limit (a non-negative count, or unlimited). The keys SHALL be `conversions` (flag), `custom_domains`, `workspaces`, `workspace_members`, `routes` and `monthly_clicks` (limits).

#### Scenario: Unknown key rejected
- **WHEN** an admin sets a value for a key the system does not define
- **THEN** the request is rejected and the unknown key is named

#### Scenario: Wrong value type
- **WHEN** an admin sets a count on a flag key, or a flag on a limit key
- **THEN** the request is rejected and the key is named

#### Scenario: Key missing from a plan
- **WHEN** a plan has no value for a key
- **THEN** the key resolves to its most restrictive value: off for a flag, zero for a limit

#### Scenario: New limit keys
- **WHEN** an admin sets `routes` to 50 and `monthly_clicks` to 10000 on a plan
- **THEN** both values are stored and resolved for users on that plan

### Requirement: Plan and usage visible to users
A user SHALL be able to see their plan, the value of each entitlement after grants, and current usage for each limit. A workspace member SHALL be able to see which entitlements apply in that workspace.

#### Scenario: Usage shown
- **WHEN** a user who owns 2 custom domains on a plan allowing 3 views their plan
- **THEN** custom domains show 2 of 3 used

#### Scenario: Over limit shown
- **WHEN** a user owns more resources than their limit allows
- **THEN** usage shows the count over the limit and how many are suspended

#### Scenario: Route usage
- **WHEN** a user with 40 routes across the workspaces they own, on a plan allowing 50, views their plan
- **THEN** routes show 40 of 50 used

#### Scenario: Click usage
- **WHEN** a user's routes received 7,200 clicks since the start of the current month (UTC), on a plan allowing 10,000, and the user views their plan
- **THEN** monthly clicks show 7,200 of 10,000 used, with the date the count resets

### Requirement: Dashboard reflects entitlements
The dashboard SHALL show a feature or action that the applicable entitlements do not allow as locked, with a hint that an upgrade is needed, and SHALL NOT let the user start it. Workspace features SHALL follow the current workspace's Owner. Actions on the user's own resources SHALL follow the user's own entitlements. The API SHALL remain the only enforcement.

#### Scenario: Conversions locked
- **WHEN** a member opens a workspace whose Owner lacks `conversions`
- **THEN** Conversions is shown locked with an upgrade hint and no conversion can be created from the dashboard

#### Scenario: Limit reached
- **WHEN** a user's custom domain usage equals their limit
- **THEN** the add-domain action is shown locked with an upgrade hint

#### Scenario: Switching workspace
- **WHEN** a user switches to a workspace whose Owner has `conversions`
- **THEN** Conversions is unlocked without reloading the page

#### Scenario: Stale entitlements
- **WHEN** the dashboard allows an action that the API refuses with upgrade required
- **THEN** the dashboard shows the upgrade hint and reloads the entitlements

#### Scenario: Route limit reached
- **WHEN** a member opens a workspace whose Owner's route usage equals their `routes` limit
- **THEN** the create-route and import actions are shown locked with an upgrade hint

#### Scenario: Analytics locked
- **WHEN** a member opens analytics in a workspace whose Owner is over their `monthly_clicks` limit
- **THEN** the analytics views show an upgrade hint, the click usage, and the reset date instead of charts
