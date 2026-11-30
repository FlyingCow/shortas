# Design

## Context

The click path is: Click Router → `hit-stream-main` → Click Tracker (location, session, user agent) → `click-aggs-main` → Click Aggregator → ClickHouse `click_stream`. Thirteen materialized views sum clicks from `click_stream` as rows are inserted.

A local burst of 50,000 redirects (about 9,500 a second) stored 43,186 clicks. The losses had these causes:

- **Router publishing (4,425 clicks).** `hit_registrar.rs` sends clicks one at a time from a 20,000-click queue and drops new ones when it is full. Production `batch_size = 500` is in bytes and a click is 398 bytes, so every click is its own gzipped batch and round trip. With 1 MB batches the same burst lost nothing.
- **Aggregator end of burst (2,389 clicks).** The `Inserter` streams rows into one open INSERT and only ends it when `register` is called again. After the burst it stayed open, and ClickHouse dropped it after its 30-second receive timeout (`SOCKET_TIMEOUT`). The next click failed on the dead insert too.
- **Untested but present:**
  - The readers' `while let Some(Ok(record))` ends quietly on a stream error.
  - An unreadable record panics the reader task. `App::run` `expect`s it and never restarts it, while `/health` stays green.
  - Readers use `OffsetManagementStrategy::Auto` with a 10-second flush, so a crash loses whatever sits in the channels: up to 5,000 clicks in the tracker.
  - The Fluvio stream skips about one record per megabyte when reading a backlog (found in `separate-conversion-attribution`).
  - Workers and readers call blocking `flume` `send`/`recv` inside async tasks.
  - Tracker production also uses `batch_size = 500`, and a failed publish is logged and dropped.

## Goals / Non-Goals

**Goals:**
- No click loss from bursts, ends of bursts, stream errors, unreadable records, restarts or backlog reads (see `specs/click-recording/spec.md`).
- At least once: duplicates only for clicks read shortly before a crash (decided with the user).
- Loss, retries and skips visible in metrics for each service.

**Non-Goals:**
- Exactly-once delivery: deterministic insert deduplication or reworking the 13 views.
- Partitioning topics or running more than one tracker or aggregator.
- Changing the click schema, topics, enrichment, or what redirects return.
- AWS infrastructure.

## Decisions

**1. Publish in 512 KiB batches.**
- Router and tracker production configs set `batch_size = 524288` and keep `linger = 100` ms, so a quiet click still leaves within 100 ms.
- Not 1 MB: Fluvio's maximum request size is 1 MB, and a full 1 MB batch plus its overhead exceeds it. The SPU then rejects the whole batch. Measured at 21,800 redirects a second: about 49,000 of 50,000 clicks lost, with one log line per rejected batch. At 7,700 a second the 100 ms linger never filled a batch, which is why the first measurement missed it.
- The router keeps its non-blocking 20,000-click queue. Redirects must never wait, and a full queue now only happens when the stream is down.
- Measured: 0 drops at 7,700 to 9,500 redirects a second locally.
- *Alternative:* a bigger queue. Rejected: it only delays the overflow when throughput is the limit.

**2. A shared stream reader, `redirect/shortas-stream`.**
It is a small crate the tracker, the aggregator and conversion-attributor all use:
- It connects with a named consumer and manual offsets, starting from the committed position.
- It reads batches of up to N records or T milliseconds.
- It re-reads skipped offsets, moving `Sequence` and `reread` out of conversion-attributor.
- It hands each batch to a handler, and commits the batch's last offset only after the handler returns `Ok`.
- An unreadable record is passed through as raw bytes, so handlers count and skip it.
- A stream error ends `read`, and the caller reconnects after a delay, from the committed position.
- Cancellation lets the current batch finish and commit before returning.

Fluvio only commits the last record a stream returned. A stream whose `next` was ever cancelled never finishes flushing: measured, it times out. A batch is closed by timing out a `next`, so the reader commits through a short-lived stream instead: it opens the same consumer at the batch's last offset, reads that one record, then commits and flushes, in about 11 ms. A new reader then resumes at the next offset, also measured. That is what lets every batch be committed, including the last one before a stop. The conversion consumer previously committed only on reads that were never cancelled, and so left the end of each burst uncommitted.

