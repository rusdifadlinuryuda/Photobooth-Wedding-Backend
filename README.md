<p align="center">
  <img src="docs/assets/banner.svg" alt="Lumina Atelier Booth — Rusdi &amp; Risa Rust Hexagonal Backend" width="100%" />
</p>

<p align="center">
  <img alt="Rust Edition 2024" src="https://img.shields.io/badge/Rust-Edition_2024-12110F?style=flat-square&logo=rust&logoColor=D4B47A" />
  <img alt="Axum 0.8" src="https://img.shields.io/badge/Axum-0.8.9-7A5C30?style=flat-square&logo=rust&logoColor=FDFBF7" />
  <img alt="Tokio 1.55" src="https://img.shields.io/badge/Tokio-Async_Runtime-12110F?style=flat-square&logo=rust&logoColor=D4B47A" />
  <img alt="NeonDB Postgres 17" src="https://img.shields.io/badge/NeonDB-PostgreSQL_17-3D543E?style=flat-square&logo=postgresql&logoColor=FDFBF7" />
  <img alt="Cloudinary CDN" src="https://img.shields.io/badge/Cloudinary-Signed_Direct_Upload-7A5C30?style=flat-square&logo=cloudinary&logoColor=FDFBF7" />
  <img alt="OpenAPI 3.1" src="https://img.shields.io/badge/OpenAPI-3.1_utoipa-12110F?style=flat-square&logo=openapiinitiative&logoColor=D4B47A" />
  <img alt="Monthly Cost" src="https://img.shields.io/badge/Cloud_Cost-$0%2Fmonth-3D543E?style=flat-square" />
</p>

<p align="center">
  <strong>High-performance Rust Hexagonal Modular Monolith backend for the Rusdi &amp; Risa Wedding Digital Photo Booth.</strong><br />
  Engineered for zero GC pauses, ~16 MB idle RAM, NeonDB scale-to-zero efficiency, Cloudinary zero-waste direct uploads, and UU PDP guest privacy compliance.
</p>

---

## Architecture Overview

This backend follows **Hexagonal Architecture (Ports &amp; Adapters)** enforced at compile time via a **6-crate Cargo Workspace**:

```mermaid
flowchart LR
  Clients["Kiosk PWA • Guest Mobile • 4K Live Wall • Admin WO"]
  API["crates/api\n(Axum 0.8 • SSE/WS • Askama SSR)"]
  APP["crates/application\n(Use Cases • LiveWallHub • garde DTOs)"]
  DOM["crates/domain\n(Pure Rust • Zero I/O • 10 Port Traits)"]
  INFRA["crates/infrastructure\n(NeonDB • Cloudinary • Moka • Brevo/Resend • Telegram)"]
  WRK["crates/worker\n(Notify Outbox • PII Sweeper • Orphan Cleanup)"]

  Clients --> API --> APP --> DOM
  INFRA -. implements .-> DOM
  WRK --> APP
  WRK --> INFRA
```

### Workspace Crates

| Crate | Layer | Responsibility |
| :--- | :--- | :--- |
| **`crates/domain`** | Core | Pure business entities, validated value objects (`ShortCode`, `EmailAddress`, `PhoneE164`, XSS-safe `SanitizedSvgPath`, `AccessToken`), `DomainError`, `LiveWallEvent`, and **10 outbound port traits**. Zero I/O dependencies. |
| **`crates/application`** | Use Cases | Command/Query DTOs, idempotent session sync, media upload signing, guest gallery cache-aside lookup, moderation, analytics, and zero-copy `LiveWallHub`. |
| **`crates/infrastructure`** | Outbound Adapters | NeonDB SQLx repositories (`FOR UPDATE SKIP LOCKED`), Cloudinary SHA-256 signer &amp; constant-time webhook verifier, Moka W-TinyLFU cache, Brevo-to-Resend failover mailer, Telegram WO alert bot. |
| **`crates/worker`** | Background Tasks | Event-driven `tokio::sync::Notify` transactional outbox processor, UU PDP H+7 PII retention sweeper, Cloudinary orphan sweeper. |
| **`crates/api`** | Inbound Adapter | Axum 0.8 HTTP/SSE/WS router, RFC 9457 Problem Details, Kiosk HMAC + Admin JWT extractors, `tower_governor` rate limiting, Askama SSR guest gallery, OpenAPI 3.1 (`utoipa 6`). |
| **`crates/server`** | Binary | `rusdi-risa-server` entrypoint with `mimalloc`, `SecretString` config, JSON tracing, and graceful shutdown. |

