# Proposal

## Why

Under heavy traffic, clicks stop appearing in analytics. A local test sent 50,000 redirects in about five seconds and only 43,186 clicks were stored. The router dropped 4,425 because its queue to the stream overflowed. The aggregator lost the last 2,389 when ClickHouse abandoned an insert that was left open after the burst. Nothing crashed and every service stayed healthy, so the loss was invisible apart from error logs.

## What Changes

- Click Router and Click Tracker publish to the stream in batches sized in records' worth of bytes. Production uses 500-byte batches today, about one click each.
- Click Tracker retries a click it could not publish instead of dropping it.
- Click Aggregator finishes each insert within a bounded time, even when no further clicks arrive, so ClickHouse never abandons a half-written insert.
- Click Tracker and Click Aggregator keep reading the stream after a stream error or an unreadable record. Today either ends the reader for good while the process keeps reporting healthy.
- Both re-read records the Fluvio stream skips when reading a backlog, like conversion-attributor does.
- Both record their stream position only after the clicks before it are published or stored, and finish what they read before stopping. Today the position is saved every 10 seconds regardless, so a crash can lose up to 5,000 queued clicks. A crash may now count a few seconds of clicks twice, because the analytics views sum clicks as they are inserted; a deploy neither loses nor repeats any.
- Clicks that are dropped, retried or skipped are counted in metrics. Click Tracker gets a metrics endpoint to report them.

## Capabilities

### New Capabilities

- `click-recording`: every click a redirect serves is recorded in analytics exactly once, including under bursts, after restarts and when traffic stops, and any loss is measurable.

### Modified Capabilities

None.

## Impact

- Code: `redirect/click-router` (hit registrar, production config), `redirect/click-tracker` (Fluvio source and producer, app wiring, new metrics server), and `redirect/click-aggregator` (Fluvio source, app wiring, ClickHouse store).
- Config: `batch_size` in `click-router` and `click-tracker` `production.toml`.
- Deploy: `infra/hetzner` and `infra/hetzner-budget` Prometheus scrape jobs for Click Tracker, and its metrics port in compose.
- Data: none. Clicks stay in the same topics and tables.
