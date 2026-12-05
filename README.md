# miniflept

A lean, Feedly-style frontend for [Miniflux](https://miniflux.app), written in
Rust with [Leptos](https://leptos.dev) and compiled to WebAssembly. It is a
title-only reader: click a title and the article opens in a new tab.

- Sidebar with categories, feeds and unread counts, plus **All** and **Read later**
- **Unread / All** toggle, **mark all as read**
- Opening an article marks it read, and so does scrolling past it
- Star an entry to keep it in **Read later**
- Light / dark / system theme
- Works on desktop and mobile, and installs as an app (PWA)
- About 170 KB gzipped

## Run it

```sh
docker run -d -p 8080:8080 \
  -e MINIFLUX_URL=https://miniflux.example.com \
  ghcr.io/vincentserpoul/miniflept:latest
```

Open <http://localhost:8080> and sign in with a Miniflux **API token**
(Miniflux → Settings → API Keys) or your username and password. The
credentials stay in the browser's `localStorage`.

| Variable       | Default | Description                                                         |
| -------------- | ------- | ------------------------------------------------------------------- |
| `MINIFLUX_URL` | —       | Miniflux base URL: scheme, host and port only, with no path         |
| `PORT`         | `8080`  | Port Caddy listens on                                               |

The image is Caddy serving the static app. It also reverse-proxies `/v1/*` to
`MINIFLUX_URL`, so the browser only talks to one origin and Miniflux needs no
CORS setup. Serve it over HTTPS (behind your usual reverse proxy) so it can
be installed as an app.

### Without a container, next to Miniflux

The build is plain static files with relative paths, so it can be served
from a subpath of the Miniflux domain itself. The browser then calls
Miniflux's `/v1/*` on the same origin: no proxy, no CORS. Each release has
the files attached as `miniflept-web.tar.gz`, or build them with
`just web-build` (output in `dist/`).

```caddyfile
miniflux.example.com {
	encode zstd gzip

	# miniflept at /reader/ (the trailing slash matters: paths are relative)
	redir /reader /reader/ 308
	handle_path /reader/* {
		root * /srv/miniflept
		header {
			X-Content-Type-Options nosniff
			Referrer-Policy no-referrer
			X-Frame-Options DENY
		}
		@hashed {
			path_regexp \-[0-9a-f]{16}(_bg)?\.(js|wasm|css)$
			file
		}
		handle @hashed {
			header Cache-Control "public, max-age=31536000, immutable"
			file_server
		}
		handle {
			header Cache-Control "no-cache"
			file_server
		}
	}

	# Everything else is Miniflux, UI and API.
	handle {
		reverse_proxy miniflux:8080
	}
}
```

## Develop

Requirements: [rustup](https://rustup.rs) (the toolchain is pinned in
`rust-toolchain.toml`), [trunk](https://trunkrs.dev), [just](https://just.systems),
and optionally [prek](https://github.com/j178/prek) for git hooks.

```sh
just setup                                   # install git hooks
just serve https://miniflux.example.com      # dev server on :8080, proxies /v1
just dev                                     # check + clippy + tests
just ci                                      # everything CI runs
just docker-build && just docker-run https://miniflux.example.com
```

## Release

```sh
just release 0.2.0
git push origin main v0.2.0
```

The tag triggers `.github/workflows/release.yml`, which publishes a multi-arch
(amd64/arm64) image to `ghcr.io/vincentserpoul/miniflept` with tags `0.2.0`,
`0.2` and `latest`, and attaches the static build as `miniflept-web.tar.gz`.
