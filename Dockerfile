# Stage 1: Compute Cargo Recipe
FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Stage 2: Cache Dependencies & Compile Release Binary
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

COPY . .
RUN cargo build --release --bin rusdi-risa-server

# Stage 3: Minimal Google Distroless Runtime (~35 MB Total Image)
FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=builder /app/target/release/rusdi-risa-server /app/server
COPY --from=builder /app/migrations /app/migrations

ENV APP_ENV=production
ENV RUST_LOG="info,rusdi_risa_server=info,api=info,worker=info,sqlx=warn"
ENV HOST=0.0.0.0
ENV PORT=8080
EXPOSE 8080
USER nonroot:nonroot
ENTRYPOINT ["/app/server"]
