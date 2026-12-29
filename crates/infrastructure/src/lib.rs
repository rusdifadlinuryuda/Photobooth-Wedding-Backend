//! Infrastructure layer: NeonDB SQLx repositories, Cloudinary zero-waste adapter,
//! Moka/Upstash cache adapters, Brevo-to-Resend failover mailer, and Telegram WO alerts.

pub mod alerts;
pub mod cache;
pub mod cloudinary;
pub mod email;
pub mod postgres;
