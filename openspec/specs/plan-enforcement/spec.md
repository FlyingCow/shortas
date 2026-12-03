# plan-enforcement Specification

## Purpose

Applies the owner's entitlements: refuses actions beyond them, suspends existing resources that exceed a reduced plan, restores them when the plan allows, and lets owners choose which resources stay active.

## Requirements

### Requirement: Upgrade required response
An action refused because of an entitlement SHALL fail with a distinct upgrade-required error that names the entitlement key, its current value and, for limits, the current usage.

#### Scenario: Refused action
- **WHEN** an action is refused because of the `custom_domains` limit
- **THEN** the response is an upgrade-required error naming `custom_domains`, the limit and the usage

### Requirement: Custom domain limit
Adding a custom domain SHALL be refused when the owner already has as many domains as their `custom_domains` limit allows, counting both active and suspended domains. Shared domains SHALL NOT count.

#### Scenario: At the limit
- **WHEN** a user with a limit of 1 who owns 1 custom domain adds another
- **THEN** the request is refused with upgrade required

#### Scenario: Shared domains
- **WHEN** a user with a limit of 0 creates routes on a shared domain
- **THEN** the routes are created

### Requirement: Workspace limit
Creating a workspace SHALL be refused when the user already owns as many workspaces as their `workspaces` limit allows. The personal workspace created for each user SHALL NOT count and SHALL never be suspended.

#### Scenario: At the limit
- **WHEN** a user with a limit of 1 who owns their personal workspace and 1 other workspace creates another
- **THEN** the request is refused with upgrade required

#### Scenario: Personal workspace with a limit of zero
- **WHEN** a user with a limit of 0 signs in for the first time
- **THEN** their personal workspace is created and usable

### Requirement: Workspace member limit
Inviting someone to a workspace SHALL be refused when its members other than the Owner, plus pending invitations, already reach the Owner's `workspace_members` limit.

#### Scenario: At the limit
- **WHEN** a workspace whose Owner's limit is 2 has 1 member and 1 pending invitation, and an Admin invites another person
- **THEN** the invitation is refused with upgrade required

#### Scenario: Accepting an invitation over the limit
- **WHEN** an invitation is accepted after the Owner's limit was reduced below the current member count
- **THEN** the acceptance is refused with upgrade required and the invitation stays pending

### Requirement: Conversions entitlement
Creating or activating a conversion SHALL be refused in a workspace whose Owner does not have the `conversions` entitlement.

#### Scenario: Entitlement off
- **WHEN** an Admin creates a conversion in a workspace whose Owner lacks `conversions`
- **THEN** the request is refused with upgrade required

### Requirement: Suspension after a plan change
When an owner's plan or grants change, the system SHALL suspend the resources that exceed the new entitlements and restore any plan-suspended resources the new entitlements allow. This SHALL complete within 5 minutes, including propagation to the redirect service.

#### Scenario: Downgrade over a domain limit
- **WHEN** an owner with 4 custom domains moves to a plan allowing 1
- **THEN** 3 domains are suspended and the routes on them stop redirecting

#### Scenario: Upgrade
- **WHEN** that owner moves back to a plan allowing 5
- **THEN** all 4 domains are active again and their routes redirect

#### Scenario: Conversions turned off
- **WHEN** an owner loses the `conversions` entitlement
- **THEN** every active conversion in their workspaces stops accepting events and stops adding click IDs to redirects

### Requirement: Oldest resources stay active
When resources of one kind exceed a limit, the oldest ones up to the limit SHALL stay active and the newer ones SHALL be suspended, unless the owner has chosen otherwise through a swap.

#### Scenario: Oldest kept
- **WHEN** domains created in January, March and June exceed a limit of 2
- **THEN** the June domain is suspended

### Requirement: Swap suspended resources
An owner SHALL be able to make a plan-suspended resource active by naming an active resource of the same kind to suspend in its place. That choice SHALL persist through later plan changes.

#### Scenario: Swap a domain
- **WHEN** an owner swaps the suspended June domain with the active January domain
- **THEN** the June domain is active, the January domain is suspended, and the routes on each follow

#### Scenario: Choice persists
- **WHEN** that owner's limit later rises from 2 to 3 and then falls back to 2
- **THEN** the January domain is the one suspended again

### Requirement: Plan suspension is separate from user state
Suspending or restoring a resource because of the plan SHALL NOT change any state the user set. Restoring SHALL return the resource to the state it had before suspension.

#### Scenario: Paused conversion stays paused
- **WHEN** a user pauses a conversion, loses the `conversions` entitlement and later regains it
- **THEN** the conversion is still paused

#### Scenario: Route unblock does not bypass suspension
- **WHEN** a user unblocks a route on a plan-suspended domain
- **THEN** the route still does not redirect until the domain is restored

### Requirement: Behavior of suspended resources
Suspended resources SHALL stay visible to their workspace members and marked as suspended by plan. Routes on a suspended domain SHALL be served as blocked. A suspended workspace SHALL be read-only. A suspended membership SHALL not grant access to the workspace.

#### Scenario: Suspended workspace
- **WHEN** an Admin tries to create or edit a route in a plan-suspended workspace
- **THEN** the request is refused with upgrade required and existing routes keep redirecting

#### Scenario: Suspended member
- **WHEN** a member whose membership is plan-suspended opens the workspace
- **THEN** access is denied with upgrade required
