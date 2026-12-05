# syntax=docker/dockerfile:1

# ---- Build the WASM app ----------------------------------------------------
# The output is platform independent, so build once on the native platform
# and copy it into every target-arch image.
FROM --platform=$BUILDPLATFORM rust:1.100.1-slim AS build

ARG TRUNK_VERSION=0.22.2

RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN case "$(uname -m)" in \
      x86_64) triple=x86_64-unknown-linux-musl ;; \
      aarch64) triple=aarch64-unknown-linux-musl ;; \
      *) echo "unsupported build arch $(uname -m)" && exit 1 ;; \
    esac \
    && curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-${triple}.tar.gz" \
       | tar -xz -C /usr/local/bin trunk

WORKDIR /app
# rust-toolchain.toml pins the version and adds the wasm32 target.
COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs \
    && cargo fetch --locked --target wasm32-unknown-unknown \
    && rm -rf src

COPY . .
RUN trunk build --release --locked \
    && cp docker/Caddyfile dist-Caddyfile \
    # Readable by the unprivileged runtime user whatever the host umask was.
    && chmod -R a+rX dist && chmod 0644 dist-Caddyfile

# ---- Runtime: Caddy serving dist/ and proxying /v1 -------------------------
FROM caddy:2.11.9-alpine

ENV PORT=8080 \
    XDG_CONFIG_HOME=/tmp/caddy-config \
    XDG_DATA_HOME=/tmp/caddy-data

COPY --from=build /app/dist-Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/dist /srv

USER 65534:65534
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=3s CMD ["wget", "-qO-", "http://127.0.0.1:8080/healthz"]

CMD ["caddy", "run", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"]
