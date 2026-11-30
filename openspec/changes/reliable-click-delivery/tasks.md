# Tasks

## 1. Router publishing

- [x] 1.1 Set `batch_size = 524288` (keep `linger = 100`; 1 MB exceeds Fluvio's request limit) in `redirect/click-router/config/production.toml` and add a `clicks_dropped_total` counter, incremented when the click queue is full. Verify with `ab -n 50000 -c 100` on the local stack: the counter stays 0, no "click queue is full" or "Failed to send a click" is logged, and 50,000 clicks reach the stream.
- [x] 1.2 Verify that a stream outage still never delays redirects: stop the `sc` container, send 1,000 redirects (all answered without extra delay), start it again, and check that the queued clicks are stored and `clicks_dropped_total` stays 0.

## 2. Shared stream reader

- [x] 2.1 Create `redirect/shortas-stream` (workspace member, `COPY` line in every `redirect/*/Dockerfile`, `Makefile` `REDIRECT_PKGS`). Move `Sequence` and the skipped-offset re-read from conversion-attributor into it, with their unit tests. Verify with `cargo test -p shortas-stream`.
- [x] 2.2 Add the batch reader: named consumer, manual offsets, batches of up to N records or T ms, skipped offsets re-read, a handler called per batch, commit only after the handler succeeds, unreadable records handed over as raw bytes, an error returned on stream failure, and the current batch finished on cancellation. Add `stream_skipped_total`-style counters with a service prefix. Verify with unit tests for batching and commit order, using a fake stream.
- [x] 2.3 Switch conversion-attributor's consumer to the shared reader. Verify that all its tests, including the ignored ClickHouse ones, pass, and that killing it during a 2,000-event burst still stores 2,000 with no duplicates.

## 3. Click Aggregator

- [x] 3.1 Replace the flume channel, worker tasks and `Inserter` with the shared reader and a handler that inserts each batch as one INSERT. Retry failed INSERTs with backoff without committing, and count them in `aggregator_insert_retries_total`. Count and skip unreadable records. Verify that a burst of 50,000 stores 50,000.
- [x] 3.2 Supervise the reader loop (reconnect after stream errors) and the metrics server like conversion-attributor: exit non-zero when a task ends or panics, drain and exit 0 on SIGTERM. Verify with unit tests for the supervisor, and verify that after a burst followed by 2 minutes of silence every click is stored and the next click is stored too.

## 4. Click Tracker

- [x] 4.1 Replace the flume channel and the blocking `recv` with the shared reader. The handler enriches a batch concurrently (at most `parallelism` at once), publishes the results, `flush`es, and only then lets the position be committed. Retry failed publishes with backoff, counted in `tracker_publish_retries_total`. Set production `batch_size = 524288`. Verify that a burst of 50,000 stores 50,000.
- [x] 4.2 Add a metrics and health server (container port 9093) with `tracker_clicks_total{outcome}`, `tracker_publish_retries_total` and the reader's counters, and supervise like the aggregator. Add the tracker scrape job and port to `infra/hetzner` (app-node-1) and `infra/hetzner-budget`, and to `redirect/monitoring` locally. Verify that `curl :9093/metrics` inside the container lists the counters and that both compose files pass `docker compose config`.
- [x] 4.3 Verify that an unreadable record in `hit-stream-main` is counted in the tracker's unreadable counter and that clicks after it are stored.

## 5. Integration checks

- [x] 5.1 Deploy during a burst: `docker stop` then `start` the tracker and then the aggregator while sending 50,000 redirects. Exactly 50,000 clicks are stored for the burst.
- [x] 5.2 Crash during a burst: `docker kill -s KILL`, then start the tracker and then the aggregator while sending 50,000 redirects. At least 50,000 are stored, and any extra are fewer than one batch per kill.
- [x] 5.3 Catching up: stop the tracker and the aggregator, send 50,000 redirects, start them, and check that 50,000 are stored and the skipped counters show the re-read gaps. (Measured: 50,000 stored once; no gaps occurred on the click topics, whose gzip batches hold hundreds of records. Re-reads were exercised on the conversion stream in 2.3.)
- [x] 5.4 Update `docs/architecture/index.md` (click path guarantees and the tracker's metrics) and the Hetzner README cutover notes (deploy order from design.md). Verify that the documented metrics names match `curl` output.

## Workflow follow-up

- Deploy on Hetzner in the order in design.md's Migration Plan.
- Archive the change after deployment is confirmed.
