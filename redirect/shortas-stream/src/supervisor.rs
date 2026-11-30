//! Runs named tasks until one stops: then the process should exit, so that
//! it is restarted.

use std::{collections::HashMap, future::Future, time::Duration};

use anyhow::{anyhow, Result};
use tokio::task::{Id, JoinSet};
use tokio_util::sync::CancellationToken;

/// Longest the other tasks get to finish once one stopped. Docker kills a
/// container 10 seconds after asking it to stop.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(8);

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
    /// process exits and is restarted. The other tasks are cancelled and get
    /// `DRAIN_TIMEOUT` to finish; any still running are then aborted.
    pub async fn supervise(mut self, token: &CancellationToken) -> Result<()> {
        let ended = self.set.join_next_with_id().await;
        let shutdown = token.is_cancelled();
        token.cancel();
        // The others finish what they are doing, such as storing and
        // committing a batch, before the process exits.
        if tokio::time::timeout(DRAIN_TIMEOUT, async { while self.set.join_next().await.is_some() {} })
            .await
            .is_err()
        {
            tracing::error!("Tasks did not stop within {DRAIN_TIMEOUT:?}");
        }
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
    async fn stopping_waits_for_tasks_to_finish() {
        let token = CancellationToken::new();
        let finished = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut tasks = Tasks::default();
        tasks.spawn("ends at once", forever(&token));
        let (stop, done) = (token.clone(), finished.clone());
        tasks.spawn("finishes a batch", async move {
            stop.cancelled().await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        token.cancel();
        tasks.supervise(&token).await.unwrap();
        assert!(finished.load(std::sync::atomic::Ordering::SeqCst));
    }
}
