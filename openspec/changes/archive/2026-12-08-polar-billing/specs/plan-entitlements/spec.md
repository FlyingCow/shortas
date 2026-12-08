# Spec Delta

## MODIFIED Requirements

### Requirement: Plans
The system SHALL store plans, each with a unique key, a name, an optional price (amount, currency and billing interval) and a value for each entitlement key. A price SHALL be informational only and SHALL NOT trigger any payment, unless billing is configured and the plan is linked to a payment product (see the `billing` specification).

#### Scenario: Plan without a price
- **WHEN** an admin creates a plan with no price
- **THEN** the plan is stored and shown without a price

#### Scenario: Plan with a price
- **WHEN** an admin creates a plan priced at 9.00 EUR per month that is not linked to a payment product
- **THEN** the plan shows that price and no charge is made to anyone

#### Scenario: Purchasable plan
- **WHEN** billing is configured and the Pro plan is linked to a payment product
- **THEN** users can pay for Pro through checkout

### Requirement: Plan assignment
Every user SHALL have exactly one plan. A user's plan SHALL be changed only by a system admin or, when billing is configured, by the user's subscription, which takes precedence over an admin's assignment (see the `billing` specification).

#### Scenario: Admin changes a plan
- **WHEN** an admin moves a user to another plan
- **THEN** the user's entitlements reflect the new plan on their next request

#### Scenario: Non-admin tries to change a plan
- **WHEN** a user who is not a system admin tries to change any user's plan directly
- **THEN** the system responds with forbidden

#### Scenario: Subscription changes a plan
- **WHEN** a user's Pro subscription becomes active
- **THEN** the user is on Pro and their entitlements reflect it on their next request
