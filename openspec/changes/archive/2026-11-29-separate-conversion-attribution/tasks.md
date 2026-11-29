# Tasks

## 1. New crate

- [x] 1.1 Create `redirect/conversion-attributor` (library + binary) with only the dependencies the conversion code uses. Add it to `redirect/Cargo.toml` `members` and verify that `cargo build -p conversion-attributor` succeeds.
- [x] 1.2 Add `settings.rs` with its own `[stream]`, `[clickhouse]` (including `clicks_table`, default `click_stream`) and `[intervals]` config, loaded default → run mode → local → `APP__` environment, and add `config/default.toml` and `config/production.toml`. Verify with a unit test that the default file and an `APP__CLICKHOUSE__PASSWORD` override both deserialize.

## 2. Move attribution

- [x] 2.1 Move `attribution.rs`, `consumer.rs`, `reconciler.rs`, `record.rs`, `store.rs`, `store_tests.rs` and `mod.rs` (metrics and `repeat`) from `click-aggregator/src/conversions/` into the new crate, switching `ConversionStore` and the consumer to the new config types. Verify that `cargo test -p conversion-attributor` passes and that `cargo test -p conversion-attributor -- --ignored` passes against a migrated local ClickHouse.
- [x] 2.2 Add a metrics and health server (`/metrics`, `/health`; `METRICS_PORT`, default 9095) and the tracing and Loki setup, labelled `service=conversion-attributor`. Verify that `curl :9095/metrics` lists `conversion_records_total`, `conversion_events_waiting`, `conversion_events_late` and `conversion_errors_total`.
- [x] 2.3 Write `main.rs`: spawn consume, reconcile and recheck_late in a `JoinSet` alongside the metrics server, exit non-zero when the first task returns or panics (logging which one), and exit 0 on SIGTERM. Verify with a test that a panicking task makes the run function return an error, and by hand that `kill -TERM` exits 0.
- [x] 2.4 Make the consumer detect offsets the Fluvio stream skips, re-read them with a separate consumer before the record that showed the gap, and count them in `conversion_stream_skipped_total`. Verify with unit tests for gap detection, by replaying the whole local stream under a new consumer name (every skipped offset re-read, no events missing), and by killing the attributor during a 2,000-event burst (all stored, none twice).

## 3. Remove conversions from click-aggregator

- [x] 3.1 Delete `click-aggregator/src/conversions/`, the `conversions::start` call in `main.rs`, the `conversions` field in `settings.rs`, the `[conversions]` sections in `config/*.toml`, and the dependencies only it used. Verify that `cargo build -p click-aggregator` and `cargo test -p click-aggregator` pass and that `grep -rn conversion redirect/click-aggregator` finds nothing.

## 4. Build and images

- [x] 4.1 Add `redirect/conversion-attributor/Dockerfile`, modelled on click-aggregator's, with `HEALTHCHECK` on `/health` and a default `METRICS_PORT` of 9095. Add `COPY redirect/conversion-attributor/` to every other `redirect/*/Dockerfile`. Verify that `docker build -f redirect/<svc>/Dockerfile .` succeeds for all six redirect services.
- [x] 4.2 Add `conversion-attributor` to the `.github/workflows/docker-publish.yml` matrix and to `REDIRECT_PKGS` in the `Makefile`. Verify that `make` targets that iterate `REDIRECT_PKGS` (build, test, lint) succeed.

## 5. Local and Hetzner deployment

- [x] 5.1 Add a `conversion-attributor` service to `redirect/docker-compose.yml` that depends on `clickhouse-migrations` and `topic-setup` and exposes 9095. Verify by sending a test conversion event through the local stack and seeing it in `conversion_events`, and that restarting the container does not restart `click-aggregator`.
- [x] 5.2 Add `conversion-attributor` to `infra/hetzner/docker-compose.app.yml` in the `singleton` profile: image `${IMAGE_REGISTRY}/conversion-attributor:${CONVERSION_ATTRIBUTOR_TAG:-${IMAGE_TAG}}`, ClickHouse URL and password environment variables, port 9095, `restart: unless-stopped`. Add a scrape job `conversion-attributor` (`app-node-1:9095`) to `infra/hetzner/prometheus/prometheus.yml`. Verify that `docker compose -f docker-compose.app.yml --profile singleton config` is valid.
- [x] 5.3 Let `infra/hetzner/deploy.sh` take optional trailing service names, passed to `pull` and `up -d`. Document that, `CONVERSION_ATTRIBUTOR_TAG`, the new singleton and the cutover order from design.md in `infra/hetzner/README.md`. Verify that `./deploy.sh app --singleton conversion-attributor` runs only that service's `pull` and `up` (check with `bash -x` or a dry run).
- [x] 5.4 Update `docs/api/conversion-tracking.md` and any `redirect/readme.md` mention of where attribution runs. Verify that `grep -rn "aggregator" docs/api/conversion-tracking.md` no longer describes attribution as part of the aggregator.
- [x] 5.5 Add `conversion-attributor` to `infra/hetzner-budget/docker-compose.yml` (image `${CONVERSION_ATTRIBUTOR_TAG:-${IMAGE_TAG}}`, ClickHouse environment variables, `restart: unless-stopped`) and a `conversion-attributor:9095` scrape job to `infra/hetzner-budget/prometheus/prometheus.yml`. Verify that `docker compose -f infra/hetzner-budget/docker-compose.yml config` is valid and lists the service.

## 6. Integration check

- [x] 6.1 On the local stack, verify each scenario of the spec's "Independent failure" and "Self-recovery" requirements. Kill `conversion-attributor`: click totals keep increasing and the container comes back. Kill `click-aggregator`: conversion events are still stored. Restart the attributor mid-stream: the event count matches what was sent, with no duplicates.

## Workflow follow-up

- Run the cutover in design.md's Migration Plan on Hetzner: attributor first, then the aggregator without conversions.
- Archive the change after deployment is confirmed.
