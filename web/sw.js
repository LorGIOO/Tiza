// Deja la pizarra lista para abrirse sin conexión. Con conexión siempre manda lo último publicado.
const CAJA = "tiza";
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== "GET" || u.origin !== location.origin) return;
  e.respondWith((async () => {
    const caja = await caches.open(CAJA);
    try {
      const r = await fetch(e.request);
      if (r.ok) caja.put(e.request, r.clone());
      return r;
    } catch (x) {
      const r = await caja.match(e.request, { ignoreSearch: true });
      if (r) return r;
      throw x;
    }
  })());
});
