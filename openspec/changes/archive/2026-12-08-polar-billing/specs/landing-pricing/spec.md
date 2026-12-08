# Spec Delta

## MODIFIED Requirements

### Requirement: Free and Pro lead to the dashboard
The calls to action of the Free and Pro options SHALL link to the configured dashboard URL. Pro's call to action SHALL say "Get Pro" and SHALL link to the dashboard with an upgrade intent for Pro, so that the visitor is taken to checkout after signing in. The landing page SHALL NOT take payment details itself.

#### Scenario: Free call to action
- **WHEN** a visitor clicks Free's call to action
- **THEN** they go to the dashboard URL

#### Scenario: Pro call to action
- **WHEN** a visitor clicks Pro's "Get Pro" call to action
- **THEN** they go to the dashboard URL with an upgrade intent for Pro

#### Scenario: No payment form on the landing page
- **WHEN** a visitor reads the pricing section
- **THEN** no field for card or payment details is shown on the landing page
