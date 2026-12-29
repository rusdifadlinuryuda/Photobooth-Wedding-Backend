<p align="center">
  <img src="docs/assets/banner.svg" alt="Lumina Atelier Booth — Rusdi &amp; Risa Rust Hexagonal Backend" width="100%" />
</p>

<p align="center">
  <img alt="Rust Edition 2024" src="https://img.shields.io/badge/Rust-Edition_2024-12110F?style=flat-square&logo=rust&logoColor=D4B47A" />
  <img alt="Axum 0.8" src="https://img.shields.io/badge/Axum-0.8.9-7A5C30?style=flat-square&logo=rust&logoColor=FDFBF7" />
  <img alt="Tokio 1.55" src="https://img.shields.io/badge/Tokio-Async_Runtime-12110F?style=flat-square&logo=rust&logoColor=D4B47A" />
  <img alt="NeonDB Postgres 17" src="https://img.shields.io/badge/NeonDB-PostgreSQL_17-3D543E?style=flat-square&logo=postgresql&logoColor=FDFBF7" />
  <img alt="Neon Object Storage" src="https://img.shields.io/badge/Neon_Storage-S3_SigV4-7A5C30?style=flat-square&logo=amazons3&logoColor=FDFBF7" />
  <img alt="OpenAPI 3.1" src="https://img.shields.io/badge/OpenAPI-3.1_utoipa-12110F?style=flat-square&logo=openapiinitiative&logoColor=D4B47A" />
  <img alt="Distroless Docker" src="https://img.shields.io/badge/Docker-Distroless_Nonroot-3D543E?style=flat-square&logo=docker&logoColor=FDFBF7" />
  <img alt="Monthly Cost" src="https://img.shields.io/badge/Cloud_Cost-$0%2Fmonth-3D543E?style=flat-square" />
</p>

<p align="center">
  <strong>High-performance Rust Hexagonal Modular Monolith backend for the Rusdi &amp; Risa Wedding Digital Photo Booth.</strong><br />
  Engineered for zero GC pauses, <code>mimalloc</code> low RSS footprint, NeonDB scale-to-zero efficiency, Cloudinary zero-waste direct uploads, and UU PDP guest privacy compliance.
</p>

---

## Architecture Overview

This backend enforces **Hexagonal Architecture (Ports &amp; Adapters)** at compile time across a **6-crate Cargo Workspace**:

```mermaid
flowchart LR
  Clients["Kiosk PWA | Guest Mobile | 4K Live Wall | Admin WO"]
  SRV["crates/server\n(mimalloc | Config | Tracing | Graceful Shutdown)"]
  API["crates/api\n(Axum 0.8 | Tower | SSE/WS | Askama SSR | OpenAPI 3.1)"]
  APP["crates/application\n(9 Use Cases | LiveWallHub | garde DTOs | AuthService)"]
  DOM["crates/domain\n(Pure Rust | Zero I/O | 10 Port Traits)"]
  INFRA["crates/infrastructure\n(NeonDB | Cloudinary | Moka/Upstash | Brevo-Resend | Telegram)"]
  WRK["crates/worker\n(Notify Outbox | UU PDP Sweeper | Orphan Cleanup)"]

  Clients --> API --> APP --> DOM
  SRV --> API
  SRV --> INFRA
  SRV --> WRK
  INFRA -. implements .-> DOM
  WRK --> APP
  WRK --> INFRA
```

### Workspace Crates

| Crate | Layer | Responsibility |
| :--- | :--- | :--- |
| **`crates/domain`** | Core | Pure business entities, validated value objects (`ShortCode`, `EmailAddress`, `PhoneE164`, XSS-safe `SanitizedSvgPath`, `AccessToken`), `DomainError`, `LiveWallEvent`, and **10 outbound port traits**. Zero I/O dependencies. |
| **`crates/application`** | Use Cases | Validated command/query DTOs (`garde`), 9 isolated use-case folders, `AuthService` (Argon2id, HS256 JWT, HMAC-SHA256), and zero-copy `LiveWallHub` (256-event ring buffer). |
| **`crates/infrastructure`** | Outbound Adapters | NeonDB SQLx `0.9` repositories (`min_connections = 0`, `FOR UPDATE SKIP LOCKED`), Cloudinary SHA-256 signer &amp; constant-time webhook verifier, Moka W-TinyLFU &amp; Upstash Redis caches, Brevo-to-Resend failover mailer, Telegram WO alert bot. |
| **`crates/worker`** | Background Tasks | Event-driven `tokio::sync::Notify` transactional outbox processor, UU PDP H+7 PII retention sweeper, Cloudinary orphan sweeper, and `CancellationToken` supervisor. |
| **`crates/api`** | Inbound Adapter | Axum `0.8` HTTP/SSE/WS router, RFC 9457 `ProblemDetails`, Kiosk HMAC + Admin JWT + `garde` extractors, `tower_governor` rate limiting, Askama SSR `< 8 KB` guest micro-gallery, OpenAPI 3.1 (`utoipa 6` + Scalar UI). |
| **`crates/server`** | Executable Binary | `rusdi-risa-server` composition root with `mimalloc`, `SecretString` config, JSON tracing, graceful shutdown, and Distroless container packaging. |

---

## API Surface

