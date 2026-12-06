# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

miniflept is a lean, Feedly-style, title-only Miniflux frontend: a Leptos (CSR) app compiled to WASM by Trunk, shipped as a PWA: static files in a static-web-server `scratch` image on ghcr.io, served from a subpath of the Miniflux domain behind the user's own reverse proxy. Clicking a title opens the article in a new tab and marks it read; scrolling past entries marks them read. There is no in-app article reader, by design.

## Layout

Single crate at the repo root (also the workspace root, so `[workspace.lints]` apply):

- `src/main.rs`: mounts the app and registers the service worker
- `src/app/`: the UI
  - `model.rs`: plain data (`Row`) and pure functions (paging offset, grouping, byline…), unit-tested natively: put new logic here when it needs no signals or DOM
  - `store.rs`: `Store`, a `Copy` bundle of signals provided as context, owning the reader state and the API side effects (`spawn_api` does nothing once the reader is torn down)
  - `icons.rs`: inline SVG paths, `Favicons` (feed icon cache) and `<FeedIcon>`
  - `login.rs`, `reader.rs` (screen + top bar), `sidebar.rs`, `entries.rs` (source strip, rows): components
- `src/api.rs`: Miniflux v1 client (gloo-net). Calls the same-origin `/v1/*`, never an absolute URL
- `src/storage.rs`: `localStorage` session and theme
- `src/time.rs`: integer-only RFC 3339 parsing and relative age (floats are denied by lints)
- `index.html`, `styles/main.css`, `public/` (manifest, `sw.js`, icons): Trunk inputs
- `docker/sws.toml`, `Dockerfile`: runtime image, static-web-server serving precompressed `dist/` (no proxying: `/v1/*` reaches Miniflux through the user's proxy)

## Commands

```bash
just serve https://miniflux.example.com   # trunk dev server proxying /v1
just dev                                  # check + clippy + test
just clippy / just clippy-wasm            # lints (native incl. tests / wasm32)
just test                                 # nextest
just ci                                   # full suite
just web-build                            # trunk build --release → dist/
just deploy host:/srv/miniflept           # web-build + rsync dist/
just docker-build                         # local image
```

## Rules

- Lints are strict (copied from youtun4): no `unwrap`/`expect`/`panic`/indexing/float arithmetic/`as` truncation in non-test code. Tests may use `unwrap`.
- Keep it lean: check `trunk build --release` WASM size before adding dependencies. The release profile is tuned for size (`opt-level = "z"`, fat LTO).
- Rust version is pinned only in `rust-toolchain.toml`. The Dockerfile base image tag should match it.
- Asset paths are relative (Trunk `public_url = "./"`, `sw.js`, manifest, `<img src>`) so the build works under a subpath. Only the API is absolute (`/v1/*`, at the origin root).
- `wasm-opt` needs the feature flags listed in `index.html` (`data-wasm-opt-params`).
