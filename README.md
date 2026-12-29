# miniflept

A lean, Feedly-style frontend for [Miniflux](https://miniflux.app), written in
Rust with [Leptos](https://leptos.dev) and compiled to WebAssembly. It is a
title-only reader: click a title and the article opens in a new tab.

- Sidebar with categories, feeds and unread counts, plus **All** and **Read later**
- **Unread / All** toggle, **mark all as read**
- When a category is finished, one click leads to the next one with unread
  entries (automatic after **mark all as read**)
- Latest arrivals first, whatever their publication date
- Opening an article marks it read, and so does scrolling past it
- Star an entry to keep it in **Read later**
- Light / dark / system theme
- Works on desktop and mobile, and installs as an app (PWA)
- About 170 KB gzipped

## Run it

miniflept is static files only. The browser calls the Miniflux API at
`/v1/*` on the **same origin**, so serve it from the Miniflux domain, under a
subpath, with your reverse proxy routing everything else to Miniflux. No CORS
setup is needed. All paths are relative, so any subpath works; keep the
trailing slash.

### Container

`ghcr.io/vincentserpoul/miniflept` is [static-web-server](https://static-web-server.net)
on a `scratch` base (about 9 MB), listening on port 8080 as an unprivileged
user. Files are precompressed (brotli, gzip). `GET /health` answers `200` for
probes (the image has no shell for a Docker `HEALTHCHECK`).

```yaml
# compose.yaml, next to Miniflux
services:
  miniflept:
    image: ghcr.io/vincentserpoul/miniflept:latest
    restart: unless-stopped
```

```caddyfile
miniflux.example.com {
	redir /reader /reader/ 308
	handle_path /reader/* {
		reverse_proxy miniflept:8080
	}
	# Everything else is Miniflux, UI and API.
	handle {
		reverse_proxy miniflux:8080
	}
}
```

### Plain files

Each release also has the files attached as `miniflept-web.tar.gz` (or build
them with `just web-build`, output in `dist/`). Let the proxy serve them:

```caddyfile
miniflux.example.com {
	encode zstd gzip
	redir /reader /reader/ 308
	handle_path /reader/* {
		root * /srv/miniflept
		file_server
	}
	handle {
		reverse_proxy miniflux:8080
	}
}
```

Then open `https://miniflux.example.com/reader/` and sign in with a Miniflux
**API token** (Miniflux → Settings → API Keys) or your username and password.
The credentials stay in the browser's `localStorage`. Over HTTPS, the app
can be installed (PWA).

## Develop

Requirements: [rustup](https://rustup.rs) (the toolchain is pinned in
`rust-toolchain.toml`), [trunk](https://trunkrs.dev), [just](https://just.systems),
and optionally [prek](https://github.com/j178/prek) for git hooks.

```sh
just setup                                   # install git hooks
just serve https://miniflux.example.com      # dev server on :8080, proxies /v1
just dev                                     # check + clippy + tests
just ci                                      # everything CI runs
just docker-build && just docker-run     # static files only, on :8080
```

## Release

```sh
just release 0.2.0
git push origin main v0.2.0
```

The tag triggers `.github/workflows/release.yml`, which publishes a multi-arch
(amd64/arm64) image to `ghcr.io/vincentserpoul/miniflept` with tags `0.2.0`,
`0.2` and `latest`, and attaches the static build as `miniflept-web.tar.gz`.

Every Monday `.github/workflows/weekly-release.yml` updates `Cargo.lock`, checks
the result and, if anything changed, tags a patch release the same way.
