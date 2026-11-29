# Proposal

## Why

Conversion attribution runs as background tasks inside the click-aggregator process. A panic on either side stops or silently stalls the other: a panicked attribution task ends while the process stays up and healthy, and the click pipe ending aborts attribution. Attribution also cannot be shipped or rolled back without redeploying click aggregation, which it has outgrown now that late re-checks and attribute-on-read have landed.

## What Changes

- New `conversion-attributor` service in the `redirect` workspace. It runs the conversion stream consumer, the waiting-event reconciler and the late re-checks that `click-aggregator` runs today, unchanged in behavior.
- The service exits when any of its tasks ends or panics, so the container restart policy recovers it. Its health endpoint reflects that.
- It has its own configuration, its own metrics and health endpoint, its own image, and its own Hetzner singleton container that can be deployed alone.
- `click-aggregator` no longer contains conversion code or the `[conversions]` settings section. **BREAKING** for deployments: attribution stops unless the new container runs.
- The consumer re-reads records the Fluvio stream skips when reading a backlog (one per megabyte). Before this, each restart during a burst lost events.
- Metric names (`conversion_records_total`, `conversion_events_waiting`, `conversion_events_late`, `conversion_errors_total`) and the consumer name `conversions` are kept, so dashboards keep working and committed stream offsets carry over.
- Hetzner `deploy.sh` can deploy named services, and each service image can be pinned separately.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `conversion-attribution`: adds a requirement that attribution and click aggregation fail and restart independently, and that attribution recovers on its own after a crash. The "Late clicks" restart scenarios now name the attribution service instead of the aggregator.

## Impact

- Code: new crate `redirect/conversion-attributor`. `redirect/click-aggregator/src/conversions/` moves there, and `click-aggregator`'s `main.rs` and `settings.rs` lose their conversion wiring.
- Build: `redirect/Cargo.toml` workspace members, the `COPY` lists in every `redirect/*/Dockerfile`, a new Dockerfile, the `docker-publish.yml` matrix, and `Makefile` `REDIRECT_PKGS`.
- Deploy (Hetzner only; AWS terraform is out of scope): `redirect/docker-compose.yml`, `infra/hetzner/docker-compose.app.yml` (singleton profile), `infra/hetzner/prometheus/prometheus.yml`, `infra/hetzner/deploy.sh` and `README.md`, plus the single-VM `infra/hetzner-budget/docker-compose.yml` and its Prometheus config.
- Data: none. ClickHouse tables and migrations are unchanged and still owned by `click-aggregator-api`.
