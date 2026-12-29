//! Infrastructure layer: NeonDB SQLx repositories, Neon Object Storage (S3 SigV4),
//! optional Cloudinary adapter, Moka/Upstash cache adapters, Brevo-to-Resend failover
//! mailer, and Telegram WO alerts.

pub mod alerts;
pub mod cache;
pub mod cloudinary;
pub mod email;
pub mod neon_storage;
pub mod postgres;
