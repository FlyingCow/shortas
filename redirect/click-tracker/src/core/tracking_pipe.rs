use anyhow::Result;

use super::TrackingPipeContext;

#[async_trait::async_trait]
pub trait TrackingModule {
    async fn execute(&mut self, context: &mut TrackingPipeContext) -> Result<()>;
}
