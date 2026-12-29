use thiserror::Error;

/// Pure domain error taxonomy mapped at the API boundary to RFC 9457 Problem Details.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("Invalid session short code: {0}")]
    InvalidShortCode(String),

    #[error("Invalid email address: {0}")]
    InvalidEmail(String),

    #[error("Invalid E.164 phone number: {0}")]
    InvalidPhone(String),

    #[error("Unsafe or malformed SVG path payload: {0}")]
    UnsafeSvgPath(String),

    #[error("Invalid access token format")]
    InvalidAccessToken,

    #[error("Photo session not found: {0}")]
    SessionNotFound(String),

    #[error("Photo session is still syncing and not yet ready: {0}")]
    SessionNotReady(String),

    #[error("Wedding event not found: {0}")]
    EventNotFound(String),

    #[error("Photobooth template not found: {0}")]
    TemplateNotFound(String),

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Rate limit exceeded; retry after {retry_after_secs} seconds")]
    RateLimited { retry_after_secs: u64 },

    #[error("Service quota exceeded: {0}")]
    QuotaExceeded(String),

    #[error("Media storage adapter error: {0}")]
    StorageError(String),

    #[error("Email delivery adapter error: {0}")]
    MailerError(String),

    #[error("Ops alert adapter error: {0}")]
    NotifierError(String),

    #[error("Repository persistence error: {0}")]
    RepositoryError(String),

    #[error("Validation error: {0}")]
    ValidationError(String),
}
