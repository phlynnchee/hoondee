# Multi-stage Dockerfile ความเร็วสูงสำหรับโปรแกรม "หุ่นดี" (Pure Rust 100% — รองรับ Render / Fly.io / Cloud Run)
FROM rust:bookworm AS builder

WORKDIR /app
RUN rustup target add wasm32-unknown-unknown && \
    ARCH=$(uname -m) && \
    if [ "$ARCH" = "aarch64" ]; then TRUNK_TARGET="aarch64-unknown-linux-gnu"; else TRUNK_TARGET="x86_64-unknown-linux-gnu"; fi && \
    curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v0.21.14/trunk-${TRUNK_TARGET}.tar.gz" | tar -xzf - -C /usr/local/bin && \
    chmod +x /usr/local/bin/trunk

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

WORKDIR /app/crates/frontend
RUN trunk build --release

WORKDIR /app
RUN cargo build --release -p hoondee-backend

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY --from=builder /app/target/release/hoondee-backend /app/hoondee-backend
COPY --from=builder /app/crates/frontend/dist /app/dist

ENV PORT=10000
EXPOSE 10000
CMD ["/app/hoondee-backend"]