| Group | Method &amp; Path | Auth | Purpose |
| :--- | :--- | :--- | :--- |
| **System** | `GET /healthz`, `GET /readyz` | Public | Zero-DB liveness &amp; NeonDB/Cloudinary readiness |
| **Events** | `GET /v1/events/{slug}/config`, `GET /v1/events/{slug}/templates` | Public | Cached event configuration &amp; active template presets |
| **Media** | `POST /v1/media/sign-upload` | Kiosk HMAC | Pure-CPU SHA-256 signed direct-to-Cloudinary upload params |
| **Webhook** | `POST /v1/webhooks/cloudinary` | Cloudinary Sig | Constant-time verified upload webhook &amp; cache purge |
| **Kiosk** | `POST /v1/kiosk/sessions/sync`, `POST /v1/kiosk/heartbeat` | Kiosk HMAC | Idempotent UUIDv7 upsert + Live Wall publish &amp; WO alerts |
| **Gallery SSR** | `GET /p/{short_code}` | Public / `?t=` | Compile-time Askama Ivory Atelier HTML (`< 8 KB`, `noindex`) |
| **Gallery API** | `GET /v1/gallery/{short_code}`, `POST /v1/gallery/{short_code}/email` | Public | JSON gallery &amp; rate-limited transactional email queue |
| **Live Wall** | `GET /v1/events/{slug}/live-wall/{snapshot,stream,ws}` | Public | 30-item snapshot, SSE (`Last-Event-ID`), and WebSocket |
| **Admin** | `POST /v1/admin/auth/pin` | Public (Strict) | Argon2id PIN login issuing 12h HS256 JWT |
| **Admin Ops** | `GET /v1/admin/dashboard`, `PATCH /v1/admin/sessions/{id}/moderation`, `PATCH /v1/admin/events/{slug}/settings`, `GET /v1/admin/events/{slug}/export-manifest` | Admin JWT | Live metrics, instant moderation revoke, theme switching, archive manifest |
| **OpenAPI** | `GET /openapi.json`, `GET /docs` | Dev / Staging | OpenAPI 3.1 JSON spec &amp; interactive Scalar UI |

---

## NeonDB &amp; Free-Tier Stack (`$0 / month`)

| Service | Free Tier Quota | Safeguard Strategy |
| :--- | :--- | :--- |
| **NeonDB (PostgreSQL 17)** | 100 CU-hours/mo, 1 GB storage, 5 GB egress | Pooled `-pooler` runtime URL, `min_connections = 0`, `moka` cache-aside shield |
| **Neon Object Storage (S3)** | Branches with NeonDB (copy-on-write) | Default primary storage (`uploads` bucket), pure-Rust SigV4 presigned `PUT`/`GET` URLs |
| **Cloudinary (Optional)** | 25 Credits/mo | Automatic fallback if `AWS_*` storage env vars are unset |
| **Brevo + Resend** | 300 + 100 emails/day | `CompositeEmailAdapter` automatic failover on quota exhaustion |
| **Telegram Bot API** | Unlimited free | Instant WO alerts when paper &le; 20 sheets, camera drops, or offline queue builds up |

---

## Development Roadmap (6 / 6 Complete)

- **Session 1 (Complete):** Cargo Workspace (6 crates), 5 NeonDB SQLx migrations, pure `crates/domain` (errors, 5 value objects, 8 entities, domain events, 10 port traits, unit tests).
- **Session 2 (Complete):** `crates/application` — Validated DTOs (`garde`), 9 modular use cases, zero-copy `LiveWallHub`, Argon2id/JWT/HMAC `AuthService`, and mock-port tests.
- **Session 3 (Complete):** `crates/infrastructure` — NeonDB SQLx `0.9` repositories, Cloudinary signer/verifier/URL builder, Moka &amp; Upstash caches, Brevo-to-Resend failover mailer, Telegram alerts, and `wiremock` tests.
- **Session 4 (Complete):** Askama Ivory Atelier SSR &amp; email templates (`< 8 KB`, `noindex, nofollow`, auto-escaping) &amp; `crates/worker` (`tokio::sync::Notify` outbox processor, UU PDP H+7 PII sweeper, Cloudinary orphan sweeper).
- **Session 5 (Complete):** `crates/api` — Axum `0.8` router, Tower middleware stack, RFC 9457 `ProblemDetails`, Kiosk HMAC + Admin JWT + `garde` extractors, `tower_governor` rate limiting, 8 handler folders, OpenAPI 3.1 + Scalar UI, and `oneshot` tests.
- **Session 6 (Complete):** `crates/server` binary (`mimalloc`, `SecretString` config, JSON tracing, graceful shutdown), multi-stage `cargo-chef` + Google Distroless `Dockerfile`, `docker-compose.yml`, GitHub Actions CI, and `k6` load test script.

---

## Quick Start

### Local Workspace Verification

```powershell
Copy-Item .env.example .env

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --bin rusdi-risa-server
```

### Docker Compose (Local Postgres 17 + Distroless Server)

```powershell
docker compose up --build
```

### Production Distroless Image Build

```powershell
docker build -t rusdi-risa-backend:latest .
```

### Reception Rush Load Test (`k6`)

```powershell
k6 run -e BASE_URL=http://localhost:8080 -e SAMPLE_SHORT_CODE=RR-482A tests/load/reception_rush.js
```

---

<p align="center">
  <sub>Lumina Atelier Booth Backend — Crafted for <strong>Rusdi &amp; Risa</strong> (29 December 2026 | Jakarta | <code>#RusdiRisaForever</code>).</sub>
</p>
