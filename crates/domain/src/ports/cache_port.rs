use async_trait::async_trait;

#[async_trait]
pub trait CachePort: Send + Sync {
    async fn get_string(&self, key: &str) -> Option<String>;

    async fn set_string(&self, key: &str, value: String);

    async fn invalidate(&self, key: &str);

    async fn invalidate_prefix(&self, prefix: &str);
}
