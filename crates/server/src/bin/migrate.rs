//! Idempotent NeonDB PostgreSQL 17 migration & default event seed CLI (`rusdi-risa-migrate`).

use std::str::FromStr;

use application::use_cases::AuthService;
use infrastructure::postgres::{NeonPoolConfig, create_neon_pool, ping_database, run_migrations};
use secrecy::SecretString;
use sqlx::{Connection, PgConnection, postgres::PgConnectOptions};
use time::{Date, Month};
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();

    let direct_url = std::env::var("DATABASE_URL_DIRECT")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .map_err(|_| "Missing DATABASE_URL_DIRECT or DATABASE_URL in environment")?;

    // Probe a direct connection first so TLS/auth errors surface immediately.
    let probe_opts = PgConnectOptions::from_str(&direct_url)?.statement_cache_capacity(0);
    let probe = PgConnection::connect_with(&probe_opts).await?;
    probe.close().await?;

    let mut pool_cfg = NeonPoolConfig::for_serverless(SecretString::from(direct_url));
    pool_cfg.acquire_timeout_secs = 30;
    let pool = create_neon_pool(&pool_cfg).await?;

    ping_database(&pool).await?;
    println!("NeonDB direct connection OK (SELECT 1)");

    run_migrations(&pool).await?;
    println!("All SQLx migrations applied cleanly");

    let default_pin = std::env::var("ADMIN_DEFAULT_PIN").unwrap_or_else(|_| "291226".to_owned());
    let pin_hash = AuthService::hash_pin(&default_pin)?;
    let kiosk_secret_hash = AuthService::hash_pin("kiosk-seed-placeholder")?;
    let event_date = Date::from_calendar_date(2026, Month::December, 29)?;

    sqlx::query(
        "INSERT INTO wedding_events \
            (id, slug, couple_names, event_date, venue_name, hashtag, active_theme, \
             max_print_copies, live_wall_enabled, admin_pin_hash, kiosk_secret_hash, \
             retention_days, config_json) \
         VALUES ($1, $2, $3, $4, $5, $6, 'ivory-atelier', 2, TRUE, $7, $8, 30, $9) \
         ON CONFLICT (slug) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind("rusdi-risa-2026")
    .bind("Rusdi & Risa")
    .bind(event_date)
    .bind("Grand Ballroom Jakarta")
    .bind("#RusdiRisaForever")
    .bind(pin_hash)
    .bind(kiosk_secret_hash)
    .bind(serde_json::json!({ "seeded": true }))
    .execute(&pool)
    .await?;

    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE' \
         ORDER BY table_name ASC",
    )
    .fetch_all(&pool)
    .await?;

    let event_count: i64 = sqlx::query_scalar("SELECT COUNT(*)::bigint FROM wedding_events")
        .fetch_one(&pool)
        .await?;

    println!("Public tables ({}): {}", tables.len(), tables.join(", "));
    println!("wedding_events rows: {event_count}");

    pool.close().await;

    // Also verify the runtime pooled endpoint if DATABASE_URL is distinct.
    if let Ok(pooled_url) = std::env::var("DATABASE_URL") {
        let pooled = create_neon_pool(&NeonPoolConfig::for_serverless(SecretString::from(
            pooled_url,
        )))
        .await?;
        ping_database(&pooled).await?;
        println!("NeonDB pooled runtime connection OK (SELECT 1)");
        pooled.close().await;
    }

    Ok(())
}
