use std::time::Duration;

use async_trait::async_trait;
use domain::ports::CachePort;
use moka::future::Cache;

#[derive(Debug, Clone)]
pub struct MokaCacheConfig {
    pub max_capacity: u64,
    pub ttl_secs: u64,
    pub tti_secs: u64,
}

impl Default for MokaCacheConfig {
    fn default() -> Self {
        Self {
            max_capacity: 10_000,
            ttl_secs: 600,
            tti_secs: 300,
        }
    }
}

/// Default $0 in-memory W-TinyLFU cache shielding NeonDB from reception traffic spikes.
pub struct MokaCacheAdapter {
    cache: Cache<String, String>,
}

impl MokaCacheAdapter {
    pub fn new(config: MokaCacheConfig) -> Self {
        let cache = Cache::builder()
            .max_capacity(config.max_capacity)
            .time_to_live(Duration::from_secs(config.ttl_secs))
            .time_to_idle(Duration::from_secs(config.tti_secs))
            .support_invalidation_closures()
            .build();
        Self { cache }
    }
}

impl Default for MokaCacheAdapter {
    fn default() -> Self {
        Self::new(MokaCacheConfig::default())
    }
}

#[async_trait]
impl CachePort for MokaCacheAdapter {
    async fn get_string(&self, key: &str) -> Option<String> {
        self.cache.get(key).await
    }

    async fn set_string(&self, key: &str, value: String) {
        self.cache.insert(key.to_owned(), value).await;
    }

    async fn invalidate(&self, key: &str) {
        self.cache.invalidate(key).await;
    }

    async fn invalidate_prefix(&self, prefix: &str) {
        let owned_prefix = prefix.to_owned();
        if self
            .cache
            .invalidate_entries_if(move |k, _| k.starts_with(&owned_prefix))
            .is_err()
        {
            tracing::warn!(prefix = prefix, "Moka prefix invalidation unavailable");
        }
    }
}
