//! Conversion events: stored from their own stream, then matched to clicks.

pub mod attribution;
pub mod consumer;
pub mod metrics_server;
pub mod reconciler;
pub mod record;
pub mod settings;
pub mod store;
#[cfg(test)]
mod store_tests;

use std::{collections::HashMap, future::Future, time::Duration};

use anyhow::{anyhow, Result};
use lazy_static::lazy_static;
use prometheus::{
    register_int_counter, register_int_counter_vec, register_int_gauge, IntCounter, IntCounterVec,
    IntGauge,
};
use tokio::task::{Id, JoinSet};
use tokio_util::sync::CancellationToken;

use settings::Settings;
use store::ConversionStore;

lazy_static! {
    pub(crate) static ref RECORDS: IntCounterVec = register_int_counter_vec!(
        "conversion_records_total",
        "Conversion records by what became of them",
        &["outcome"]
    )
    .unwrap();
    pub(crate) static ref WAITING: IntGauge = register_int_gauge!(
        "conversion_events_waiting",
        "Conversion events waiting for their click"
    )
    .unwrap();
    pub(crate) static ref LATE: IntGauge = register_int_gauge!(
        "conversion_events_late",
        "Conversion events counted as unattributed whose click is still looked for"
    )
    .unwrap();
    pub(crate) static ref SKIPPED: IntCounter = register_int_counter!(
        "conversion_stream_skipped_total",
        "Records the conversion stream skipped, which were read again"
    )
    .unwrap();
    pub(crate) static ref ERRORS: IntCounterVec = register_int_counter_vec!(
        "conversion_errors_total",
        "Failed conversion operations, which are retried",
        &["operation"]
    )
    .unwrap();
}

const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Tasks that run until cancelled. Any of them ending stops them all.
#[derive(Default)]
pub struct Tasks {
    set: JoinSet<()>,
    names: HashMap<Id, &'static str>,
}

impl Tasks {
    pub fn spawn(&mut self, name: &'static str, task: impl Future<Output = ()> + Send + 'static) {
        let id = self.set.spawn(task).id();
        self.names.insert(id, name);
    }

    /// Waits for the first task to end. Returns `Ok` when it ended because
    /// `token` was cancelled, and otherwise an error naming it, so that the
    /// process exits and is restarted. The other tasks are cancelled, then
    /// aborted when this is dropped.
    pub async fn supervise(mut self, token: &CancellationToken) -> Result<()> {
        let ended = self.set.join_next_with_id().await;
        let shutdown = token.is_cancelled();
        token.cancel();
        let name = |id: &Id| self.names.get(id).copied().unwrap_or("unknown");
        match ended {
            None => Err(anyhow!("nothing was started")),
            Some(_) if shutdown => Ok(()),
            Some(Ok((id, ()))) => Err(anyhow!("{} stopped", name(&id))),
            Some(Err(e)) if e.is_panic() => Err(anyhow!("{} panicked", name(&e.id()))),
            Some(Err(e)) => Err(anyhow!("{} was cancelled", name(&e.id()))),
        }
    }
}

/// Adds the consumer, the reconciler and the late re-checks to `tasks`.
pub fn spawn(settings: &Settings, token: &CancellationToken, tasks: &mut Tasks) {
    let store = ConversionStore::new(&settings.clickhouse);

    let (stream, consumer_store, consumer_token) =
        (settings.stream.clone(), store.clone(), token.clone());
    tasks.spawn("consume", async move {
        repeat("consume", RETRY_DELAY, &consumer_token, || {
            consumer::consume(&stream, &consumer_store)
        })
        .await;
    });

    let (interval, reconcile_store, reconcile_token) = (
        Duration::from_millis(settings.intervals.reconcile_millis),
        store.clone(),
        token.clone(),
    );
    tasks.spawn("reconcile", async move {
        repeat("reconcile", interval, &reconcile_token, || async {
            reconciler::reconcile(&reconcile_store, chrono::Utc::now()).await.map(drop)
        })
        .await;
    });

    let (interval, late_token) = (
        Duration::from_millis(settings.intervals.late_recheck_millis),
        token.clone(),
    );
    tasks.spawn("recheck_late", async move {
        repeat("recheck_late", interval, &late_token, || async {
            reconciler::recheck_late(&store, chrono::Utc::now()).await.map(drop)
        })
        .await;
    });
}

/// Runs `operation` until cancelled, with a pause after each run. Errors are
/// counted and retried; panics end the task.
async fn repeat<F, T>(name: &str, pause: Duration, token: &CancellationToken, operation: F)
where
    F: Fn() -> T,
    T: Future<Output = Result<()>>,
{
    loop {
        tokio::select! {
            _ = token.cancelled() => return,
            result = operation() => {
                if let Err(e) = result {
                    ERRORS.with_label_values(&[name]).inc();
                    tracing::error!(error = %format!("{e:#}"), "Conversions: {name} failed");
                }
            }
        }
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep(pause) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forever(token: &CancellationToken) -> impl Future<Output = ()> + Send + 'static {
        let token = token.clone();
        async move { token.cancelled().await }
    }

    #[tokio::test]
    async fn a_panic_stops_everything() {
        let token = CancellationToken::new();
        let mut tasks = Tasks::default();
        tasks.spawn("waits", forever(&token));
        tasks.spawn("breaks", async { panic!("broken") });
        let error = tasks.supervise(&token).await.unwrap_err();
        assert_eq!(error.to_string(), "breaks panicked");
        assert!(token.is_cancelled());
    }

    #[tokio::test]
    async fn a_task_returning_stops_everything() {
        let token = CancellationToken::new();
        let mut tasks = Tasks::default();
        tasks.spawn("waits", forever(&token));
        tasks.spawn("returns", async {});
        let error = tasks.supervise(&token).await.unwrap_err();
        assert_eq!(error.to_string(), "returns stopped");
    }

    #[tokio::test]
    async fn cancelling_is_a_clean_stop() {
        let token = CancellationToken::new();
        let mut tasks = Tasks::default();
        tasks.spawn("waits", forever(&token));
        tasks.spawn("also waits", forever(&token));
        token.cancel();
        tasks.supervise(&token).await.unwrap();
    }

    #[tokio::test]
    async fn errors_are_retried_in_place() {
        let token = CancellationToken::new();
        let runs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (counted, stop) = (runs.clone(), token.clone());
        repeat("test", Duration::ZERO, &token, || {
            let (runs, stop) = (counted.clone(), stop.clone());
            async move {
                if runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 2 {
                    stop.cancel();
                }
                Err(anyhow!("store unavailable"))
            }
        })
        .await;
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 3);
    }
}
