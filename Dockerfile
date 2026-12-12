# Stage 1: Build embedded Nova Studio PWA
FROM node:22-slim AS web-builder
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web ./
RUN npm run build

# Stage 2: Compile single Rust binary with embedded PWA + SQLite + sqlite-vec
FROM rust:1.88-bookworm AS rust-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY benchmarks ./benchmarks
COPY --from=web-builder /src/web/dist ./web/dist
RUN cargo build --release --locked -p nova-cli

# Stage 3: Minimal runtime image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
RUN useradd -m -u 10001 nova
COPY --from=rust-builder /src/target/release/nova /usr/local/bin/nova
COPY benchmarks/memory_eval_dataset.json /etc/nova/memory_eval_dataset.json

USER nova
ENV NOVA_HOME=/data
VOLUME ["/data"]
EXPOSE 18780

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
  CMD curl -fsS http://127.0.0.1:18780/health || exit 1

ENTRYPOINT ["/usr/local/bin/nova"]
CMD ["--home", "/data", "serve", "--bind", "0.0.0.0:18780", "--seed-demo"]
