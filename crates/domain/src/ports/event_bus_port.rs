use std::sync::Arc;

use crate::events::{LiveWallEnvelope, LiveWallEvent};

/// Zero-copy broadcast bus port for real-time Live Wedding Wall fan-out.
pub trait EventBusPort: Send + Sync {
    fn publish(&self, event_slug: &str, payload: LiveWallEvent) -> Arc<LiveWallEnvelope>;

    fn recent_since(&self, event_slug: &str, last_event_id: u64) -> Vec<Arc<LiveWallEnvelope>>;
}
