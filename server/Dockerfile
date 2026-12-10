# Multi-stage build for Valkryn MMORPG Server
FROM rust:1-bookworm AS builder

WORKDIR /app
COPY Cargo.toml ./
COPY shared ./shared
COPY server ./server
COPY client/Cargo.toml ./client/Cargo.toml
RUN mkdir -p client/src && echo "pub fn dummy() {}" > client/src/lib.rs && echo "fn main() {}" > client/src/main.rs

RUN cargo build --release --package valkryn-server --bin valkryn-server --bin run-migrations

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/valkryn-server /usr/local/bin/valkryn-server
COPY --from=builder /app/target/release/run-migrations /usr/local/bin/run-migrations
COPY server/migrations /app/migrations

EXPOSE 8080 8081

CMD ["valkryn-server"]
