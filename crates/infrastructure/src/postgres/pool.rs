use std::str::FromStr;
use std::time::Duration;

use domain::errors::DomainError;
use secrecy::{ExposeSecret, SecretString};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

/// Connection pool tuning tailored for NeonDB Serverless PostgreSQL (PgBouncer + scale-to-zero).
#[derive(Debug, Clone)]
pub struct NeonPoolConfig {
    pub database_url: SecretString,
    pub max_connections: u32,
    pub min_connections: u32,
    pub idle_timeout_secs: u64,
    pub acquire_timeout_secs: u64,
    pub statement_cache_capacity: usize,
}

impl NeonPoolConfig {
    pub fn for_serverless(database_url: SecretString) -> Self {
        Self {
            database_url,
            max_connections: 8,
            min_connections: 0,
            idle_timeout_secs: 120,
            acquire_timeout_secs: 10,
            statement_cache_capacity: 0,
        }
    }
}

pub async fn create_neon_pool(config: &NeonPoolConfig) -> Result<PgPool, DomainError> {
    let connect_options = PgConnectOptions::from_str(config.database_url.expose_secret())
        .map_err(|e| DomainError::RepositoryError(format!("Invalid DATABASE_URL: {e}")))?
        .statement_cache_capacity(config.statement_cache_capacity);

    PgPoolOptions::new()
        .max_connections(config.max_connections)
        .min_connections(config.min_connections)
        .idle_timeout(Duration::from_secs(config.idle_timeout_secs))
        .acquire_timeout(Duration::from_secs(config.acquire_timeout_secs))
        .test_before_acquire(true)
        .connect_with(connect_options)
        .await
        .map_err(|e| DomainError::RepositoryError(format!("NeonDB pool connect failed: {e}")))
}

pub async fn ping_database(pool: &PgPool) -> Result<(), DomainError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .map(|_| ())
        .map_err(|e| DomainError::RepositoryError(format!("NeonDB ping failed: {e}")))
}

pub async fn run_migrations(pool: &PgPool) -> Result<(), DomainError> {
    sqlx::migrate!("../../migrations")
        .run(pool)
        .await
        .map_err(|e| DomainError::RepositoryError(format!("SQLx migration failed: {e}")))
}
