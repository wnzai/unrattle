// NODE_PATH=<playwright install>/node_modules node site/playground/tests/poisoning.pw.mjs <site-dir> [chromium|webkit]
// Adversarial upstream for the Service Worker and the WASM loader. A local
// server plays a misbehaving host for the Playground's JS/CSS/WASM:
//   404 text/html        missing file answered by 404.html
//   200 text/html        Cloudflare-style SPA fallback (home page HTML)
//   200 truncated        short WASM body with application/wasm
//   200 not-\0asm        bytes that are not a WASM module
//   200 text/html (js)   HTML in place of the wasm-bindgen glue
//   200 text/plain (js)  HTML body relabelled by a proxy as text/plain
//   200 octet-stream     HTML body as application/octet-stream for JS or CSS
//   302 redirect         JS/CSS/WASM moved to another URL (real bytes there)
//   200 padded JS        text/javascript: BOM + 600 spaces + <!doctype html>
//   200 text/plain WASM  the real module bytes, labelled text/plain
// Checks, for a first visit and for an upgrade over a healthy install:
//   * the poisoned response is never written to Cache Storage, and a healthy
//     cached copy is never replaced;
//   * a failed install leaves the previous worker and its cache in charge;
//   * the page shows the localized failure and Retry, without losing an edit;
//   * once the host serves the real files, Retry recovers at once and the
//     offline cache holds valid WASM, JS and CSS, so an offline reload converts.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { createServer } from 'node:http';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { FIRST } from '../messages.js';

const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const [input, engine = 'chromium'] = process.argv.slice(2);
assert.ok(input, 'usage: poisoning.pw.mjs <site-dir> [chromium|webkit]');
const browserType = { chromium, webkit }[engine];
assert.ok(browserType, `Unsupported engine: ${engine}`);
const repo = path.resolve(import.meta.dirname, '../../..');
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-poison-'));
const site = path.join(temp, 'site');
fs.cpSync(path.resolve(input), site, { recursive: true });
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml', '.ico': 'image/x-icon', '.png': 'image/png', '.json': 'application/json',
  '.webmanifest': 'application/manifest+json', '.zip': 'application/zip' };
const notFound = fs.existsSync(path.join(site, '404.html')) ? fs.readFileSync(path.join(site, '404.html')) : Buffer.from('<!doctype html><title>404</title>');
const home = fs.existsSync(path.join(site, 'index.html')) ? fs.readFileSync(path.join(site, 'index.html')) : Buffer.from('<!doctype html><title>home</title>');

// mode: null (healthy) or one of the attacks above. Applies to WASM/JS by kind.
let attack = null;
const hits = [];
const kind = (pathname) => /unrattle_wasm_bg(?:\.[0-9a-f]{12})?\.wasm$/.test(pathname) ? 'wasm'
  : /unrattle_wasm(?:\.[0-9a-f]{12})?\.js$/.test(pathname) ? 'glue'
  : /\/playground\/(?:v\/)?playground(?:\.[0-9a-f]{12})?\.css$/.test(pathname) ? 'css'
  : /\/playground\/(?:v\/)?messages(?:\.[0-9a-f]{12})?\.js$/.test(pathname) ? 'module' : null;
const fakeHtml = Buffer.from('\uFEFF\n  <!DOCTYPE html><html>wrong</html>\n');
// Longer than any fixed-size sniffing window.
const paddedHtml = Buffer.from('\uFEFF' + ' '.repeat(600) + '<!doctype html><html>wrong</html>\n');
const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  const pathname = decodeURIComponent(url.pathname);
  const k = kind(pathname);
  if (attack && k && attack.targets.includes(k) && !url.searchParams.has('moved')) {
    hits.push(`${attack.name} ${pathname}`);
    if (attack.name === '404-html') { res.writeHead(404, { 'Content-Type': types['.html'], 'Cache-Control': 'no-store' }); return res.end(notFound); }
    if (attack.name === 'spa-200-html') { res.writeHead(200, { 'Content-Type': types['.html'], 'Cache-Control': 'public, max-age=31536000, immutable' }); return res.end(home); }
    const real = fs.readFileSync(path.join(site, pathname));
    if (attack.name === 'truncated') { res.writeHead(200, { 'Content-Type': types['.wasm'] }); return res.end(real.subarray(0, real.length >> 1)); }
    if (attack.name === 'plain-html') { res.writeHead(200, { 'Content-Type': 'text/plain; charset=utf-8' }); return res.end(fakeHtml); }
    if (attack.name === 'octet-html') { res.writeHead(200, { 'Content-Type': 'application/octet-stream' }); return res.end(fakeHtml); }
    if (attack.name === 'padded-js') { res.writeHead(200, { 'Content-Type': 'text/javascript' }); return res.end(paddedHtml); }
    if (attack.name === 'plain-wasm') { res.writeHead(200, { 'Content-Type': 'text/plain' }); return res.end(fs.readFileSync(path.join(site, pathname))); }
    if (attack.name === 'redirect') { res.writeHead(302, { Location: `${pathname}?moved=1`, 'Cache-Control': 'no-store' }); return res.end(); }
    if (attack.name === 'bad-magic') { res.writeHead(200, { 'Content-Type': types['.wasm'] }); return res.end(Buffer.concat([Buffer.from('<!do'), real.subarray(4)])); }
  }
  let file = path.join(site, pathname);
  if (!file.startsWith(site)) file = path.join(site, '__missing__');
  if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, 'index.html');
  if (!fs.existsSync(file)) { res.writeHead(404, { 'Content-Type': types['.html'] }); return res.end(notFound); }
  res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-cache' });
  res.end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const playground = `http://127.0.0.1:${server.address().port}/playground/?lang=en`;
