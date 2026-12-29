use async_trait::async_trait;
use domain::ports::CachePort;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Clone)]
pub struct UpstashConfig {
    pub rest_url: String,
    pub rest_token: SecretString,
    pub default_ttl_secs: u64,
}

#[derive(Debug, Deserialize)]
struct UpstashResponse<T> {
    result: Option<T>,
}

/// Optional Upstash Redis REST adapter for multi-instance cache coherence.
pub struct UpstashRedisAdapter {
    config: UpstashConfig,
    http: reqwest::Client,
}

impl UpstashRedisAdapter {
    pub fn new(config: UpstashConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }

    async fn execute<T: for<'de> Deserialize<'de>>(&self, command: serde_json::Value) -> Option<T> {
        let url = self.config.rest_url.trim_end_matches('/');
        let response = self
            .http
            .post(url)
            .bearer_auth(self.config.rest_token.expose_secret())
            .json(&command)
            .send()
            .await
            .map_err(|e| tracing::warn!(error = %e, "Upstash request failed"))
            .ok()?;

        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "Upstash returned non-2xx");
            return None;
        }

        let parsed = response
            .json::<UpstashResponse<T>>()
            .await
            .map_err(|e| tracing::warn!(error = %e, "Upstash JSON parse failed"))
            .ok()?;
        parsed.result
    }
}

#[async_trait]
impl CachePort for UpstashRedisAdapter {
    async fn get_string(&self, key: &str) -> Option<String> {
        self.execute(json!(["GET", key])).await
    }

    async fn set_string(&self, key: &str, value: String) {
        let ttl = self.config.default_ttl_secs.to_string();
        let _: Option<String> = self.execute(json!(["SET", key, value, "EX", ttl])).await;
    }

    async fn invalidate(&self, key: &str) {
        let _: Option<i64> = self.execute(json!(["DEL", key])).await;
    }

    async fn invalidate_prefix(&self, prefix: &str) {
        let pattern = format!("{prefix}*");
        let Some(keys): Option<Vec<String>> = self.execute(json!(["KEYS", pattern])).await else {
            return;
        };
        if keys.is_empty() {
            return;
        }
        let mut cmd = Vec::with_capacity(keys.len() + 1);
        cmd.push("DEL".to_owned());
        cmd.extend(keys);
        let _: Option<i64> = self.execute(json!(cmd)).await;
    }
}
