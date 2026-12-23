// Le service worker de Routia, complété par `pwa.rs` (version et fichiers).
// Tous les sites de maxlestage.github.io partagent la même origine, donc les mêmes caches :
// chaque cache de ce site commence par PREFIX, et seuls ceux-là sont effacés.
const PREFIX = "routia-";
const CACHE = PREFIX + "__VERSION__"; // une empreinte de tout le site : neuve à chaque déploiement
const BASE = new URL("./", self.location.href).pathname; // /ROUTIA/ sur GitHub Pages
const OFFLINE = BASE + "offline.html";
const PRECACHE = __PRECACHE__;

self.addEventListener("install", (event) => {
  // "reload" : le navigateur peut avoir une vieille copie (GitHub Pages permet 10 minutes).
  const fresh = PRECACHE.map((url) => new Request(url, { cache: "reload" }));
  event.waitUntil(
    caches.open(CACHE).then((cache) => cache.addAll(fresh)).then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => keys.filter((key) => key.startsWith(PREFIX) && key !== CACHE))
      .then((old) => Promise.all(old.map((key) => caches.delete(key))))
      .then(() => self.clients.claim()),
  );
});

// Les pages : le réseau d'abord, puis la copie, puis la page hors ligne.
async function page(event) {
  const { request } = event;
  const cache = await caches.open(CACHE);
  try {
    const response = await fetch(request);
    if (response.ok) event.waitUntil(cache.put(request, response.clone()));
    return response;
  } catch {
    const url = new URL(request.url);
    const copy = (await cache.match(request, { ignoreSearch: true })) ||
      (await cache.match(`${url.pathname}/`));
    return copy || (await cache.match(OFFLINE)) || Response.error();
  }
}

// Les fichiers : la copie tout de suite, rafraîchie derrière.
async function file(event) {
  const { request } = event;
  const cache = await caches.open(CACHE);
  const copy = await cache.match(request);
  const network = fetch(request).then((response) => {
    if (response.ok && response.type === "basic") {
      event.waitUntil(cache.put(request, response.clone()));
    }
    return response;
  });
  if (!copy) return network;
  event.waitUntil(network.catch(() => {}));
  return copy;
}

self.addEventListener("fetch", (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== self.location.origin) return;
  if (!url.pathname.startsWith(BASE)) return;
  event.respondWith(request.mode === "navigate" ? page(event) : file(event));
});
