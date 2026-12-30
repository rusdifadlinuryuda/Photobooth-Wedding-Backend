use std::collections::HashMap;

use async_trait::async_trait;
use domain::entities::{MediaAsset, ModerationStatus, PhotoSession};
use domain::errors::DomainError;
use domain::ports::{SessionRepository, SessionWithAssets};
use domain::value_objects::ShortCode;
use sqlx::PgPool;
use uuid::Uuid;

use super::queries;
use crate::postgres::mappers::{
    MediaAssetRow, PhotoSessionRow, asset_kind_to_str, map_sqlx_err, moderation_status_to_str,
    session_status_to_str,
};

pub struct PgSessionRepository {
    pool: PgPool,
}

impl PgSessionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn load_assets_for_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<MediaAsset>, DomainError> {
        let rows = sqlx::query_as::<_, MediaAssetRow>(queries::SELECT_ASSETS_BY_SESSION)
            .bind(session_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn attach_assets_batch(
        &self,
        sessions: Vec<PhotoSessionRow>,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        if sessions.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<Uuid> = sessions.iter().map(|s| s.id).collect();
        let asset_rows = sqlx::query_as::<_, MediaAssetRow>(queries::SELECT_ASSETS_BY_SESSIONS)
            .bind(&ids)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        let mut grouped: HashMap<Uuid, Vec<MediaAsset>> = HashMap::new();
        for row in asset_rows {
            let asset: MediaAsset = row.try_into()?;
            grouped.entry(asset.session_id).or_default().push(asset);
        }

        let mut results = Vec::with_capacity(sessions.len());
        for s in sessions {
            let session: PhotoSession = s.try_into()?;
            let assets = grouped.remove(&session.id).unwrap_or_default();
            results.push(SessionWithAssets { session, assets });
        }
        Ok(results)
    }
}

#[async_trait]
impl SessionRepository for PgSessionRepository {
    async fn upsert_session_with_assets(
        &self,
        session: &PhotoSession,
        assets: &[MediaAsset],
    ) -> Result<SessionWithAssets, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

        let saved_session_row = sqlx::query_as::<_, PhotoSessionRow>(queries::UPSERT_SESSION)
            .bind(session.id)
            .bind(session.event_id)
            .bind(&session.kiosk_device_id)
            .bind(session.short_code.as_str())
            .bind(session.access_token.as_str())
            .bind(session.capture_mode.as_db_str())
            .bind(&session.template_id)
            .bind(&session.filter_id)
            .bind(session_status_to_str(session.status))
            .bind(moderation_status_to_str(session.moderation_status))
            .bind(session.allow_live_wall)
            .bind(session.print_copies_requested)
            .bind(&session.print_status)
            .bind(&session.guest_wish_text)
            .bind(session.signature_svg_path.as_ref().map(|p| p.as_str()))
            .bind(session.captured_at)
            .bind(session.synced_at)
            .bind(session.download_count)
            .bind(&session.guest_name)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

        let mut saved_assets = Vec::with_capacity(assets.len());
        for a in assets {
            let row = sqlx::query_as::<_, MediaAssetRow>(queries::UPSERT_ASSET)
                .bind(a.id)
                .bind(saved_session_row.id)
                .bind(asset_kind_to_str(a.kind))
                .bind(&a.cloudinary_public_id)
                .bind(&a.cloudinary_asset_id)
                .bind(&a.secure_url)
                .bind(&a.resource_type)
                .bind(&a.format)
                .bind(a.width)
                .bind(a.height)
                .bind(a.byte_size)
                .bind(&a.checksum_sha256)
                .bind(a.uploaded_at)
                .fetch_one(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;
            saved_assets.push(row.try_into()?);
        }

        tx.commit().await.map_err(map_sqlx_err)?;
        Ok(SessionWithAssets {
            session: saved_session_row.try_into()?,
            assets: saved_assets,
        })
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SessionWithAssets>, DomainError> {
        let Some(row) = sqlx::query_as::<_, PhotoSessionRow>(queries::SELECT_SESSION_BY_ID)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?
        else {
            return Ok(None);
        };
        let assets = self.load_assets_for_session(row.id).await?;
        Ok(Some(SessionWithAssets {
            session: row.try_into()?,
            assets,
        }))
    }

    async fn find_by_short_code(
        &self,
        short_code: &ShortCode,
    ) -> Result<Option<SessionWithAssets>, DomainError> {
        let Some(row) = sqlx::query_as::<_, PhotoSessionRow>(queries::SELECT_SESSION_BY_SHORT_CODE)
            .bind(short_code.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?
        else {
            return Ok(None);
        };
        let assets = self.load_assets_for_session(row.id).await?;
        Ok(Some(SessionWithAssets {
            session: row.try_into()?,
            assets,
        }))
    }

    async fn list_live_wall_snapshot(
        &self,
        event_id: Uuid,
        limit: i64,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        let rows = sqlx::query_as::<_, PhotoSessionRow>(queries::SELECT_LIVE_WALL_SNAPSHOT)
            .bind(event_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        self.attach_assets_batch(rows).await
    }

    async fn list_export_manifest(
        &self,
        event_id: Uuid,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        let rows = sqlx::query_as::<_, PhotoSessionRow>(queries::SELECT_EXPORT_MANIFEST)
            .bind(event_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        self.attach_assets_batch(rows).await
    }

    async fn update_moderation(
        &self,
        session_id: Uuid,
        status: ModerationStatus,
    ) -> Result<PhotoSession, DomainError> {
        let row = sqlx::query_as::<_, PhotoSessionRow>(queries::UPDATE_SESSION_MODERATION)
            .bind(session_id)
            .bind(moderation_status_to_str(status))
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::SessionNotFound(session_id.to_string()))?;
        row.try_into()
    }

    async fn increment_download_count(&self, session_id: Uuid) -> Result<(), DomainError> {
        sqlx::query("UPDATE photo_sessions SET download_count = download_count + 1 WHERE id = $1")
            .bind(session_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }
}
