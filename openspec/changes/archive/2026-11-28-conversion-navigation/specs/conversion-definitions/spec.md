## ADDED Requirements

### Requirement: Conversion navigation
The conversion list SHALL let every workspace member open each conversion's analytics, install view and event log directly, and each of these views SHALL have its own URL.

#### Scenario: Row buttons
- **WHEN** a member views the conversion list
- **THEN** each row offers Stats, Install and Events, each opening that conversion on that view

#### Scenario: Member role
- **WHEN** a user with the Member role views the conversion list
- **THEN** each row offers Stats, Install and Events, but not Edit or the lifecycle actions

#### Scenario: Link to a view
- **WHEN** a user opens `/conversions/{id}/events`
- **THEN** the conversion opens on its event log

#### Scenario: Switching views
- **WHEN** a user switches from Analytics to Install and then goes Back
- **THEN** the URL changes with each switch and Back returns to Analytics

#### Scenario: Default view
- **WHEN** a user opens `/conversions/{id}` without naming a view
- **THEN** a draft opens on Install and any other conversion opens on Analytics
