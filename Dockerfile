# syntax=docker/dockerfile:1
FROM rust:1.100-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends tcl8.6-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p aimoxide \
    && cp target/release/aimoxide /usr/local/bin/aimoxide

FROM debian:bookworm-slim
# tini reaps and forwards signals; telnet reaches the control port over `fly ssh`,
# and sqlite3 makes backups.
RUN apt-get update \
    && apt-get install -y --no-install-recommends libtcl8.6 tcl8.6 tini telnet sqlite3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 1999 --no-create-home --shell /usr/sbin/nologin aim
WORKDIR /app
COPY --from=build /usr/local/bin/aimoxide /usr/local/bin/aimoxide
COPY nsconfig.tcl ./
COPY home home
COPY deploy/entrypoint.sh /usr/local/bin/entrypoint
RUN aimoxide --install-home home && mkdir /data
ENV AIMOXIDE_DATA=/data AIMOXIDE_ADDRESS=0.0.0.0 PORT=8080
EXPOSE 8080
ENTRYPOINT ["tini", "--", "entrypoint"]
