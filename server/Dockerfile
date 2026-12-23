# FUN FUN v0.1 — imagen del servidor (multi-stage, optimizada para Render)
FROM rust:1.100-slim-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends protobuf-compiler \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY protocol /build/protocol
COPY database /build/database
COPY server /build/server
WORKDIR /build/server
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -m funfun
COPY --from=builder /build/server/target/release/funfun-server /usr/local/bin/funfun-server
USER funfun
ENV BIND_ADDR=0.0.0.0:8080
# Render inyecta PORT y DATABASE_URL; el binario prioriza PORT.
EXPOSE 8080
CMD ["/usr/local/bin/funfun-server"]