---

## NeonDB &amp; Free-Tier Stack (`$0 / month`)

| Service | Free Tier Quota | Safeguard Strategy |
| :--- | :--- | :--- |
| **NeonDB (PostgreSQL 17)** | 100 CU-hours/mo, 1 GB storage, 5 GB egress | Pooled `-pooler` runtime URL, `min_connections = 0`, `moka` cache-aside shield |
| **Cloudinary** | 25 Credits/mo | Direct signed browser uploads, zero eager transforms, single named wall thumbnail (`t_rr_wall_thumb`) |
| **Brevo + Resend** | 300 + 100 emails/day | `CompositeEmailAdapter` automatic failover on quota exhaustion |
| **Telegram Bot API** | Unlimited free | Instant WO alerts when paper &le; 20 sheets, camera drops, or offline queue builds up |

---

## Database Migrations (`migrations/`)

1. `202612010001_init_wedding_events.sql` — Event config, venue theme, print quota, Argon2id PIN hash.
2. `202612010002_create_templates_and_sessions.sql` — Template catalog &amp; idempotent UUIDv7 `photo_sessions`.
3. `202612010003_create_media_assets_and_wishes.sql` — Cloudinary `media_assets` &amp; UU PDP `delivery_requests`.
4. `202612010004_create_outbox_jobs_and_audit_logs.sql` — `outbox_jobs` queue &amp; `kiosk_heartbeats`.
5. `202612010005_create_indexes_and_triggers.sql` — Partial indexes &amp; `updated_at` triggers.

---

## Development Roadmap

- **Session 1 (Complete):** Cargo Workspace (6 crates), 5 NeonDB SQLx migrations, complete pure `crates/domain` (errors, 5 value objects, 8 entities, domain events, 10 port traits, unit tests).
- **Session 2 (Complete):** `crates/application` — Validated DTOs (`garde`), 9 modular use cases (each in its own folder), zero-copy `LiveWallHub` (256-event ring buffer), Argon2id/JWT/HMAC `AuthService`, and mock-port unit tests.
- **Session 3 (Complete):** `crates/infrastructure` — NeonDB SQLx 0.9 pooled repositories (`min_connections = 0`, `FOR UPDATE SKIP LOCKED`), Cloudinary SHA-256 signer/constant-time webhook verifier/URL builder, Moka &amp; Upstash cache adapters, Brevo-to-Resend failover mailer, Telegram WO alerts, and `wiremock` integration tests.
- **Session 4 (Complete):** Askama Ivory Atelier SSR &amp; email templates (`< 8 KB`, `noindex, nofollow`, auto-escaping) &amp; `crates/worker` (`tokio::sync::Notify` outbox processor, UU PDP H+7 PII retention sweeper, Cloudinary orphan sweeper, graceful shutdown supervisor).
- **Session 5 (Complete):** `crates/api` — Axum 0.8 router, Tower middleware stack, RFC 9457 `ProblemDetails`, Kiosk HMAC + Admin JWT + `garde` JSON extractors, `tower_governor` rate limiting, 8 handler folders (Askama SSR `/p/{short_code}`, SSE &amp; WS Live Wall), OpenAPI 3.1 (`utoipa 6` + Scalar UI `/docs`), and Axum `oneshot` tests.
- **Session 6:** `crates/server` binary (`mimalloc`), Distroless `Dockerfile`, Docker Compose, CI workflow, `k6` load test.

---

## Quick Start

```powershell
# Copy environment template
Copy-Item .env.example .env

# Run workspace checks & unit tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

<p align="center">
  <sub>Lumina Atelier Booth Backend — Crafted for <strong>Rusdi &amp; Risa</strong> (29 December 2026 • Jakarta • <code>#RusdiRisaForever</code>).</sub>
</p>
