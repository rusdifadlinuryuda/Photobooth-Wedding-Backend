use std::convert::Infallible;
use std::time::Duration;

use axum::Json;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::response::sse::{Event, KeepAlive, Sse};
use domain::entities::AssetKind;
use domain::errors::DomainError;
use domain::events::LiveWallEnvelope;
use domain::ports::EventBusPort;
use futures_util::Stream;
use futures_util::stream;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::{ApiError, ProblemDetails};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LiveWallSnapshotItem {
    pub session_id: Uuid,
    pub short_code: String,
    pub guest_name: Option<String>,
    pub thumb_url: String,
    pub voice_note_url: Option<String>,
    pub aspect_ratio: f32,
    pub guest_wish_text: Option<String>,
    pub signature_svg_path: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LiveWallSnapshotResponse {
    pub event_slug: String,
    pub items: Vec<LiveWallSnapshotItem>,
}

#[utoipa::path(
    get,
    path = "/v1/events/{slug}/live-wall/snapshot",
    tag = "Live Wall",
    params(("slug" = String, Path, description = "Event slug")),
    responses(
        (status = 200, description = "Up to 30 approved Live Wall entries", body = LiveWallSnapshotResponse),
        (status = 404, description = "Event not found", body = ProblemDetails)
    )
)]
pub async fn live_wall_snapshot(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<LiveWallSnapshotResponse>, ApiError> {
    let event = state
        .event_repo
        .find_by_slug(&slug)
        .await?
        .ok_or_else(|| DomainError::EventNotFound(slug.clone()))?;

    let records = state
        .session_repo
        .list_live_wall_snapshot(event.id, 30)
        .await?;

    let items = records
        .into_iter()
        .filter_map(|r| {
            let asset = r
                .assets
                .iter()
                .find(|a| a.kind == AssetKind::CompositeSocialWebp)
                .or_else(|| r.assets.iter().find(|a| a.kind != AssetKind::VoiceNoteAudio))?;
            let voice_note_url = r
                .assets
                .iter()
                .find(|a| a.kind == AssetKind::VoiceNoteAudio)
                .map(|vn| state.media_storage.build_wall_thumbnail_url(&vn.secure_url));
            let aspect_ratio = if asset.height > 0 {
                asset.width as f32 / asset.height as f32
            } else {
                0.667
            };
            Some(LiveWallSnapshotItem {
                session_id: r.session.id,
                short_code: r.session.short_code.to_string(),
                guest_name: r.session.guest_name,
                thumb_url: state
                    .media_storage
                    .build_wall_thumbnail_url(&asset.secure_url),
                voice_note_url,
                aspect_ratio,
                guest_wish_text: r.session.guest_wish_text,
                signature_svg_path: r.session.signature_svg_path.map(|p| p.as_str().to_owned()),
                captured_at: r.session.captured_at,
            })
        })
        .collect();

    Ok(Json(LiveWallSnapshotResponse {
        event_slug: slug,
        items,
    }))
}

fn envelope_to_sse(envelope: &LiveWallEnvelope) -> Event {
    let data = serde_json::to_string(&envelope.payload).unwrap_or_else(|_| "{}".to_owned());
    Event::default()
        .id(envelope.event_id.to_string())
        .event(envelope.payload.event_name())
        .data(data)
}

#[utoipa::path(
    get,
    path = "/v1/events/{slug}/live-wall/stream",
    tag = "Live Wall",
    params(("slug" = String, Path, description = "Event slug")),
    responses(
        (status = 200, description = "Server-Sent Events real-time stream", content_type = "text/event-stream")
    )
)]
pub async fn live_wall_sse(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let last_event_id = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());

    let replay_events: Vec<Result<Event, Infallible>> = last_event_id
        .map(|id| {
            state
                .live_wall_hub
                .recent_since(&slug, id)
                .into_iter()
                .map(|env| Ok(envelope_to_sse(&env)))
                .collect()
        })
        .unwrap_or_default();

    let rx = state.live_wall_hub.subscribe(&slug);
    let live_stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(env) => Some(Ok(envelope_to_sse(&env))),
        Err(_) => None,
    });

    let combined = stream::iter(replay_events).chain(live_stream);
    Sse::new(combined).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

#[utoipa::path(
    get,
    path = "/v1/events/{slug}/live-wall/ws",
    tag = "Live Wall",
    params(("slug" = String, Path, description = "Event slug")),
    responses(
        (status = 101, description = "WebSocket upgrade for 4K Live Wall display")
    )
)]
pub async fn live_wall_ws(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws_connection(state, slug, socket))
}

async fn handle_ws_connection(state: AppState, slug: String, mut socket: WebSocket) {
    let mut rx = state.live_wall_hub.subscribe(&slug);

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(envelope) => {
                        if let Ok(json) = serde_json::to_string(&*envelope)
                            && socket.send(Message::Text(json.into())).await.is_err()
                        {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Text(text))) if text.eq_ignore_ascii_case("ping") => {
                        if socket.send(Message::Text("pong".into())).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => continue,
                    Some(Err(_)) => break,
                }
            }
        }
    }
}
