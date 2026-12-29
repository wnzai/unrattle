// Pages and CI stamp the complete staged shell with scripts/sw-cache.py.
const cacheName = 'unrattle-playground-aa8f52e84edde6c20257656effaeec5e9d958c29877b61564795f2cf5914cccf';
const shell = ["./", "./index.html", "./manifest.webmanifest", "./logo-mark.svg",
  "../favicon.ico", "../language.js", "./boot.js", "./playground.css", "./playground.js", "./update.js", "./messages.js",
  "./examples.js", "./import.js", "./archive.js", "./zip.js", "./pkg/unrattle_wasm.js", "./pkg/unrattle_wasm_bg.wasm", "./pkg/word_frequency-rs.zip"];
// A connection that drops mid-download can still end as a complete 200
// response with a short body. Refuse to install a shell whose WASM does not
// validate, so a truncated module is never served from the offline cache.
async function checkWasm(cache) {
  for (const path of shell.filter(p => p.endsWith('.wasm'))) {
    const response = await cache.match(new URL(path, location.href));
    if (!response || !WebAssembly.validate(await response.arrayBuffer())) throw new Error('Invalid cached WASM: ' + path);
  }
}
self.addEventListener('install', event => event.waitUntil(
  caches.open(cacheName).then(cache =>
    cache.addAll(shell.map(path => new Request(path, { cache: 'reload' })))
      .then(() => checkWasm(cache))
      .catch(async error => {
        // A failed install must leave the active worker's cache usable.
        if (!self.registration.active || !(await cache.keys()).length) await caches.delete(cacheName);
        throw error;
      }))));
self.addEventListener('message', event => {
  if (event.data && event.data.type === 'SKIP_WAITING') self.skipWaiting();
});
self.addEventListener('activate', event => event.waitUntil((async () => {
  for (const key of await caches.keys()) {
    if (key.startsWith('unrattle-playground-') && key !== cacheName) await caches.delete(key);
  }
  await self.clients.claim();
})()));
self.addEventListener('fetch', event => {
  const url = new URL(event.request.url);
  if (event.request.method !== 'GET' || url.origin !== location.origin) return;
  if (!shell.some(p => new URL(p, location.href).pathname === url.pathname)) return;
  // The page's "Retry conversion" adds ?retry=N: go to the network first so
  // a retry really re-downloads, and fall back to the offline shell.
  if (url.searchParams.has('retry')) {
    event.respondWith(fetch(event.request).then(async response => {
      if (response.status === 200 && url.pathname.endsWith('.wasm')) {
        // Repair the shell key used by ordinary reloads. Cache failures must
        // never discard a usable network response.
        try {
          if (WebAssembly.validate(await response.clone().arrayBuffer())) {
            url.search = '';
            const cache = await caches.open(cacheName);
            await cache.put(url, response.clone());
          }
        } catch {
          // Storage may be unavailable or full.
        }
      }
      return response;
    }, () => caches.open(cacheName).then(cache => cache.match(url, { ignoreSearch: true }))
      .then(cached => cached || Response.error())));
    return;
  }
  event.respondWith(caches.open(cacheName).then(async cache =>
    await cache.match(url, { ignoreSearch: true }) || fetch(event.request)));
});
