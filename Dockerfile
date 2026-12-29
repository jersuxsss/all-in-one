FROM rust:1.94-slim-bookworm AS builder

WORKDIR /src

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY web ./web
COPY assets ./assets

RUN cargo build --release --locked

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /src/target/release/all-in-one /usr/local/bin/all-in-one

ENV MATADOR_DATA_DIR=/app/data
ENV DASHBOARD_BIND=0.0.0.0
ENV DASHBOARD_PORT=28571
EXPOSE 28571
VOLUME ["/app/data"]

CMD ["all-in-one"]
