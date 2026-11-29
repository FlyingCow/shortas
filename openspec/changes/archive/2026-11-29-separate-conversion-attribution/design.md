# Design

## Context

`click-aggregator/src/conversions/` is already self-contained. It has three tasks: `consume` (Fluvio `conversion-stream-main`, consumer `conversions`, manual offsets), `reconcile` (every 5 s) and `recheck_late` (every 60 s). `main.rs` starts them next to the click pipe. They talk to click aggregation only through the ClickHouse `click_stream` table, which they read and never write. There is no in-memory link.

It borrows the following from the host crate:

- `adapters::fluvio::settings::ClickStreamConfig`
- `adapters::clickhouse::settings::ClickStreamStoreConfig`
- the `Settings` struct (its `[conversions]` section)
- the Prometheus registry and the metrics server in `core::metrics_server`
- the tracing and Loki setup in `main.rs`

There is also a lifecycle flaw. `conversions::start` returns a `JoinSet` that is never joined. A panicking task ends silently while the process keeps running, and `/health` stays green.

Every `redirect/*/Dockerfile` copies every workspace member by name, so a new member touches all of them.

## Goals / Non-Goals

**Goals:**
- A separate binary and image whose crash, restart or deploy never touches click aggregation, and the reverse.
- The process exits when any of its tasks ends, so `restart: unless-stopped` recovers it.
- Attribution behavior, metric names, consumer group and data stay exactly as they are.
- Attribution can be deployed alone on Hetzner.

**Non-Goals:**
- AWS terraform (ECR, ECS).
- Scaling the reconciler out, or splitting consumer and reconciler into separate processes.
- Changing attribution logic, tables or migrations.
- Moving `click-aggregator`'s own `JoinSet` handling. Its click pipe already returns when threads end.

## Decisions

**1. A new crate `redirect/conversion-attributor`, with the module moved as is.**
`attribution.rs`, `consumer.rs`, `reconciler.rs`, `record.rs`, `store.rs` and `store_tests.rs` move over unchanged except for import paths. `mod.rs` keeps the metrics and `repeat`. The crate is a library plus a binary, so the ignored ClickHouse integration tests keep running with `cargo test -p conversion-attributor -- --ignored`.
*Alternative:* a second binary in `click-aggregator` (`src/bin/`). Rejected: it shares one image and one release, so independent deploys would be conventions rather than structure.

**2. The crate has its own config types instead of sharing through `shortas-common`.**
`ClickStreamStoreConfig` carries insert-batching fields (`max_rows`, `period_*`) that attribution never uses. The new crate defines:

- `[stream]`: host, topic and consumer
- `[clickhouse]`: url, user, password, database, and `clicks_table` (default `click_stream`)
- `[intervals]`: `reconcile_millis` and `late_recheck_millis`

It loads them with the same `config` crate pattern: default, run mode, local, then `APP__` environment variables. The `enabled` flag goes away, because not running the container is the off switch.
*Alternative:* move the types into `shortas-common`. Rejected: `shortas-common` holds domain types, and the duplicated code is about fifteen lines.

**3. The process exits when any task ends.**
`main` spawns the three tasks in a `JoinSet` and waits on `join_next()`. The first task to come back, whether it returned or panicked, is logged and fails the process with a non-zero exit. `repeat` still catches `Err`, so recoverable errors are retried in the process as today. Only panics or a task ending stop the process. SIGTERM cancels the token and the process exits 0.
*Alternative:* restart failed tasks inside the process. Rejected: it hides crashes from the orchestrator and keeps whatever state caused them.

**4. Its own small metrics and health server.**
It reuses the hyper code from `click-aggregator`'s `metrics_server`, without the click `METRICS` reference. The default `METRICS_PORT` is 9095, so both services can share a host during local development (9091 is taken by Prometheus on the host, 9092 and 9093 by Kafka). `/health` returns 200 while the tasks run. Decision 3 already removes a dead process, so health does not need its own liveness tracking.

**5. Same consumer name, `conversions`.**
Committed offsets carry over, and the new process does not replay the stream from `Offset::beginning()`.

**6. Independent deploys on Hetzner.**
- The compose service `conversion-attributor` is in the `singleton` profile on app-node-1.
- Its image tag is `${CONVERSION_ATTRIBUTOR_TAG:-${IMAGE_TAG}}`, so it can be pinned or rolled back alone.
- `deploy.sh` takes optional trailing service names, which it passes to `pull` and `up -d`. For example, `./deploy.sh app --singleton conversion-attributor` recreates only that container.

**7. Re-read records the stream skips.**
The Fluvio stream (client 0.50.1, server 0.18.1) skips the first record of a fetch that follows a full one, about one record per megabyte. A consumer that keeps up never fills a fetch. One reading a backlog, which happens after every restart, loses a record per megabyte: three restarts during a burst lost one event each. A read that starts exactly at the skipped offset returns it.
So the consumer checks that offsets are contiguous. On a gap, it reads the missing offsets with a separate consumer that has no name, and adds them to the batch ahead of the record that showed the gap. Committing that record's offset therefore never passes an unstored one. If the re-read fails or returns other offsets, the consumer reconnects from the last commit. `conversion_stream_skipped_total` counts the re-read records.
*Alternatives:*
- A larger `max_bytes` would only space the gaps further apart.
- No newer client exists, and upgrading the server is outside this change.
- Reconnecting from the last commit on every gap could land on the same fetch boundary again.

## Risks / Trade-offs

- [Click consumers have the same skip] → Click Tracker and Click Aggregator read Fluvio the same way and probably lose clicks when catching up on a backlog. This change doesn't touch them; it's a follow-up change.
- [Both processes attribute during cutover] → Harmless: inserts are idempotent and the reconciler is safe to run concurrently. Two consumers in one Fluvio consumer group on one partition may both store a record, and deduplication absorbs that.
- [The new container is not deployed while the aggregator without conversions is] → Attribution stops, though events stay in the stream and are attributed once it starts. The migration order prevents this, and the `conversion_events_waiting` metric disappearing from Prometheus makes it visible.
- [A crash loop restarts quickly forever] → Acceptable on a single node. Docker's restart backoff applies, and `conversion_errors_total` plus container restarts show the loop.
- [The `click_stream` schema becomes a cross-service contract] → It already is one. `store.rs` names its columns, and the ignored integration tests run against the migrated schema.
- [Every Dockerfile has to list the new member] → A one-line `COPY` per Dockerfile. Missing one fails that image's build visibly.

## Migration Plan

1. Build and publish the `conversion-attributor` image. `click-aggregator` still contains conversions at this point.
2. Deploy `conversion-attributor` on app-node-1 alone. Both processes now attribute, which is safe. Check that its metrics are scraped and that `conversion_records_total` increases.
3. Deploy the `click-aggregator` build without conversions. Check that click totals keep increasing and that the aggregator no longer exports `conversion_*` metrics.

Rollback: before step 3, stop the new container. After step 3, redeploy the previous `click-aggregator` tag, which still contains conversions, and then stop the new container.
