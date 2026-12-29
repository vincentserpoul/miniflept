// miniflept service worker: makes the app installable and lets the shell
// start offline. API calls (/v1/*) always go to the network.
// Paths are relative to this script, so the app can live under a subpath.
const CACHE = "miniflept-v2";
const ROOT = new URL("./", self.location).href;
const SHELL = [ROOT, "manifest.webmanifest", "icons/icon.svg"];

// Trunk's content-hashed file names, e.g. miniflept-0123456789abcdef_bg.wasm.
const HASHED = /[^/"'\s]+-[0-9a-f]{16}(?:_bg)?\.(?:js|wasm|css)/g;

// Stores a freshly fetched page and drops the hashed assets of older releases,
// i.e. those it does not mention.
async function updateShell(response) {
  const cache = await caches.open(CACHE);
  const html = await response.clone().text();
  await cache.put(ROOT, response);
  const current = new Set(html.match(HASHED));
  if (current.size === 0) return; // Not the app page: leave the assets alone.
  for (const request of await cache.keys()) {
    const [name] = request.url.match(HASHED) || [];
    if (name && !current.has(name)) await cache.delete(request);
  }
}

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(SHELL)));
  self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== self.location.origin || url.pathname.startsWith("/v1/")) {
    return;
  }

  // Pages: network first so a new release is picked up, cached shell offline.
  if (request.mode === "navigate") {
    event.respondWith(
      fetch(request)
        .then((response) => {
          if (response.ok) {
            event.waitUntil(updateShell(response.clone()));
          }
          return response;
        })
        .catch(() => caches.match(ROOT)),
    );
    return;
  }

  // Assets: file names are content-hashed by Trunk, so cache first.
  event.respondWith(
    caches.match(request).then(
      (hit) =>
        hit ||
        fetch(request).then((response) => {
          if (response.ok) {
            const copy = response.clone();
            caches.open(CACHE).then((cache) => cache.put(request, copy));
          }
          return response;
        }),
    ),
  );
});
