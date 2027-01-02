FROM rust:1-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crate ./crate
COPY lib ./lib
COPY bin ./bin
COPY admin ./admin
COPY flutter/uchat_app/rust ./flutter/uchat_app/rust
COPY .sqlx ./.sqlx
ENV SQLX_OFFLINE=true
RUN cargo build --locked --release -p uchat-server --no-default-features --features postgres,session-redis,cache-redis \
    && cargo build --locked --release -p uchat-admin

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/uchat-server /usr/local/bin/uchat-server
COPY --from=builder /app/target/release/uchat-admin /usr/local/bin/uchat-admin
RUN chmod 0755 /usr/local/bin/uchat-server /usr/local/bin/uchat-admin \
    && mkdir -p /var/log/uchat /var/lib/uchat/data
ENV RUST_LOG=info
WORKDIR /app
EXPOSE 25597 25598 25600