const draft = '#![dialect(Rust)]\nfn main() { println!("POISON_DRAFT"); }\n';
const cacheName = () => fs.readFileSync(path.join(site, 'playground/sw.js'), 'utf8').match(/const cacheName = '([^']+)'/)[1];

// Every cached JS/CSS/WASM entry is the real file: right type, valid module.
const inspectCaches = (page) => page.evaluate(async () => {
  const out = { keys: await caches.keys(), bad: [], wasm: 0 };
  for (const key of out.keys) {
    const cache = await caches.open(key);
    for (const request of await cache.keys()) {
      const response = await cache.match(request);
      const pathname = new URL(request.url).pathname;
      const type = response.headers.get('Content-Type') || '';
      const bytes = new Uint8Array(await response.arrayBuffer());
      if (response.status !== 200) out.bad.push(`${key} ${pathname} status ${response.status}`);
      if (/\.(?:js|css|wasm)$/.test(pathname) && type.startsWith('text/html')) out.bad.push(`${key} ${pathname} is HTML`);
      const text = new TextDecoder().decode(bytes).replace(/^\uFEFF/, '').trimStart();
      if (/\.m?js$/.test(pathname) && (!/^(?:text|application)\/(?:x-)?(?:java|ecma)script\b/.test(type) || text.startsWith('<'))) {
        out.bad.push(`${key} ${pathname} is not JavaScript (${type})`);
      }
      if (pathname.endsWith('.css') && (!type.startsWith('text/css') || text.startsWith('<'))) {
        out.bad.push(`${key} ${pathname} is not CSS (${type})`);
      }
      if (pathname.endsWith('.wasm')) {
        out.wasm++;
        if (!/^application\/(?:wasm|octet-stream)\b/.test(type)) out.bad.push(`${key} ${pathname} WASM typed ${type}`);
        if (!WebAssembly.validate(bytes)) out.bad.push(`${key} ${pathname} invalid WASM (${bytes.length} bytes)`);
      }
    }
  }
  return out;
});
const settle = (page) => page.evaluate(async () => {
  const reg = await navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' });
  const worker = reg.installing || reg.waiting || reg.active;
  // First visits only: with no controller an installed worker activates by itself.
  while (worker && !['activated', 'redundant'].includes(worker.state)) {
    await new Promise((resolve) => worker.addEventListener('statechange', resolve, { once: true }));
  }
  return { state: worker?.state ?? 'none', active: !!reg.active, waiting: !!reg.waiting };
});
// Playwright's WebKit on macOS attributes synthetic mouse clicks to <html>;
// activate controls through the DOM so both engines run the same handlers.
const press = (page, selector) => page.locator(selector).evaluate((el) => el.click());
const failed = (page) => page.waitForFunction((message) => document.querySelector('#status.bad')?.textContent === message
  && !document.querySelector('#recovery').hidden, FIRST.en.failed, { timeout: 30_000 });

