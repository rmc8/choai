# syntax=docker/dockerfile:1

FROM rust:1.89-slim-bookworm AS builder
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY backend/Cargo.toml backend/Cargo.lock ./backend/
COPY backend/crates ./backend/crates
WORKDIR /build/backend
RUN cargo build --release -p choai-cli --bin choai
RUN mkdir -p /data && chown 65532:65532 /data

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /build/backend/target/release/choai /usr/local/bin/choai
COPY --from=builder --chown=65532:65532 /data /data
USER nonroot:nonroot
EXPOSE 8787
VOLUME ["/data"]
ENTRYPOINT ["/usr/local/bin/choai"]
CMD ["serve", "--db", "/data/choai.db", "--token-file", "/data/token", "--bind", "0.0.0.0:8787"]
