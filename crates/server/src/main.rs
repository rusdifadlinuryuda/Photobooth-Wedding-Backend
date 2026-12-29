//! Executable entrypoint for Lumina Atelier Booth backend (`rusdi-risa-server`).

mod adapters;
mod bootstrap;
mod config;
mod fallbacks;
mod readiness;
mod shutdown;
mod telemetry;

use std::net::SocketAddr;

use config::AppConfig;
use tokio::net::TcpListener;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    let config = AppConfig::from_env()?;
    telemetry::init_tracing(config.is_production());

    let bind_addr = config.socket_addr()?;
    tracing::info!(
        env = %config.app_env,
        event_slug = %config.default_event_slug,
        wedding_active = config.wedding_active,
        bind = %bind_addr,
        "Bootstrapping Lumina Atelier Booth backend"
    );

    let app = bootstrap::bootstrap(&config).await?;
    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(addr = %listener.local_addr()?, "HTTP/SSE/WS server listening");

    axum::serve(
        listener,
        app.router
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown::wait_for_shutdown_signal())
    .await?;

    tracing::info!("Draining background workers and closing database pool");
    app.workers.shutdown_and_wait().await;
    app.pool.close().await;
    tracing::info!("Server shutdown complete");

    Ok(())
}
