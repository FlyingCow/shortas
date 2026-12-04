# Spec Delta

## MODIFIED Requirements

### Requirement: Entitlement keys
Entitlement keys SHALL be a fixed set defined by the system. Each key SHALL be either a flag (on or off) or a limit (a non-negative count, or unlimited). The keys SHALL be `conversions` and `mcp` (flags), `custom_domains`, `workspaces`, `workspace_members`, `routes` and `monthly_clicks` (limits). The seeded Pro plan SHALL have `mcp` on and the seeded Free plan SHALL have it off.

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

#### Scenario: MCP access by plan
- **WHEN** the plans are seeded
- **THEN** Pro has `mcp` on and Free has it off, and an admin can change either or grant `mcp` to one user
