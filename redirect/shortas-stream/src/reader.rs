//! Reads a stream in batches and commits a batch's position only after it was
//! handled, so a record is never committed before it was stored or passed on.

use std::{ops::Range, time::Duration};

use anyhow::{anyhow, bail, Context, Result};
use fluvio::{
    consumer::{ConsumerConfigExtBuilder, ConsumerStream, OffsetManagementStrategy, Record as FluvioRecord},
    Fluvio, FluvioClusterConfig, Offset,
};
use futures::StreamExt;
use prometheus::{IntCounter, Opts};
use tokio::time::{timeout, timeout_at, Instant};
use tokio_util::sync::CancellationToken;

use crate::sequence::Sequence;

const COMMIT_TIMEOUT: Duration = Duration::from_secs(10);
const REREAD_TIMEOUT: Duration = Duration::from_secs(10);
const RECONNECT_DELAY: Duration = Duration::from_secs(3);

/// Where to read and how much at a time.
#[derive(Debug, Clone)]
pub struct ReaderConfig {
    pub host: String,
    pub topic: String,
    /// Positions are committed under this name.
    pub consumer: String,
    /// Most records in a batch.
    pub max_batch: usize,
    /// Longest a batch waits for more records after its first.
    pub batch_time: Duration,
}

/// A record and its position in the stream.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub offset: i64,
    pub value: Vec<u8>,
}

/// Counters of a reader, named after its service.
#[derive(Clone)]
pub struct Counters {
    /// Records the stream skipped, which were read again.
    pub skipped: IntCounter,
    /// Records a handler could not read. Handlers count these.
    pub unreadable: IntCounter,
    /// Reads that failed and were started again.
    pub errors: IntCounter,
}

impl Counters {
    /// Registers `{prefix}_stream_skipped_total`, `{prefix}_unreadable_total`
    /// and `{prefix}_stream_errors_total`. Once per process.
    pub fn register(prefix: &str) -> Result<Self> {
        let counters = Self::unregistered(prefix)?;
        for counter in [&counters.skipped, &counters.unreadable, &counters.errors] {
            prometheus::register(Box::new(counter.clone()))?;
        }
        Ok(counters)
    }

    pub fn unregistered(prefix: &str) -> Result<Self> {
        let counter = |name: &str, help: &str| IntCounter::with_opts(Opts::new(format!("{prefix}_{name}"), help));
        Ok(Self {
            skipped: counter("stream_skipped_total", "Records the stream skipped, which were read again")?,
            unreadable: counter("unreadable_total", "Records that could not be read, which were skipped")?,
            errors: counter("stream_errors_total", "Reads of the stream that failed and were started again")?,
        })
    }
}

/// Handles a batch. Returning an error leaves the batch uncommitted: it is
/// read again after reconnecting.
#[async_trait::async_trait]
pub trait Handler: Send {
    async fn handle(&mut self, records: &[Record]) -> Result<()>;
}

/// A stream with a position. The reader is written against this, so its
/// batching and commits can be tested without Fluvio.
#[async_trait::async_trait]
pub trait Source: Send {
    /// The next record, `None` when the stream ended.
    async fn next(&mut self) -> Option<Result<Record>>;
    /// Commits the position after the last record `next` returned.
    async fn commit(&mut self) -> Result<()>;
    /// Reads the records at `offsets`, without changing the position.
    async fn reread(&mut self, offsets: Range<i64>) -> Result<Vec<Record>>;
}

/// Reads and handles batches until `token` is cancelled, reconnecting after
/// errors. The batch being handled is finished and committed first.
pub async fn run<H: Handler>(
    config: &ReaderConfig,
    handler: &mut H,
    counters: &Counters,
    token: &CancellationToken,
) {
    while !token.is_cancelled() {
        let result = async {
            let mut source = FluvioSource::connect(config).await?;
            read(&mut source, config, handler, counters, token).await
        }
        .await;
        match result {
            Ok(()) => return,
            Err(e) => {
                counters.errors.inc();
                tracing::error!(topic = %config.topic, error = %format!("{e:#}"), "Reading the stream failed; reconnecting");
            }
        }
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep(RECONNECT_DELAY) => {}
        }
    }
}

/// Handles batches from `source` until `token` is cancelled or something
/// fails. Each batch is committed once handled.
pub async fn read<S: Source, H: Handler>(
    source: &mut S,
    config: &ReaderConfig,
    handler: &mut H,
    counters: &Counters,
    token: &CancellationToken,
) -> Result<()> {
    let mut sequence = Sequence::default();
    loop {
        let first = tokio::select! {
            biased;
            _ = token.cancelled() => return Ok(()),
            first = source.next() => first,
        };
        let first = first.ok_or_else(|| anyhow!("the stream ended"))??;
        let mut batch = Vec::new();
        take(source, &mut sequence, counters, first, &mut batch).await?;

        let deadline = Instant::now() + config.batch_time;
        while batch.len() < config.max_batch {
            let next = tokio::select! {
                biased;
                _ = token.cancelled() => break,
                next = timeout_at(deadline, source.next()) => next,
            };
            match next {
                Ok(Some(record)) => take(source, &mut sequence, counters, record?, &mut batch).await?,
                // An ended stream is noticed on the next read.
                Ok(None) | Err(_) => break,
            }
        }

        handler.handle(&batch).await?;
        source.commit().await?;
    }
}

