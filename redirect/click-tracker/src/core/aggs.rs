use anyhow::Result;

use super::ClickStreamItem;

#[async_trait::async_trait()]
pub trait ClickAggsRegistrar {
    async fn register(&self, click: ClickStreamItem) -> Result<()>;

    /// Returns once every registered click is published.
    async fn flush(&self) -> Result<()> {
        Ok(())
    }
}
