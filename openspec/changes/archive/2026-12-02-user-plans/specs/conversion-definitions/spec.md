# Spec Delta

## MODIFIED Requirements

### Requirement: Conversion definition
The system SHALL let a workspace Owner or Admin create a conversion with a name, steps, attribution window, currency, counting mode and short domain, when the workspace Owner has the `conversions` entitlement.

#### Scenario: Create a conversion
- **WHEN** an Admin submits a valid definition
- **THEN** the conversion is created as a draft with a public key and a secret key

#### Scenario: Invalid definition
- **WHEN** the definition has no steps, duplicate step keys, an unknown currency or a window outside 1 to 90 days
- **THEN** the system rejects it and names the invalid fields

#### Scenario: Owner lacks the entitlement
- **WHEN** an Admin submits a valid definition in a workspace whose Owner lacks `conversions`
- **THEN** the system refuses it with upgrade required

### Requirement: Lifecycle
A conversion SHALL be draft, activating, active, paused or archived. Only active conversions that are not suspended by plan SHALL accept live events. A conversion suspended by plan SHALL keep its status and behave as paused until the plan allows it again.

#### Scenario: Activation
- **WHEN** an Admin activates a conversion
- **THEN** it shows as activating until covered routes are updated, then active

#### Scenario: Pause
- **WHEN** an Admin pauses a conversion
- **THEN** new events are rejected within the cache lifetime and stored events remain

#### Scenario: Suspended by plan
- **WHEN** the workspace Owner loses the `conversions` entitlement while a conversion is active
- **THEN** the conversion shows as active and suspended by plan, new events are rejected, its routes stop adding click IDs, and stored events remain

#### Scenario: Activation while suspended
- **WHEN** an Admin activates a conversion in a workspace whose Owner lacks `conversions`
- **THEN** activation is refused with upgrade required
