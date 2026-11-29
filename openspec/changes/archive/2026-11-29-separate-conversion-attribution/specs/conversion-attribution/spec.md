# Spec Delta

## ADDED Requirements

### Requirement: Independent failure
Conversion attribution and click aggregation SHALL run as separate processes. A failure, restart or deployment of one SHALL NOT stop, pause or restart the other.

#### Scenario: Attribution crashes
- **WHEN** conversion attribution crashes
- **THEN** clicks continue to be aggregated and counted without interruption

#### Scenario: Click aggregation crashes
- **WHEN** click aggregation crashes
- **THEN** conversion events continue to be stored, and events whose click is already stored continue to be attributed

#### Scenario: Attribution deployed alone
- **WHEN** a new version of conversion attribution is deployed or rolled back
- **THEN** click aggregation is not restarted

### Requirement: Self-recovery
Conversion attribution SHALL stop as a whole when any part of it stops working, so that it is restarted, and SHALL report itself unhealthy until it runs again. After a restart it SHALL resume from the last stored event without losing or double-counting events.

#### Scenario: One part fails
- **WHEN** consuming, reconciling or late re-checking stops because of a crash
- **THEN** attribution is restarted, and every part runs again

#### Scenario: Resume after restart
- **WHEN** attribution restarts while events are arriving
- **THEN** every event acknowledged before and during the restart is stored, and totals count each one once

#### Scenario: Recoverable error
- **WHEN** an operation fails with an error, such as the store being briefly unavailable
- **THEN** it is retried without restarting attribution

## MODIFIED Requirements

### Requirement: Late clicks
The system SHALL retry attribution when an event arrives before its click is stored, for up to 15 minutes. After that, an event whose click was not found SHALL be stored as unattributed and re-checked for 72 hours from its receipt. When its click is stored in that time, the event SHALL become attributed in place of the unattributed record.

#### Scenario: Event first
- **WHEN** the click is stored within 15 minutes of the event
- **THEN** the event becomes attributed

#### Scenario: Restart while waiting
- **WHEN** conversion attribution restarts before the click arrives
- **THEN** the event is still retried

#### Scenario: Click delayed by a backlog
- **WHEN** the click is stored 2 hours after the event
- **THEN** the event is unattributed with reason `click_not_found` until then, and attributed afterwards
- **AND** conversion counts and revenue are the same before and after

#### Scenario: Click never stored
- **WHEN** the click is not stored within 72 hours of the event
- **THEN** the event stays unattributed with reason `click_not_found`

#### Scenario: Restart while re-checking
- **WHEN** conversion attribution restarts during the 72 hours
- **THEN** the event is still re-checked

#### Scenario: Verdict made with the click
- **WHEN** the click was found and the event was unattributed or rejected for another reason
- **THEN** the event is not re-checked
