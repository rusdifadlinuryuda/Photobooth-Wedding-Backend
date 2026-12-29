use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use domain::errors::DomainError;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

const PROBLEM_JSON: &str = "application/problem+json";
const ERROR_BASE_URI: &str = "https://booth.rusdirisa.id/errors";

/// RFC 9457 Problem Details payload returned for every non-2xx API error.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProblemDetails {
    pub r#type: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    pub trace_id: String,
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    title: &'static str,
    detail: String,
    retry_after_secs: Option<u64>,
}

impl ApiError {
    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::from(DomainError::ValidationError(detail.into()))
    }

    pub fn service_unavailable(detail: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "service-unavailable",
            title: "Layanan Belum Siap",
            detail: detail.into(),
            retry_after_secs: None,
        }
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        let (status, code, title, retry_after_secs) = match &err {
            DomainError::SessionNotReady(_) => (
                StatusCode::ACCEPTED,
                "session-not-ready",
                "Foto Sedang Diproses",
                None,
            ),
            DomainError::SessionNotFound(_) => (
                StatusCode::NOT_FOUND,
                "session-not-found",
                "Sesi Tidak Ditemukan",
                None,
            ),
            DomainError::EventNotFound(_) => (
                StatusCode::NOT_FOUND,
                "event-not-found",
                "Acara Tidak Ditemukan",
                None,
            ),
            DomainError::TemplateNotFound(_) => (
                StatusCode::NOT_FOUND,
                "template-not-found",
                "Template Tidak Ditemukan",
                None,
            ),
            DomainError::Unauthorized(_) | DomainError::InvalidAccessToken => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Autentikasi Diperlukan",
                None,
            ),
            DomainError::RateLimited { retry_after_secs } => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate-limited",
                "Terlalu Banyak Permintaan",
                Some(*retry_after_secs),
            ),
            DomainError::QuotaExceeded(_) => (
                StatusCode::TOO_MANY_REQUESTS,
                "quota-exceeded",
                "Kuota Layanan Terlampaui",
                None,
            ),
            DomainError::InvalidShortCode(_)
            | DomainError::InvalidEmail(_)
            | DomainError::InvalidPhone(_)
            | DomainError::UnsafeSvgPath(_)
            | DomainError::ValidationError(_) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation-error",
                "Data Tidak Valid",
                None,
            ),
            DomainError::StorageError(_)
            | DomainError::MailerError(_)
            | DomainError::NotifierError(_) => (
                StatusCode::BAD_GATEWAY,
                "upstream-error",
                "Gangguan Layanan Eksternal",
                None,
            ),
            DomainError::RepositoryError(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal-error",
                "Kesalahan Internal Server",
                None,
            ),
        };

        Self {
            status,
            code,
            title,
            detail: err.to_string(),
            retry_after_secs,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let trace_id = Uuid::now_v7().to_string();
        let problem = ProblemDetails {
            r#type: format!("{ERROR_BASE_URI}/{}", self.code),
            title: self.title.to_owned(),
            status: self.status.as_u16(),
            detail: self.detail,
            instance: None,
            trace_id,
        };

        let body = serde_json::to_string(&problem).unwrap_or_else(|_| {
            r#"{"type":"about:blank","title":"Error","status":500,"detail":"serialization error","traceId":""}"#.to_owned()
        });

        let mut response = (self.status, body).into_response();
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(PROBLEM_JSON));
        if let Some(secs) = self.retry_after_secs
            && let Ok(val) = HeaderValue::from_str(&secs.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, val);
        }
        response
    }
}
