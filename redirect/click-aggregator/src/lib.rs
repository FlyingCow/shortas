pub mod adapters;
pub mod core;
pub mod settings;
pub mod storer;

use std::time::Duration;

use shortas_stream::{Counters, ReaderConfig, Tasks};
use tokio_util::sync::CancellationToken;

use adapters::clickhouse::ClickhouseClickStreamStore;
pub use settings::Settings;

/// Most clicks in one INSERT, and so the most a crash can store twice.
const MAX_BATCH: usize = 1_000;
/// Longest a click waits for others before its batch is stored.
const BATCH_TIME: Duration = Duration::from_millis(500);

/// Adds the reader, which stores clicks from the stream until `token` is
/// cancelled, reconnecting after stream errors.
pub fn spawn(settings: &Settings, token: &CancellationToken, tasks: &mut Tasks) {
    let stream = &settings.fluvio.click_stream;
    let config = ReaderConfig {
        host: stream.host.clone(),
        topic: stream.topic.clone(),
        consumer: stream.consumer.clone(),
        max_batch: MAX_BATCH,
        batch_time: BATCH_TIME,
    };
    let counters = Counters::register("aggregator").expect("aggregator counters are registered once");
    let mut storer = storer::Storer {
        store: ClickhouseClickStreamStore::new(&settings.clickhouse.click_stream_store),
        counters: counters.clone(),
        token: token.clone(),
    };
    let token = token.clone();
    tasks.spawn("read", async move {
        shortas_stream::run(&config, &mut storer, &counters, &token).await;
    });
}