/// Adds `record` to `batch`, after any records the stream skipped before it.
async fn take<S: Source>(
    source: &mut S,
    sequence: &mut Sequence,
    counters: &Counters,
    record: Record,
    batch: &mut Vec<Record>,
) -> Result<()> {
    let skipped = sequence.read(record.offset);
    if !skipped.is_empty() {
        tracing::warn!(?skipped, "The stream skipped records; reading them again");
        let found = source.reread(skipped.clone()).await?;
        let offsets: Vec<i64> = found.iter().map(|r| r.offset).collect();
        if offsets != skipped.clone().collect::<Vec<_>>() {
            bail!("reading skipped records {skipped:?} returned offsets {offsets:?}");
        }
        counters.skipped.inc_by(skipped.end.abs_diff(skipped.start));
        batch.extend(found);
    }
    batch.push(record);
    Ok(())
}

/// A partition of a Fluvio topic, read under a consumer name.
///
/// A position committed through a stream whose `next` was ever cancelled is
/// never flushed: flushing waits forever. Batches end by timing out a `next`,
/// so positions are committed through a short-lived stream instead, which
/// reads only the last handled record and commits it (about 10 ms).
pub struct FluvioSource {
    fluvio: Fluvio,
    topic: String,
    consumer: String,
    /// Offset of the last record `next` returned.
    last: Option<i64>,
    stream: std::pin::Pin<Box<dyn ConsumerStream<Item = std::result::Result<FluvioRecord, fluvio::dataplane::link::ErrorCode>> + Send>>,
}

impl FluvioSource {
    /// Starts after the consumer's committed position, or at the beginning.
    pub async fn connect(config: &ReaderConfig) -> Result<Self> {
        let fluvio = Fluvio::connect_with_config(&FluvioClusterConfig::new(config.host.clone()))
            .await
            .context("connecting failed")?;
        let consumer = ConsumerConfigExtBuilder::default()
            .topic(config.topic.clone())
            .offset_consumer(config.consumer.clone())
            .offset_start(Offset::beginning())
            .offset_strategy(OffsetManagementStrategy::Manual)
            .build()?;
        let stream = fluvio.consumer_with_config(consumer).await?;
        Ok(Self {
            fluvio,
            topic: config.topic.clone(),
            consumer: config.consumer.clone(),
            last: None,
            stream: Box::pin(stream),
        })
    }
}

fn record(r: FluvioRecord) -> Record {
    Record {
        offset: r.offset(),
        value: r.value().to_vec(),
    }
}

#[async_trait::async_trait]
impl Source for FluvioSource {
    async fn next(&mut self) -> Option<Result<Record>> {
        let next = self.stream.next().await?;
        let next = next.map(record).map_err(|e| anyhow!("{e}"));
        if let Ok(record) = &next {
            self.last = Some(record.offset);
        }
        Some(next)
    }

    async fn commit(&mut self) -> Result<()> {
        let Some(last) = self.last else {
            return Ok(());
        };
        let config = ConsumerConfigExtBuilder::default()
            .topic(self.topic.clone())
            .offset_consumer(self.consumer.clone())
            .offset_start(Offset::absolute(last)?)
            .offset_strategy(OffsetManagementStrategy::Manual)
            .build()?;
        let fluvio = &self.fluvio;
        timeout(COMMIT_TIMEOUT, async {
            let mut stream = fluvio.consumer_with_config(config).await?;
            let found = stream
                .next()
                .await
                .context("the stream ended while committing")?
                .map_err(|e| anyhow!("{e}"))?;
            if found.offset() != last {
                bail!("committing {last} read offset {}", found.offset());
            }
            stream.offset_commit().await.map_err(|e| anyhow!("{e}"))?;
            stream.offset_flush().await.map_err(|e| anyhow!("{e}"))
        })
        .await
        .context("committing the position timed out")?
        .context("committing the position failed")
    }

