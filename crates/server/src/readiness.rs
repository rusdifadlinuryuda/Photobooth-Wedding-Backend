use api::ReadinessChecker;
use async_trait::async_trait;
use infrastructure::postgres::ping_database;
use sqlx::PgPool;

pub struct NeonReadinessChecker {
    pub pool: PgPool,
    pub cloudinary_configured: bool,
}

#[async_trait]
impl ReadinessChecker for NeonReadinessChecker {
    async fn check_ready(&self) -> Result<(), String> {
        if !self.cloudinary_configured {
            return Err("Cloudinary configuration incomplete".to_owned());
        }
        ping_database(&self.pool).await.map_err(|e| e.to_string())
    }
}
