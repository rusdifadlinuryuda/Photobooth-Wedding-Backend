use async_trait::async_trait;

use crate::errors::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone)]
pub struct OpsAlert {
    pub severity: AlertSeverity,
    pub title: String,
    pub body: String,
    pub kiosk_device_id: Option<String>,
}

#[async_trait]
pub trait NotifierPort: Send + Sync {
    async fn notify(&self, alert: &OpsAlert) -> Result<(), DomainError>;
}