const attacks = [
  { name: '404-html', targets: ['wasm'] },
  { name: 'spa-200-html', targets: ['wasm'] },
  { name: 'truncated', targets: ['wasm'] },
  { name: 'bad-magic', targets: ['wasm'] },
  { name: '404-html', targets: ['glue'] },
  { name: 'spa-200-html', targets: ['glue'] },
  { name: 'plain-html', targets: ['glue'] },
  { name: 'octet-html', targets: ['glue'] },
  { name: 'padded-js', targets: ['glue'] },
];
// The page itself keeps working under these (CSS is cosmetic, redirects are
// followed, messages.js is cached by the worker before the page needs it
// again); only the Service Worker may not keep what it was given.
const workerOnly = [
  { name: 'octet-html', targets: ['css'] },
  { name: 'plain-html', targets: ['module'] },
  { name: 'redirect', targets: ['css'] },
  { name: 'redirect', targets: ['glue'] },
  { name: 'redirect', targets: ['wasm'] },
  { name: 'padded-js', targets: ['module'] },
  // The page refuses a text/plain module too; the worker is what must not keep it.
  { name: 'plain-wasm', targets: ['wasm'] },
];
const browser = await browserType.launch();
let passed = 0;
try {
  // 1. First visit against a poisoned host: nothing poisoned is cached, the
  //    page offers Retry, and Retry recovers once the host is healthy.
  for (const a of attacks) {
    const label = `${engine} first visit, ${a.name} for ${a.targets.join('+')}`;
    const context = await browser.newContext({ viewport: { width: 390, height: 900 }, locale: 'en-US' });
    const page = await context.newPage();
    const pageErrors = [];
    page.on('pageerror', (e) => pageErrors.push(e.message));
    attack = a;
    hits.length = 0;
    await page.goto(playground);
    await failed(page);
    const sw = await settle(page);
    assert.notEqual(sw.state, 'activated', `${label}: worker must not activate on a poisoned shell (${JSON.stringify(sw)})`);
    const before = await inspectCaches(page);
    assert.deepEqual(before.bad, [], `${label}: poisoned entries in Cache Storage`);
    assert.ok(!before.keys.includes(cacheName()), `${label}: no cache left by the rejected install`);
    assert.ok(hits.length > 0, `${label}: the attack was served`);
    await press(page, '#tab-source');
    await page.locator('#input').fill(draft);
    attack = null;
    await press(page, '#retry');
    await page.waitForSelector('#status.ok', { timeout: 30_000 });
    assert.equal(await page.locator('#input').inputValue(), draft, `${label}: edit survives retry`);
    assert.equal(await page.locator('#recovery').isHidden(), true);
    assert.deepEqual(pageErrors, [], `${label}: unhandled page errors`);
    // The healthy host now lets the worker install; its cache is all valid.
    await page.reload();
    await page.waitForSelector('#status.ok', { timeout: 30_000 });
    const healed = await settle(page);
    assert.equal(healed.state, 'activated', `${label}: worker installs after recovery`);
    const after = await inspectCaches(page);
    assert.deepEqual(after.bad, [], `${label}: cache after recovery`);
    assert.ok(after.keys.includes(cacheName()) && after.wasm >= 1, `${label}: offline shell holds WASM`);
    console.log(`ok - ${label}: not cached, Retry recovers with the edit, healthy install afterwards`);
    passed++;
    await context.close();
  }

  // 1b. The worker alone must reject relabelled HTML and redirects: install
  //     fails and caches nothing, and once the host heals an offline reload
  //     still converts (the reviewer's reproduction of the cache-poisoning bug).
  for (const a of workerOnly) {
    const label = `${engine} first visit, worker sees ${a.name} for ${a.targets.join('+')}`;
    const context = await browser.newContext({ viewport: { width: 390, height: 900 }, locale: 'en-US' });
    const page = await context.newPage();
    attack = a;
    hits.length = 0;
    await page.goto(playground, { waitUntil: 'domcontentloaded' });
    const sw = await settle(page);
    assert.ok(hits.length > 0, `${label}: the attack was served`);
    assert.equal(sw.state, 'redundant', `${label}: worker install is rejected (${JSON.stringify(sw)})`);
    const before = await inspectCaches(page);
    assert.deepEqual(before.bad, [], `${label}: poisoned entries in Cache Storage`);
    assert.ok(!before.keys.includes(cacheName()), `${label}: no cache left by the rejected install`);
    attack = null;
    await page.reload();
    await page.waitForSelector('#status.ok', { timeout: 30_000 });
    assert.equal((await settle(page)).state, 'activated', `${label}: worker installs after recovery`);
    const after = await inspectCaches(page);
    assert.deepEqual(after.bad, [], `${label}: cache after recovery`);
    await context.setOffline(true);
    await page.reload();
    await page.waitForSelector('#status.ok, #status.bad', { timeout: 30_000 });
    assert.equal(await page.locator('#status.ok').count(), 1, `${label}: offline reload converts`);
    console.log(`ok - ${label}: install rejected, nothing cached, offline reload converts after recovery`);
    passed++;
    await context.close();
  }

  // 2. Upgrade over a healthy install: a new release whose files are poisoned
  //    must not replace the working cache, and the page keeps working offline.
  {
    const label = `${engine} upgrade`;
    const context = await browser.newContext({ viewport: { width: 1024, height: 900 }, locale: 'en-US' });
    const page = await context.newPage();
    attack = null;
    await page.goto(playground);
    await page.waitForSelector('#status.ok', { timeout: 30_000 });
    assert.equal((await settle(page)).state, 'activated');
    const oldName = cacheName();
    const healthy = await inspectCaches(page);
    assert.deepEqual(healthy.bad, []);
    // Publish a "new release": change the worker so its cache name changes.
    const worker = path.join(site, 'playground/sw.js');
    const original = fs.readFileSync(worker, 'utf8');
    try {
      fs.appendFileSync(worker, '\n// next release\n');
      execFileSync('python3', [path.join(repo, 'scripts/sw-cache.py'), path.join(site, 'playground')]);
      const newName = cacheName();
      assert.notEqual(newName, oldName);
      for (const a of [...attacks, ...workerOnly]) {
        attack = a;
        const update = await page.evaluate(async () => {
          const reg = await navigator.serviceWorker.getRegistration();
          await reg.update().catch(() => {});
          const worker = reg.installing || reg.waiting;
          while (worker && !['installed', 'activated', 'redundant'].includes(worker.state)) {
            await new Promise((resolve) => worker.addEventListener('statechange', resolve, { once: true }));
          }
          return worker?.state ?? 'none';
        });
        assert.equal(update, 'redundant', `${label} ${a.name}: poisoned release is rejected (${update})`);
        const state = await inspectCaches(page);
        assert.deepEqual(state.bad, [], `${label} ${a.name}: cache after rejected release`);
        assert.ok(state.keys.includes(oldName), `${label} ${a.name}: active cache kept`);
        assert.ok(!state.keys.includes(newName), `${label} ${a.name}: no partial cache for the rejected release`);
        assert.ok(await page.evaluate(() => !!navigator.serviceWorker.controller), `${label} ${a.name}: page still controlled`);
        console.log(`ok - ${label}, ${a.name} for ${a.targets.join('+')}: release rejected, healthy cache ${oldName.slice(-8)} kept`);
        passed++;
      }
      // Ordinary reload while the host still poisons WASM is answered from the
      // healthy cache; then the host heals and the new release installs.
      assert.equal(attacks[1].name, 'spa-200-html');
      attack = attacks[1];
      await page.reload();
      await page.waitForSelector('#status.ok', { timeout: 30_000 });
      assert.equal(await page.evaluate(() => document.querySelector('#out').textContent.length > 0), true);
      attack = null;
      const healed = await page.evaluate(async () => {
        const reg = await navigator.serviceWorker.getRegistration();
        await reg.update();
        const worker = reg.installing || reg.waiting;
        while (worker && !['installed', 'activated', 'redundant'].includes(worker.state)) {
          await new Promise((resolve) => worker.addEventListener('statechange', resolve, { once: true }));
        }
        return worker?.state ?? 'none';
      });
      assert.equal(healed, 'installed', `${label}: healthy release installs and waits`);
      const final = await inspectCaches(page);
      assert.deepEqual(final.bad, []);
      assert.ok(final.keys.includes(newName), `${label}: new release cached`);
      console.log(`ok - ${label}: poisoned host served from healthy cache, healed release installs`);
      passed++;
    } finally {
      fs.writeFileSync(worker, original);
    }

    // 3. Retry while the host still poisons WASM must not repair the cache
    //    with the poisoned body (the ?retry=N path in the worker).
    for (const a of [...attacks, ...workerOnly].filter((x) => x.targets.includes('wasm'))) {
      attack = a;
      const repaired = await page.evaluate(async () => {
        const reg = await navigator.serviceWorker.ready;
        const shell = await (await fetch(reg.active.scriptURL)).text();
        const wasm = JSON.parse(shell.match(/const shell = (\[.*?\]);/s)[1]).find((p) => p.endsWith('.wasm'));
        const url = new URL(wasm, reg.active.scriptURL);
        url.searchParams.set('retry', '99');
        const response = await fetch(url);
        return response.status;
      });
      assert.ok(typeof repaired === 'number');
      const state = await inspectCaches(page);
      assert.deepEqual(state.bad, [], `${engine} retry with ${a.name}: cache not repaired with a poisoned body`);
      console.log(`ok - ${engine} retry fetch with ${a.name} (HTTP ${repaired}) leaves the cached WASM valid`);
      passed++;
    }
    attack = null;
    await context.close();
  }
} finally {
  await browser.close();
  server.close();
  fs.rmSync(temp, { recursive: true, force: true });
}
console.log(`ok - ${engine}: ${passed} poisoning scenarios`);
