//! Background worker crate: event-driven `tokio::sync::Notify` outbox processor,
//! UU PDP H+7 PII retention sweeper, Cloudinary orphan sweeper, and email templates.

pub mod cloudinary_sweeper;
pub mod outbox_processor;
pub mod pii_retention_sweeper;
pub mod supervisor;
pub mod templates;
