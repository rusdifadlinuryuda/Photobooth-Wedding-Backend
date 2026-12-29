use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use domain::errors::DomainError;
use hmac::{Hmac, Mac};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use time::OffsetDateTime;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub const ADMIN_JWT_TTL_SECS: i64 = 12 * 3600;
pub const KIOSK_REPLAY_WINDOW_SECS: i64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminClaims {
    pub sub: String,
    pub role: String,
    pub event_id: Uuid,
    pub event_slug: String,
    pub exp: i64,
    pub iat: i64,
}

pub struct AuthService {
    jwt_secret: SecretString,
    kiosk_hmac_secret: SecretString,
}

impl AuthService {
    pub fn new(jwt_secret: SecretString, kiosk_hmac_secret: SecretString) -> Self {
        Self {
            jwt_secret,
            kiosk_hmac_secret,
        }
    }

    pub fn hash_pin(pin: &str) -> Result<String, DomainError> {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(pin.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| DomainError::Unauthorized(format!("PIN hash failed: {e}")))
    }

    pub fn verify_pin(pin: &str, phc_hash: &str) -> bool {
        let Ok(parsed) = PasswordHash::new(phc_hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(pin.as_bytes(), &parsed)
            .is_ok()
    }

    pub fn issue_admin_jwt(
        &self,
        event_id: Uuid,
        event_slug: &str,
    ) -> Result<(String, i64), DomainError> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let claims = AdminClaims {
            sub: format!("wo_admin:{event_slug}"),
            role: "wo_admin".to_owned(),
            event_id,
            event_slug: event_slug.to_owned(),
            iat: now,
            exp: now + ADMIN_JWT_TTL_SECS,
        };
        let token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(self.jwt_secret.expose_secret().as_bytes()),
        )
        .map_err(|e| DomainError::Unauthorized(format!("JWT encode failed: {e}")))?;
        Ok((token, ADMIN_JWT_TTL_SECS))
    }

    pub fn verify_admin_jwt(&self, token: &str) -> Result<AdminClaims, DomainError> {
        let validation = Validation::new(Algorithm::HS256);
        let data = decode::<AdminClaims>(
            token,
            &DecodingKey::from_secret(self.jwt_secret.expose_secret().as_bytes()),
            &validation,
        )
        .map_err(|e| DomainError::Unauthorized(format!("Invalid JWT: {e}")))?;
        Ok(data.claims)
    }

    pub fn sign_kiosk_request(&self, kiosk_id: &str, timestamp: i64, body: &[u8]) -> String {
        let mut mac = HmacSha256::new_from_slice(self.kiosk_hmac_secret.expose_secret().as_bytes())
            .expect("HMAC accepts any key length");
        mac.update(kiosk_id.as_bytes());
        mac.update(b":");
        mac.update(timestamp.to_string().as_bytes());
        mac.update(b":");
        mac.update(body);
        hex::encode(mac.finalize().into_bytes())
    }

    pub fn verify_kiosk_hmac(
        &self,
        kiosk_id: &str,
        timestamp: i64,
        body: &[u8],
        provided_hex_sig: &str,
    ) -> Result<(), DomainError> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        if (now - timestamp).abs() > KIOSK_REPLAY_WINDOW_SECS {
            return Err(DomainError::Unauthorized(
                "Kiosk request timestamp outside replay window".to_owned(),
            ));
        }

        let expected = self.sign_kiosk_request(kiosk_id, timestamp, body);
        let provided = provided_hex_sig.trim().to_ascii_lowercase();
        if bool::from(expected.as_bytes().ct_eq(provided.as_bytes())) {
            Ok(())
        } else {
            Err(DomainError::Unauthorized(
                "Invalid kiosk HMAC signature".to_owned(),
            ))
        }
    }
}
