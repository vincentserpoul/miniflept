# syntax=docker/dockerfile:1

# ---- Build the WASM app ----------------------------------------------------
# The output is platform independent, so build once on the native platform
# and copy it into every target-arch image.
FROM --platform=$BUILDPLATFORM rust:1.100.1-slim AS build

ARG TRUNK_VERSION=0.22.2

RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates brotli \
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
    # Precompress text assets; the server picks the variant the browser accepts.
    && find dist -type f \( -name '*.html' -o -name '*.js' -o -name '*.wasm' -o -name '*.css' \
         -o -name '*.svg' -o -name '*.webmanifest' \) \
         -exec gzip -9 -k {} \; -exec brotli -q 11 -k {} \; \
    # Readable by the unprivileged runtime user whatever the host umask was.
    && chmod -R a+rX dist && chmod 0644 docker/sws.toml

# ---- Runtime: static-web-server (scratch image, static files only) ---------
FROM ghcr.io/static-web-server/static-web-server:2.44.3

COPY --from=build /app/docker/sws.toml /etc/sws.toml
COPY --from=build /app/dist /srv

USER 65534:65534
EXPOSE 8080

# No shell in this image for a HEALTHCHECK: probe GET /health from outside.
CMD ["--config-file", "/etc/sws.toml"]