    async fn reread(&mut self, offsets: Range<i64>) -> Result<Vec<Record>> {
        let config = ConsumerConfigExtBuilder::default()
            .topic(self.topic.clone())
            .offset_start(Offset::absolute(offsets.start)?)
            .build()?;
        let mut stream = self.fluvio.consumer_with_config(config).await?;
        let mut records = Vec::new();
        for _ in offsets {
            let found = timeout(REREAD_TIMEOUT, stream.next())
                .await
                .context("reading skipped records timed out")?
                .context("the stream ended while reading skipped records")?
                .map_err(|e| anyhow!("{e}"))?;
            records.push(record(found));
        }
        Ok(records)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// Yields `offsets` (some may be skipped), then waits forever.
    struct Fake {
        stream: VecDeque<i64>,
        last: Option<i64>,
        committed: Vec<i64>,
        reread: Vec<Range<i64>>,
    }

    impl Fake {
        fn new(offsets: impl IntoIterator<Item = i64>) -> Self {
            Self { stream: offsets.into_iter().collect(), last: None, committed: vec![], reread: vec![] }
        }
    }

    fn at(offset: i64) -> Record {
        Record { offset, value: offset.to_string().into_bytes() }
    }

    #[async_trait::async_trait]
    impl Source for Fake {
        async fn next(&mut self) -> Option<Result<Record>> {
            match self.stream.pop_front() {
                Some(offset) => {
                    self.last = Some(offset);
                    Some(Ok(at(offset)))
                }
                None => futures::future::pending().await,
            }
        }
        async fn commit(&mut self) -> Result<()> {
            self.committed.extend(self.last);
            Ok(())
        }
        async fn reread(&mut self, offsets: Range<i64>) -> Result<Vec<Record>> {
            self.reread.push(offsets.clone());
            Ok(offsets.map(at).collect())
        }
    }

    /// Records batches; fails the batch numbered `fail_at`, and cancels
    /// `token` after `stop_after` batches.
    struct Collect {
        batches: Vec<Vec<i64>>,
        fail_at: Option<usize>,
        stop_after: usize,
        token: CancellationToken,
    }

    #[async_trait::async_trait]
    impl Handler for Collect {
        async fn handle(&mut self, records: &[Record]) -> Result<()> {
            if self.fail_at == Some(self.batches.len()) {
                bail!("store unavailable");
            }
            self.batches.push(records.iter().map(|r| r.offset).collect());
            if self.batches.len() == self.stop_after {
                self.token.cancel();
            }
            Ok(())
        }
    }

    fn config(max_batch: usize) -> ReaderConfig {
        ReaderConfig {
            host: String::new(),
            topic: "t".into(),
            consumer: "c".into(),
            max_batch,
            batch_time: Duration::from_millis(20),
        }
    }

    fn collect(token: &CancellationToken, stop_after: usize) -> Collect {
        Collect { batches: vec![], fail_at: None, stop_after, token: token.clone() }
    }

    #[tokio::test]
    async fn commits_each_batch_after_handling_it() {
        let token = CancellationToken::new();
        let mut source = Fake::new(0..7);
        let mut handler = collect(&token, 3);
        let counters = Counters::unregistered("t").unwrap();
        read(&mut source, &config(3), &mut handler, &counters, &token).await.unwrap();
        assert_eq!(handler.batches, [vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        assert_eq!(source.committed, [2, 5, 6]);
    }

    #[tokio::test]
    async fn a_failed_batch_is_not_committed() {
        let token = CancellationToken::new();
        let mut source = Fake::new(0..6);
        let mut handler = Collect { fail_at: Some(1), ..collect(&token, 9) };
        let counters = Counters::unregistered("t").unwrap();
        let error = read(&mut source, &config(3), &mut handler, &counters, &token).await.unwrap_err();
        assert_eq!(error.to_string(), "store unavailable");
        assert_eq!(source.committed, [2]);
    }

    #[tokio::test]
    async fn skipped_records_are_read_again_in_order() {
        let token = CancellationToken::new();
        let mut source = Fake::new([0, 1, 3, 4, 7]);
        let mut handler = collect(&token, 1);
        let counters = Counters::unregistered("t").unwrap();
        read(&mut source, &config(100), &mut handler, &counters, &token).await.unwrap();
        assert_eq!(handler.batches, [vec![0, 1, 2, 3, 4, 5, 6, 7]]);
        assert_eq!(source.reread, [2..3, 5..7]);
        assert_eq!(counters.skipped.get(), 3);
        assert_eq!(source.committed, [7]);
    }

    #[tokio::test]
    async fn cancelling_finishes_and_commits_the_batch() {
        let token = CancellationToken::new();
        let mut source = Fake::new(0..2);
        let mut handler = collect(&token, 9);
        let counters = Counters::unregistered("t").unwrap();
        let stop = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(5)).await;
            stop.cancel();
        });
        let mut long = config(100);
        long.batch_time = Duration::from_secs(60);
        read(&mut source, &long, &mut handler, &counters, &token).await.unwrap();
        assert_eq!(handler.batches, [vec![0, 1]]);
        assert_eq!(source.committed, [1]);
    }
}
