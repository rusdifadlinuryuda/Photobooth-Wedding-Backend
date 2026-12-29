use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use dashmap::DashMap;
use domain::events::{LiveWallEnvelope, LiveWallEvent};
use domain::ports::EventBusPort;
use tokio::sync::broadcast;

pub const DEFAULT_HUB_CAPACITY: usize = 256;

struct EventRoom {
    sender: broadcast::Sender<Arc<LiveWallEnvelope>>,
    recent: RwLock<VecDeque<Arc<LiveWallEnvelope>>>,
    capacity: usize,
}

impl EventRoom {
    fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity);
        Self {
            sender,
            recent: RwLock::new(VecDeque::with_capacity(capacity)),
            capacity,
        }
    }

    fn push_and_broadcast(&self, envelope: Arc<LiveWallEnvelope>) {
        if let Ok(mut buf) = self.recent.write() {
            if buf.len() >= self.capacity {
                buf.pop_front();
            }
            buf.push_back(Arc::clone(&envelope));
        }
        let _ = self.sender.send(envelope);
    }

    fn replay_since(&self, last_event_id: u64) -> Vec<Arc<LiveWallEnvelope>> {
        let Ok(buf) = self.recent.read() else {
            return Vec::new();
        };
        buf.iter()
            .filter(|e| e.event_id > last_event_id)
            .cloned()
            .collect()
    }
}

/// Zero-copy `Arc<LiveWallEnvelope>` pub/sub hub supporting SSE `Last-Event-ID` replay.
pub struct LiveWallHub {
    rooms: DashMap<String, Arc<EventRoom>>,
    next_event_id: AtomicU64,
    capacity: usize,
}

impl Default for LiveWallHub {
    fn default() -> Self {
        Self::new(DEFAULT_HUB_CAPACITY)
    }
}

impl LiveWallHub {
    pub fn new(capacity: usize) -> Self {
        Self {
            rooms: DashMap::new(),
            next_event_id: AtomicU64::new(1),
            capacity: capacity.max(16),
        }
    }

    fn room_for(&self, event_slug: &str) -> Arc<EventRoom> {
        self.rooms
            .entry(event_slug.to_owned())
            .or_insert_with(|| Arc::new(EventRoom::new(self.capacity)))
            .clone()
    }

    pub fn subscribe(&self, event_slug: &str) -> broadcast::Receiver<Arc<LiveWallEnvelope>> {
        self.room_for(event_slug).sender.subscribe()
    }

    pub fn subscriber_count(&self, event_slug: &str) -> usize {
        self.rooms
            .get(event_slug)
            .map(|r| r.sender.receiver_count())
            .unwrap_or(0)
    }
}

impl EventBusPort for LiveWallHub {
    fn publish(&self, event_slug: &str, payload: LiveWallEvent) -> Arc<LiveWallEnvelope> {
        let event_id = self.next_event_id.fetch_add(1, Ordering::Relaxed);
        let envelope = Arc::new(LiveWallEnvelope {
            event_id,
            event_slug: event_slug.to_owned(),
            payload,
        });
        let room = self.room_for(event_slug);
        room.push_and_broadcast(Arc::clone(&envelope));
        envelope
    }

    fn recent_since(&self, event_slug: &str, last_event_id: u64) -> Vec<Arc<LiveWallEnvelope>> {
        self.rooms
            .get(event_slug)
            .map(|r| r.replay_since(last_event_id))
            .unwrap_or_default()
    }
}