*Alternative:* copy the conversion consumer into each service. Rejected: three copies of subtle offset logic.

**3. The aggregator inserts each batch as one INSERT.**
- The handler converts the batch to rows and runs `client.insert(...)`, writing the rows and then `end()`.
- So an INSERT never stays open beyond one batch (≤ T, default 500 ms), and the 30-second timeout can't hit.
- The `Inserter`, its mutex, the flume channel and the worker tasks go away.
- A failed INSERT is retried with backoff and nothing is committed, so the batch is read again if the process dies meanwhile.
- *Alternative:* a timer that commits the `Inserter`. Rejected: committing offsets in step with an internally batching inserter is error-prone.

**4. The tracker enriches each batch concurrently, then publishes and waits for acknowledgement.**
- The handler runs the existing modules (init, location, session, user agent) on each click concurrently, at most `parallelism` at once.
- It publishes the results, then calls `producer.flush()`, so they are acknowledged before the read position is committed.
- A failed publish is retried with backoff instead of dropped. Retries are counted.
- This replaces the flume channel and the blocking `recv` in `tracking_pipe.rs`.
- *Trade-off:* a slow click holds back its batch. Batches are short (≤ 500 ms or 1,000 clicks), which bounds the effect.

**5. Supervision like conversion-attributor.**
- Each service runs its reader loop, which reconnects after stream errors, and its metrics server as named tasks.
- If any of them ends or panics, the process exits non-zero and Docker restarts it.
- SIGTERM cancels the token: the current batch finishes and commits, then the process exits 0.
- Once the first task ends, the supervisor cancels the others and waits up to 8 seconds for them, inside Docker's 10-second stop timeout. Before this, the metrics server ended first on SIGTERM and the process exited mid-batch. A deploy then repeated the last batch: 1,758 duplicates in the measured run, none after the change.
- `/health` is then true only while the process runs everything, as with the attributor.

**6. Metrics.**
- Router: `clicks_dropped_total` (queue full).
- Tracker (new metrics server, port 9093 in containers): `tracker_clicks_total{outcome}` and `tracker_publish_retries_total`.
- Aggregator: `aggregator_insert_retries_total`.
- Each service also exports `<service>_stream_skipped_total` and `<service>_unreadable_total`, from the shared reader.
- Hetzner and hetzner-budget Prometheus scrape the tracker.

## Risks / Trade-offs

- [The router publishes without waiting for acknowledgements, so a batch the stream rejects, or one pending when the producer reconnects, is lost and only one error is logged per batch] → Batches stay well under the request limit. Counting or retrying these losses would mean tracking acknowledgements in the router; not done in this change.
- [Duplicates after a crash inflate the views permanently] → Bounded by one batch per crash (≤ 1,000 clicks); a deploy uses SIGTERM and drains, so it causes none. Agreed with the user.
- [Session counts change on replay] → The session module counts in Redis, so a replayed click increments the session again. This only happens with crash duplicates.
- [Waiting for acknowledgements slows the tracker] → One flush per batch rather than per click. Measured: it caught up on a 50,000-click backlog in under 10 seconds.
- [The aggregator stores about 1,300 clicks a second (one 1,000-row INSERT feeding 13 views per batch)] → That is no slower than before, and above sustained production traffic. Bigger batches would be faster but raise the duplicates a crash can cause.
- [The tracker port 9093 clashes with Kafka's local host port] → Only the container port is used. It isn't published on the host locally, and Prometheus scrapes it over the Docker network.
- [The refactor touches all three readers at once] → conversion-attributor only switches to the shared crate and keeps its tests. Click readers are verified by the burst, end-of-burst, kill and SIGTERM checks in tasks.md.

## Migration Plan

1. Deploy click-aggregator, then click-tracker, then click-router. Each is independent, and topics and data are unchanged.
2. On first start with manual offsets, the readers resume from the positions their consumers committed under the auto strategy.
3. Rollback: redeploy the previous image of the service. Committed positions stay compatible.
