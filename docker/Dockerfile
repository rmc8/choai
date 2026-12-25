# syntax=docker/dockerfile:1

FROM node:24-slim AS frontend-builder
RUN corepack enable && corepack prepare pnpm@12.30.1 --activate
WORKDIR /build/frontend
COPY frontend/package.json frontend/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY frontend ./
RUN pnpm run build

FROM rust:1.89-slim-bookworm AS rust-builder
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY backend/Cargo.toml backend/Cargo.lock ./backend/
COPY backend/crates ./backend/crates
# workspace.members の解決用（choai-cli のビルドではコンパイルされない）。
COPY backend/apps/desktop/Cargo.toml ./backend/apps/desktop/Cargo.toml
RUN mkdir -p backend/apps/desktop/src && printf 'fn main() {}\n' > backend/apps/desktop/src/main.rs
WORKDIR /build/backend
RUN cargo build --release -p choai-cli --bin choai
RUN mkdir -p /data && chown 65532:65532 /data

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=rust-builder /build/backend/target/release/choai /usr/local/bin/choai
COPY --from=frontend-builder /build/frontend/build /app/web
COPY --from=rust-builder --chown=65532:65532 /data /data
USER nonroot:nonroot
EXPOSE 8787
VOLUME ["/data"]
ENTRYPOINT ["/usr/local/bin/choai"]
CMD ["serve", "--db", "/data/choai.db", "--token-file", "/data/token", "--bind", "0.0.0.0:8787", "--static-dir", "/app/web", "--mcp-http"]
