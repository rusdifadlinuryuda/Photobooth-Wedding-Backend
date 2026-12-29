//! Inbound HTTP / SSE / WebSocket / Askama SSR adapter crate (Axum 0.8.9).

pub use application;

pub mod error;
pub mod extractors;
pub mod handlers;
pub mod openapi;
pub mod rate_limit;
pub mod router;
pub mod state;
pub mod templates;

pub use router::build_router;
pub use state::{AlwaysReadyChecker, ApiConfig, AppState, AppStateInner, ReadinessChecker};
