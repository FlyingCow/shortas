use std::{ops::Range, time::Duration};

use anyhow::{bail, Context, Result};
use chrono::Utc;
use fluvio::{
    consumer::{ConsumerConfigExtBuilder, ConsumerStream, OffsetManagementStrategy},
    Fluvio, FluvioClusterConfig, Offset,
};
use futures::StreamExt;
use tokio::time::{timeout, timeout_at, Instant};

use crate::settings::Stream;

use super::{
    record::ConversionRecord,
    store::{Batch, ConversionStore},
    RECORDS, SKIPPED,
};

const MAX_BATCH: usize = 1_000;
const BATCH_TIME: Duration = Duration::from_millis(500);
const COMMIT_TIME: Duration = Duration::from_secs(1);
const COMMIT_TIMEOUT: Duration = Duration::from_secs(10);
const REREAD_TIMEOUT: Duration = Duration::from_secs(10);

/// Finds offsets the stream skipped. The stream skips the first record of a
/// fetch that follows a full one (about every megabyte, so mostly when reading
/// a backlog), and offsets of a partition have no gaps otherwise.
#[derive(Debug, Default)]
pub struct Sequence {
    next: Option<i64>,
}

impl Sequence {
    /// Notes that `offset` was read. Returns the offsets skipped before it.
    pub fn read(&mut self, offset: i64) -> Range<i64> {
        let skipped = match self.next {
            Some(next) if offset > next => next..offset,
            _ => offset..offset,
        };
        self.next = Some(self.next.map_or(offset + 1, |next| next.max(offset + 1)));
        skipped
    }
}

/// Stores records until something fails. Offsets are committed only after
/// their records are stored, and the last of a burst with the next record.
/// Records the stream skipped are read again first. Records may be stored
/// again after a restart, which changes nothing.
pub async fn consume(settings: &Stream, store: &ConversionStore) -> Result<()> {
    let fluvio = Fluvio::connect_with_config(&FluvioClusterConfig::new(settings.host.clone()))
        .await
        .context("connecting failed")?;
    let config = ConsumerConfigExtBuilder::default()
        .topic(settings.topic.clone())
        .offset_consumer(settings.consumer.clone())
        .offset_start(Offset::beginning())
        .offset_strategy(OffsetManagementStrategy::Manual)
        .build()?;
    let mut stream = fluvio.consumer_with_config(config).await?;

    let mut sequence = Sequence::default();
    let mut last_commit: Option<Instant> = None;
    loop {
        let Some(first) = stream.next().await else {
            bail!("the stream ended");
        };
        let first = first.map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut records = Vec::new();
        take(&fluvio, settings, &mut sequence, first.offset(), first.value(), &mut records).await?;

        // A cancelled `next` keeps the stream locked, and committing would wait
        // for it forever. So commits follow a record directly, without
        // waiting for more.
        let commit = last_commit.is_none_or(|at| at.elapsed() >= COMMIT_TIME);
        if !commit {
            let deadline = Instant::now() + BATCH_TIME;
            while records.len() < MAX_BATCH {
                match timeout_at(deadline, stream.next()).await {
                    Ok(Some(record)) => {
                        let record = record.map_err(|e| anyhow::anyhow!("{e}"))?;
                        let (offset, value) = (record.offset(), record.value());
                        take(&fluvio, settings, &mut sequence, offset, value, &mut records).await?;
                    }
                    // An ended stream is noticed on the next read.
                    Ok(None) | Err(_) => break,
                }
            }
        }

        store_batch(store, records.iter().map(Vec::as_slice)).await?;
        if commit {
            timeout(COMMIT_TIMEOUT, async {
                stream.offset_commit().await?;
                stream.offset_flush().await
            })
            .await
            .context("committing offsets timed out")?
            .context("committing offsets failed")?;
            last_commit = Some(Instant::now());
        }
    }
}

/// Adds a record read at `offset` to `records`, after any the stream skipped
/// before it. Those are read again first, so that committing the record's
/// offset never passes one that was not stored.
async fn take(
    fluvio: &Fluvio,
    settings: &Stream,
    sequence: &mut Sequence,
    offset: i64,
    value: &[u8],
    records: &mut Vec<Vec<u8>>,
) -> Result<()> {
    let skipped = sequence.read(offset);
    if !skipped.is_empty() {
        tracing::warn!(?skipped, "The conversion stream skipped records; reading them again");
        records.extend(reread(fluvio, settings, skipped.clone()).await?);
        SKIPPED.inc_by(skipped.end.abs_diff(skipped.start));
    }
    records.push(value.to_vec());
    Ok(())
}

/// Reads the records at `offsets`, without committing anything.
async fn reread(fluvio: &Fluvio, settings: &Stream, offsets: Range<i64>) -> Result<Vec<Vec<u8>>> {
    let config = ConsumerConfigExtBuilder::default()
        .topic(settings.topic.clone())
        .offset_start(Offset::absolute(offsets.start)?)
        .build()?;
    let mut stream = fluvio.consumer_with_config(config).await?;
    let mut records = Vec::new();
    for expected in offsets {
        let record = timeout(REREAD_TIMEOUT, stream.next())
            .await
            .context("reading skipped records timed out")?
            .context("the stream ended while reading skipped records")?
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        // Failing leaves the offset uncommitted, so the records are read
        // again after reconnecting.
        if record.offset() != expected {
            bail!("expected offset {expected} when reading skipped records, got {}", record.offset());
        }
        records.push(record.value().to_vec());
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::Sequence;

    #[test]
    fn finds_skipped_offsets() {
        let mut sequence = Sequence::default();
        let read: Vec<_> = [40, 41, 43, 44, 48, 49].iter().map(|&o| sequence.read(o)).collect();
        assert_eq!(read, [40..40, 41..41, 42..43, 44..44, 45..48, 49..49]);
    }

    #[test]
    fn the_first_offset_and_repeats_skip_nothing() {
        let mut sequence = Sequence::default();
        assert!(sequence.read(1_000).is_empty());
        // Records read again, such as after reconnecting, are not gaps.
        assert!(sequence.read(998).is_empty());
        assert!(sequence.read(1_001).is_empty());
        assert_eq!(sequence.read(1_003), 1_002..1_003);
    }
}

/// Stores records, deciding events whose click is already stored.
pub async fn store_batch<'a>(
    store: &ConversionStore,
    payloads: impl Iterator<Item = &'a [u8]>,
) -> Result<()> {
    let records: Vec<Result<ConversionRecord>> = payloads
        .map(|payload| serde_json::from_slice(payload).map_err(anyhow::Error::from))
        .collect();
    let mut ids: Vec<&str> = records
        .iter()
        .flatten()
        .filter(|r| r.rejection.is_none() && !r.is_refund())
        .filter_map(|r| r.click_id.as_deref())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let clicks = store.clicks(&ids).await?;

    let now = Utc::now();
    let mut batch = Batch::default();
    let mut outcomes = Vec::new();
    for record in &records {
        let outcome = match record {
            Ok(record) => batch.add(record, &clicks, now),
            Err(error) => Err(anyhow::anyhow!("{error}")),
        };
        // Skipped, or it would block every later record.
        outcomes.push(outcome.unwrap_or_else(|e| {
            tracing::error!(error = %e, "Skipping an unreadable conversion record");
            "unreadable"
        }));
    }
    store.insert(batch).await?;
    for outcome in outcomes {
        RECORDS.with_label_values(&[outcome]).inc();
    }
    Ok(())
}
