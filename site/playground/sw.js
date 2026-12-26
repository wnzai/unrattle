// Pages and CI stamp the complete staged shell with scripts/sw-cache.py.
const cacheName = 'unrattle-playground-866355434ce310a3b7f4a4a9133a26283b3ed49f7d94b457a605b60aeb055598';
const shell = ["./", "./index.html", "./manifest.webmanifest", "./logo-mark.svg",
  "../favicon.ico", "../language.js", "./playground.css", "./playground.js", "./update.js", "./messages.js",
  "./examples.js", "./import.js", "./archive.js", "./zip.js", "./pkg/unrattle_wasm.js", "./pkg/unrattle_wasm_bg.wasm", "./pkg/word_frequency-rs.zip"];
self.addEventListener('install', event => event.waitUntil(
  caches.open(cacheName).then(cache =>
    cache.addAll(shell.map(path => new Request(path, { cache: 'reload' })))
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
  event.respondWith(caches.open(cacheName).then(async cache =>
    await cache.match(url, { ignoreSearch: true }) || fetch(event.request)));
});
