# Spec Delta

## MODIFIED Requirements

### Requirement: Conversion navigation
The conversion list SHALL let every workspace member open each conversion and reach its install view directly, and each of the conversion's views (analytics, install and event log) SHALL have its own URL.

#### Scenario: Row buttons
- **WHEN** an Owner or Admin views the conversion list
- **THEN** each row offers Install and the lifecycle actions allowed by its status, and no Stats, Events or Edit buttons

#### Scenario: Member role
- **WHEN** a user with the Member role views the conversion list
- **THEN** each row offers Install only, and not the lifecycle actions

#### Scenario: Open from the name
- **WHEN** a member clicks a conversion's name, which is shown as a link
- **THEN** the conversion opens on its default view

#### Scenario: Edit from the conversion
- **WHEN** an Owner or Admin opens a conversion that is not archived
- **THEN** its page offers Edit

#### Scenario: Link to a view
- **WHEN** a user opens `/conversions/{id}/events`
- **THEN** the conversion opens on its event log

#### Scenario: Switching views
- **WHEN** a user switches from Analytics to Install and then goes Back
- **THEN** the URL changes with each switch and Back returns to Analytics

#### Scenario: Default view
- **WHEN** a user opens `/conversions/{id}` without naming a view
- **THEN** a draft opens on Install and any other conversion opens on Analytics
