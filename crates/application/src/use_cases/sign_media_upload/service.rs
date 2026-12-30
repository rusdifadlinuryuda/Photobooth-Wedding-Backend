use std::sync::Arc;

use domain::errors::DomainError;
use domain::ports::{MediaStoragePort, SignUploadRequest, SignedUploadParams};
use domain::value_objects::ShortCode;
use time::OffsetDateTime;

use crate::dto::SignUploadCommand;

/// Pure CPU Cloudinary SHA-256 upload signer (zero DB I/O, < 2ms latency).
pub struct SignMediaUploadUseCase {
    pub media_storage: Arc<dyn MediaStoragePort>,
}

impl SignMediaUploadUseCase {
    pub fn execute(&self, cmd: SignUploadCommand) -> Result<SignedUploadParams, DomainError> {
        let short_code = ShortCode::parse(&cmd.short_code)?;
        let max_bytes = cmd.kind.max_allowed_bytes();
        if let Some(size) = cmd.byte_size
            && size > max_bytes
        {
            return Err(DomainError::QuotaExceeded(format!(
                "Asset size {size} exceeds limit {max_bytes} bytes"
            )));
        }

        self.media_storage.sign_upload(&SignUploadRequest {
            event_slug: cmd.event_slug,
            short_code,
            guest_name: cmd.guest_name,
            kind: cmd.kind,
            timestamp: OffsetDateTime::now_utc().unix_timestamp(),
        })
    }
}
