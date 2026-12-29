use tracing_subscriber::EnvFilter;

const DEFAULT_FILTER: &str = "info,rusdi_risa_server=debug,api=debug,worker=debug,sqlx=warn";

/// Emits structured JSON logs in production and readable logs in local development.
pub fn init_tracing(is_production: bool) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));

    if is_production {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .with_current_span(true)
            .with_target(true)
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .compact()
            .init();
    }
}
