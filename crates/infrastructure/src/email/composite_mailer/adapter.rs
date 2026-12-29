use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{EmailMessage, EmailReceipt, MailerPort};
use time::OffsetDateTime;

/// Automatic failover mailer routing Brevo (300/day free) -> Resend (100/day free).
pub struct CompositeEmailAdapter {
    primary: Arc<dyn MailerPort>,
    secondary: Option<Arc<dyn MailerPort>>,
    primary_daily_limit: u32,
    sent_today: AtomicU32,
    current_day_ordinal: AtomicI64,
}

impl CompositeEmailAdapter {
    pub fn new(
        primary: Arc<dyn MailerPort>,
        secondary: Option<Arc<dyn MailerPort>>,
        primary_daily_limit: u32,
    ) -> Self {
        Self {
            primary,
            secondary,
            primary_daily_limit,
            sent_today: AtomicU32::new(0),
            current_day_ordinal: AtomicI64::new(today_ordinal()),
        }
    }

    pub fn with_default_limit(
        primary: Arc<dyn MailerPort>,
        secondary: Option<Arc<dyn MailerPort>>,
    ) -> Self {
        Self::new(primary, secondary, 290)
    }

    pub fn primary_sent_today(&self) -> u32 {
        self.roll_day_if_needed();
        self.sent_today.load(Ordering::Relaxed)
    }

    fn roll_day_if_needed(&self) {
        let today = today_ordinal();
        let stored = self.current_day_ordinal.load(Ordering::Acquire);
        if stored != today
            && self
                .current_day_ordinal
                .compare_exchange(stored, today, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            self.sent_today.store(0, Ordering::Release);
        }
    }
}

fn today_ordinal() -> i64 {
    OffsetDateTime::now_utc().date().to_julian_day() as i64
}

#[async_trait]
impl MailerPort for CompositeEmailAdapter {
    async fn send(&self, message: &EmailMessage) -> Result<EmailReceipt, DomainError> {
        self.roll_day_if_needed();

        let count = self.sent_today.load(Ordering::Acquire);
        if count < self.primary_daily_limit {
            match self.primary.send(message).await {
                Ok(receipt) => {
                    self.sent_today.fetch_add(1, Ordering::AcqRel);
                    return Ok(receipt);
                }
                Err(err @ (DomainError::QuotaExceeded(_) | DomainError::MailerError(_))) => {
                    tracing::warn!(error = %err, "Primary mailer failed; attempting failover");
                    if let Some(secondary) = &self.secondary {
                        return secondary.send(message).await;
                    }
                    return Err(err);
                }
                Err(err) => return Err(err),
            }
        }

        if let Some(secondary) = &self.secondary {
            tracing::info!(
                limit = self.primary_daily_limit,
                "Primary daily email cap reached; routing to secondary mailer"
            );
            return secondary.send(message).await;
        }

        Err(DomainError::QuotaExceeded(format!(
            "Primary email daily limit ({}) reached and no failover configured",
            self.primary_daily_limit
        )))
    }
}
