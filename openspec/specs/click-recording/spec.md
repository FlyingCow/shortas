# click-recording Specification

## Purpose

Makes sure every click served by a short link reaches analytics exactly once, whatever the traffic pattern, and that any click the system fails to record is counted rather than silently lost.

## Requirements

### Requirement: Bursts are recorded
The system SHALL record every click of a burst that the event stream can accept. Redirects SHALL NOT wait for the stream.

#### Scenario: Sustained burst
- **WHEN** a router serves 50,000 redirects at about 9,000 a second while the stream is available
- **THEN** all 50,000 clicks are stored in analytics

#### Scenario: Redirects stay fast
- **WHEN** clicks are queued for the stream
- **THEN** redirects are answered without waiting for them to be published

### Requirement: Recording completes when traffic stops
A click accepted by the aggregator SHALL be stored within a few seconds, whether or not more clicks follow.

#### Scenario: End of a burst
- **WHEN** a burst ends and no click follows for ten minutes
- **THEN** every click of the burst is stored within a few seconds of the burst ending

#### Scenario: Next click after a pause
- **WHEN** a click arrives after a pause longer than the store's connection timeout
- **THEN** that click is stored

### Requirement: Readers survive stream errors
A click reader SHALL keep reading after a stream error or an unreadable record, and SHALL NOT report itself healthy while it has stopped reading.

#### Scenario: Unreadable record
- **WHEN** the stream holds a record that cannot be read as a click
- **THEN** it is skipped and counted, and the clicks after it are recorded

#### Scenario: Stream error
- **WHEN** reading the stream fails
- **THEN** the reader reconnects and continues from its last committed position

### Requirement: No clicks lost on restart
A click reader SHALL record its stream position only after the clicks before it are stored or published, and SHALL record every click of a backlog it catches up on. A crash MAY count clicks read since the last recorded position twice; a deliberate stop SHALL NOT lose or repeat clicks.

#### Scenario: Deploy during a burst
- **WHEN** the tracker or the aggregator is stopped and started again while clicks keep arriving
- **THEN** every click is stored exactly once

#### Scenario: Crash during a burst
- **WHEN** the tracker or the aggregator is killed while clicks keep arriving
- **THEN** every click is stored, and only clicks read in the seconds before the kill may be stored twice

#### Scenario: Catching up
- **WHEN** a reader catches up on a backlog of several megabytes
- **THEN** no click in it is skipped

### Requirement: Losses are measurable
The system SHALL count clicks it drops, publishing retries, and records it skips, in metrics for each click service.

#### Scenario: Stream unavailable
- **WHEN** the router's click queue overflows because the stream is unavailable
- **THEN** a metric shows how many clicks were dropped

#### Scenario: Publishing retried
- **WHEN** the tracker fails to publish a click and retries
- **THEN** a metric shows the retry, and the click is published once it succeeds
