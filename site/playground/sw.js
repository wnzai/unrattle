// Pages and CI stamp the complete staged shell with scripts/sw-cache.py.
const cacheName = 'unrattle-playground-aa8f52e84edde6c20257656effaeec5e9d958c29877b61564795f2cf5914cccf';
const shell = ["./", "./index.html", "./manifest.webmanifest", "./logo-mark.svg",
  "../favicon.ico", "../language.js", "./boot.js", "./playground.css", "./playground.js", "./update.js", "./messages.js",
  "./examples.js", "./import.js", "./archive.js", "./zip.js", "./pkg/unrattle_wasm.js", "./pkg/unrattle_wasm_bg.wasm", "./pkg/word_frequency-rs.zip"];
// Only a response that is really the expected file may enter Cache Storage.
// A host can answer a missing file with 404, or (as Cloudflare Pages does
// without a root 404.html) with 200 and the home page HTML; a dropped
// connection can end as a 200 with a short body. Reject all of these before
// anything is written, so a bad download never replaces a healthy copy.
const wantsHtml = path => path.endsWith('/') || path.endsWith('.html');
async function accept(path, response) {
  if (!response || response.status !== 200 || response.type === 'opaque') {
    throw new Error(`HTTP ${response ? response.status : 'error'} for ${path}`);
  }
  const type = (response.headers.get('Content-Type') || '').toLowerCase();
  if (!wantsHtml(path) && type.startsWith('text/html')) throw new Error(`HTML served for ${path}`);
  if (path.endsWith('.wasm') && !WebAssembly.validate(await response.clone().arrayBuffer())) {
    throw new Error(`Invalid WASM: ${path}`);
  }
  return response;
}
// Download and check the whole shell first, then write it. A failed install
// writes nothing, so the active worker's cache stays as it was.
self.addEventListener('install', event => event.waitUntil((async () => {
  const responses = await Promise.all(shell.map(async path =>
    [path, await accept(path, await fetch(new Request(path, { cache: 'reload' })))]));
  const cache = await caches.open(cacheName);
  try {
    await Promise.all(responses.map(([path, response]) => cache.put(new URL(path, location.href), response)));
  } catch (error) {
    // Storage full: drop the partial copy. cacheName is stamped from this
    // shell's contents, so it is never the active worker's cache.
    await caches.delete(cacheName);
    throw error;
  }
})()));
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
      if (url.pathname.endsWith('.wasm')) {
        // Repair the shell key used by ordinary reloads, but only with a
        // checked module. Cache failures must never discard the response.
        try {
          const checked = await accept(url.pathname, response.clone());
          url.search = '';
          const cache = await caches.open(cacheName);
          await cache.put(url, checked);
        } catch {
          // Not a valid module, or storage is unavailable or full.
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
