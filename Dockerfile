FROM rust:bookworm AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --release -p agentctl-cli -p agentctl-server

FROM node:22-bookworm AS web-builder
WORKDIR /web
COPY web/package.json ./
RUN npm install
COPY web/ ./
RUN npm run build

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /workspace/target/release/agentctl /usr/local/bin/
COPY --from=builder /workspace/target/release/agentctl-server /usr/local/bin/
COPY --from=web-builder /web/dist ./web/dist
ENV AGENTCTL_DATA=/data/data.db
VOLUME /data
EXPOSE 3000
CMD ["agentctl-server", "--port", "3000", "--web-dir", "/app/web/dist"]

# Dev/test stage with full toolchain
FROM rust:bookworm AS dev
WORKDIR /workspace
RUN rustup component add rustfmt clippy
COPY . .
