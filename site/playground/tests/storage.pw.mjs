// node storage.pw.mjs <staged-site> [engine] — real worker upgrades on loopback.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { extname, join } from 'node:path';
import { contrast } from './contrast.mjs';
import { TEXT } from '../messages.js';
import { zip } from '../zip.js';

const { chromium, webkit, firefox } = createRequire(import.meta.url)('playwright');
const [root, engine] = process.argv.slice(2);
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css',
  '.wasm': 'application/wasm', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon', '.webmanifest': 'application/manifest+json', '.zip': 'application/zip' };
let revision = 0;
const server = createServer((req, res) => {
  const path = new URL(req.url, 'http://localhost').pathname.replace(/\/$/, '/index.html');
  let body;
  try { body = readFileSync(join(root, path)); }
  catch { return res.writeHead(404).end(); }
  if (path.endsWith('/sw.js')) body = body.toString().replace('unrattle-playground-', 'unrattle-playground-' + revision + '-');
  if (path.endsWith('/index.html')) body = body.toString().replace('<html ', '<html data-build="' + revision + '" ');
  res.writeHead(200, { 'Content-Type': types[extname(path)] || 'application/octet-stream', 'Cache-Control': 'no-store' });
  res.end(body);
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const url = 'http://127.0.0.1:' + server.address().port + '/playground/?lang=en';
const source = tag => '#![dialect(Rust)]\nfn main() { println!("' + tag + '"); }\n';
const project = { name: 'two.zip', mimeType: 'application/zip', buffer: Buffer.from(zip([
  ['src/main.rt', source('ZIP_MAIN')], ['src/helper.rt', 'pub fn helper() {}'],
])) };
const key = 'unrattle-tab-draft';
const ready = page => page.waitForFunction(() => navigator.serviceWorker.controller && document.querySelector('#version').textContent.trim());
const saved = page => page.evaluate(k => sessionStorage.getItem(k), key);
const focus = page => page.evaluate(() => document.activeElement.id);
const value = page => page.inputValue('#input');

async function run(type) {
  const name = type.name();
  const context = await type.launchPersistentContext('', { hasTouch: true, viewport: { width: 1440, height: 900 } });
  context.setDefaultTimeout(15000);
  const errors = [];
  context.on('weberror', error => errors.push(error.error().message));
  try {
    async function open(fault) {
      const page = await context.newPage();
      await page.addInitScript(fault => {
        if (fault === 'security') {
          for (const store of ['localStorage', 'sessionStorage']) Object.defineProperty(window, store, {
            get() { throw new DOMException('Disabled', 'SecurityError'); },
          });
        } else if (fault === 'quota') {
          const write = Storage.prototype.setItem;
          Storage.prototype.setItem = function (k, v) {
            if (this === localStorage || (k === 'unrattle-pending-reload' && v.length > 32)) {
              throw new DOMException('Full', 'QuotaExceededError');
            }
            return write.call(this, k, v);
          };
        }
      }, fault);
      await page.goto(url);
      await ready(page);
      return page;
    }
    async function upgrade(...pages) {
      revision++;
      await pages[0].evaluate(async () => (await navigator.serviceWorker.ready).update().then(() => true));
      await Promise.all(pages.map(page => page.waitForSelector('#update-refresh')));
    }
    async function refresh(page, expected) {
      await Promise.all([page.waitForEvent('load'), page.evaluate(() => document.querySelector('#update-refresh').click())]);
      await ready(page);
      assert.equal(await page.getAttribute('html', 'data-build'), String(revision));
      assert.equal(await value(page), expected);
    }

    const a = await open('quota');
    await a.setInputFiles('#single', project);
    await a.waitForFunction(() => document.querySelector('#input').value.includes('ZIP_MAIN'));
    assert.ok((await saved(a)).includes('helper'));
    await a.reload();
    await ready(a);
    assert.equal(await value(a), source('ZIP_MAIN'));
    await a.fill('#input', source('TAB_A'));
    await a.selectOption('#lang', 'fr');
    assert.equal(await a.textContent('#storage-status span'), TEXT.fr.storageLimited);
    await a.focus('#input');
    const b = await open();
    await b.selectOption('#example', 'samples/modules');
    await b.fill('#input', source('TAB_B'));
    await b.selectOption('#lang', 'de');
    await upgrade(a, b);
    await Promise.all([refresh(a, source('TAB_A')), refresh(b, source('TAB_B'))]);
    assert.equal(await a.inputValue('#lang'), 'fr');
    assert.ok((await saved(a)).includes('helper'));
    assert.ok(!(await saved(b)).includes('TAB_A'));
    await b.close();
    await a.reload();
    await ready(a);
    assert.equal(await value(a), source('TAB_A'));
    console.log(name, 'ok 1-2 quota, ZIP, concurrent explicit upgrades and peer close');

    const blocked = await open('security');
    await blocked.fill('#input', source('MEMORY'));
    await blocked.focus('#input');
    assert.equal(await focus(blocked), 'input');
    assert.ok(await blocked.isVisible('#draft-save'));
    assert.ok(await blocked.evaluate(() => !dispatchEvent(new Event('beforeunload', { cancelable: true }))));
    await upgrade(a, blocked);
    await blocked.press('#update-refresh', 'Enter');
    await blocked.waitForSelector('#update-save');
    await blocked.focus('#input');
    await blocked.evaluate(() => navigator.serviceWorker.addEventListener('controllerchange', () => { window.changed = true; }));
    await refresh(a, source('TAB_A'));
    await blocked.waitForFunction(() => window.changed);
    assert.equal(await value(blocked), source('MEMORY'));
    assert.equal(await focus(blocked), 'input');
    assert.equal(await blocked.evaluate(() => document.body.inert), false);
    console.log(name, 'ok 3-4 denied storage, beforeunload and passive controllerchange');

    let layouts = 0;
    for (const colorScheme of ['light', 'dark']) {
      await a.emulateMedia({ colorScheme });
      await blocked.emulateMedia({ colorScheme });
      for (const width of [1440, 1024, 390, 320]) {
        await a.setViewportSize({ width, height: 844 });
        await blocked.setViewportSize({ width, height: 844 });
        for (const [lang, text] of Object.entries(TEXT)) {
          await a.selectOption('#lang', lang);
          assert.equal(await a.textContent('#storage-status span'), text.storageLimited);
          assert.ok(await a.isVisible('#storage-save'));
          assert.ok(await a.evaluate(() => {
            const notice = document.querySelector('#storage-status');
            const [message, action] = [...notice.children].map(el => el.getBoundingClientRect());
            return getComputedStyle(notice).display === 'flex' && document.documentElement.scrollWidth <= innerWidth
              && action.right <= innerWidth
              && (message.right <= action.left || message.bottom < action.top);
          }));
          await blocked.selectOption('#lang', lang);
          await contrast(a, ['#storage-status span', '#storage-save']);
          if (lang === 'de') {
            await contrast(blocked, ['#draft-message', '#draft-save', '#update-message', '#update-save']);
          }
          assert.equal(await blocked.textContent('#draft-message'), text.draftUnsaved);
          assert.equal(await blocked.textContent('#update-message'), text.updateSaveRequired);
          const issues = await blocked.evaluate(() => {
            const bad = [];
            if (document.documentElement.scrollWidth > innerWidth) bad.push('viewport');
            for (const id of ['draft-banner', 'update-banner']) {
              const el = document.getElementById(id);
              if (el.role !== 'status' || el.getAttribute('aria-live') !== 'polite') bad.push(id);
              const visible = [...el.querySelectorAll('span,button,a,label')].filter(e => e.offsetWidth);
              for (const node of visible) {
                const r = node.getBoundingClientRect();
                if (r.left < 0 || r.right > innerWidth || node.scrollWidth > node.clientWidth + 1 ||
                    node.scrollHeight > node.clientHeight + 1) bad.push(node.id || node.textContent);
              }
              const [msg, controls] = [...el.children].map(e => e.getBoundingClientRect());
              if (msg.bottom > controls.top && msg.right > controls.left) bad.push('overlap');
            }
            return bad;
          });
          assert.deepEqual(issues, [], [name, colorScheme, width, lang, ...issues].join(' '));
          if (process.env.RUN32_SHOTS && width === 320 && lang === 'de') {
            await a.screenshot({ path: join(process.env.RUN32_SHOTS, name + '-notice-' + colorScheme + '.png') });
            await blocked.screenshot({ path: join(process.env.RUN32_SHOTS, name + '-' + colorScheme + '.png') });
          }
          layouts++;
        }
      }
    }
    assert.equal(await value(blocked), source('MEMORY'));
    await blocked.close();
    console.log(name, 'ok 5 localized layout checks', layouts);

    const c = await open();
    await c.fill('#input', source('GOOD'));
    const previous = await saved(c);
    await c.evaluate(() => {
      const write = Storage.prototype.setItem;
      Storage.prototype.setItem = function (k, v) {
        if (this === sessionStorage) throw new DOMException('Full', 'QuotaExceededError');
        return write.call(this, k, v);
      };
    });
    await c.setInputFiles('#single', project);
    await c.waitForSelector('#draft-save');
    assert.equal(await value(c), source('ZIP_MAIN'));
    assert.equal(await saved(c), previous);
    console.log(name, 'ok 6 failed import save preserves prior snapshot');
    await c.close();

    const d = await open();
    await d.selectOption('#lang', 'ja');
    const peer = await open();
    await peer.selectOption('#lang', 'es');
    await d.reload();
    await ready(d);
    assert.equal(await d.inputValue('#lang'), 'ja');
    assert.equal(await d.evaluate(() => localStorage.getItem('unrattle-lang')), 'es');
    await d.focus('#input');
    await peer.evaluate(() => document.querySelector('#update-auto').click());
    await d.waitForFunction(() => !document.querySelector('#update-auto').checked);
    assert.equal(await focus(d), 'input');
    console.log(name, 'ok 7 shared preferences without stale replay or focus loss');
    for (const raw of ['{"v":1,', JSON.stringify({ v: 1, files: { 'big.rt': 'x'.repeat(270000) } })]) {
      await d.evaluate(({ key, raw, fallback }) => {
        localStorage.setItem('unrattle-update-prefs', '{');
        sessionStorage.setItem('unrattle-pending-reload', raw);
        sessionStorage.setItem(key, raw);
        sessionStorage.setItem('unrattle-parked-draft', JSON.stringify({ v: 1, files: { 'main.rt': fallback }, old: true }));
      }, { key, raw, fallback: source('PARKED') });
      await d.reload();
      await ready(d);
      assert.equal(await value(d), source('PARKED'));
    }
    await d.evaluate(code => sessionStorage.setItem('unrattle-pending-reload',
      JSON.stringify({ files: { 'main.rt': code }, current: 'main.rt' })), source('LEGACY'));
    await d.addInitScript(() => {
      const write = Storage.prototype.setItem;
      Storage.prototype.setItem = function (k, v) {
        if (k === 'unrattle-tab-draft' && !window.recovered) throw new DOMException('Full', 'QuotaExceededError');
        return write.call(this, k, v);
      };
    });
    await d.reload();
    await ready(d);
    assert.equal(await value(d), source('LEGACY'));
    assert.ok(await d.isVisible('#draft-save'));
    assert.ok(await d.evaluate(() => sessionStorage.getItem('unrattle-pending-reload').includes('LEGACY')));
    await d.evaluate(() => { window.recovered = true; });
    await d.fill('#input', source('LEGACY_RECOVERED'));
    assert.equal(await d.evaluate(() => sessionStorage.getItem('unrattle-pending-reload')), null);
    assert.ok((await saved(d)).includes('LEGACY_RECOVERED'));
    console.log(name, 'ok 8-10 truncated, oversized and legacy recovery');
    await d.close();
    await peer.close();
    await a.close();

    // One deployment with three different states. A clean example needs no
    // durable draft, but a newly imported ZIP is already user data.
    const clean = await open();
    const original = await value(clean);
    const imported = await open();
    await imported.setInputFiles('#single', project);
    await imported.waitForFunction(() => document.querySelector('#input').value.includes('ZIP_MAIN'));
    const recovering = await open();
    await upgrade(clean, imported, recovering);
    const normal = await recovering.textContent('#update-message');
    await recovering.evaluate(() => {
      const write = Storage.prototype.setItem;
      window.full = 'both';
      Storage.prototype.setItem = function (k, v) {
        if (window.full === 'both' || (window.full === 'local' && this === localStorage)) {
          throw new DOMException('Full', 'QuotaExceededError');
        }
        return write.call(this, k, v);
      };
    });
    await recovering.selectOption('#lang', 'fr');
    const toggle = () => recovering.evaluate(() => {
      const auto = document.querySelector('#update-auto');
      auto.click();
      return auto.checked;
    });
    const expectedAuto = await toggle();
    await recovering.fill('#input', source('FULL'));
    await recovering.press('#update-refresh', 'Enter');
    await recovering.waitForSelector('#update-save');
    assert.ok(await recovering.isHidden('#storage-status'));
    await recovering.evaluate(() => { window.full = ''; });
    await recovering.fill('#input', source('RECOVERED'));
    assert.ok((await saved(recovering)).includes('RECOVERED'));
    assert.ok(await recovering.isHidden('#draft-banner'));
    assert.ok(await recovering.isHidden('#storage-status'));
    assert.ok(await recovering.isHidden('#update-save'));
    assert.equal(await recovering.textContent('#update-message'), TEXT.fr.updateSwReady);
    const autoSaved = () => recovering.evaluate(() => JSON.parse(localStorage.getItem('unrattle-update-prefs')).autoCheck);
    assert.equal(await autoSaved(), expectedAuto);
    assert.equal(await recovering.evaluate(() => localStorage.getItem('unrattle-lang')), 'fr');
    assert.equal(await focus(recovering), 'input');
    console.log(name, 'ok 11-12 recovered quota flushes preferences and clears both stale notices');

    await recovering.evaluate(() => { window.full = 'local'; });
    const pendingAuto = await toggle();
    assert.ok(await recovering.isVisible('#storage-status'));
    await recovering.evaluate(() => { window.full = ''; });
    await recovering.selectOption('#lang', 'en');
    assert.equal(await autoSaved(), pendingAuto);
    assert.ok(await recovering.isHidden('#storage-status'));
    assert.equal(await recovering.textContent('#update-message'), normal);
    await recovering.evaluate(() => { window.full = 'local'; });
    await recovering.selectOption('#lang', 'ja');
    assert.ok(await recovering.isVisible('#storage-status'));
    await recovering.evaluate(() => { window.full = ''; });
    await toggle();
    assert.ok(await recovering.isHidden('#storage-status'));
    console.log(name, 'ok 13 local-only recovery through language and update controls');

    async function dismiss(page, button, banner) {
      await page.press(button, 'Enter');
      assert.ok(await page.isHidden(banner));
      assert.ok(['input', 'example'].includes(await focus(page)), button + ' returns focus to a visible control');
      assert.ok(await page.locator(':focus').isVisible());
    }
    await dismiss(recovering, '#update-dismiss', '#update-banner');
    await recovering.evaluate(() => { window.full = 'both'; });
    await recovering.selectOption('#lang', 'de');
    await recovering.fill('#input', source('SECOND_FAILURE'));
    await recovering.evaluate(() => { window.full = ''; });
    await recovering.selectOption('#lang', 'es');
    assert.ok(await recovering.isHidden('#draft-banner'));
    assert.ok(await recovering.isHidden('#storage-status'));
    assert.ok((await saved(recovering)).includes('SECOND_FAILURE'));
    await Promise.all([refresh(clean, original), refresh(imported, source('ZIP_MAIN'))]);
    assert.equal(await saved(clean), null);
    await clean.reload();
    await ready(clean);
    assert.ok(await clean.isHidden('#draft-banner'));
    assert.equal(await saved(clean), null);
    // Simulate an old build that incorrectly left its pristine tab snapshot behind.
    await clean.evaluate(k => {
      const example = document.querySelector('#example').value;
      const current = document.querySelector('#file').value;
      sessionStorage.setItem(k, JSON.stringify({ v: 1, example, current, files: { [current]: document.querySelector('#input').value } }));
    }, key);
    await clean.reload();
    await ready(clean);
    assert.ok(await clean.isHidden('#draft-banner'));
    assert.equal(await saved(clean), null);
    await imported.reload();
    await ready(imported);
    assert.equal(await value(imported), source('ZIP_MAIN'));
    assert.ok((await saved(imported)).includes('helper'));
    console.log(name, 'ok 14-15 pristine example and unedited import across upgrade and manual reload');
    await imported.setViewportSize({ width: 320, height: 844 });
    await dismiss(imported, '#draft-dismiss', '#draft-banner');
    await imported.reload();
    await ready(imported);
    await imported.bringToFront();
    await imported.tap('#draft-dismiss');
    assert.equal(await focus(imported), 'example');
    await upgrade(imported);
    await dismiss(imported, '#update-skip', '#update-banner');
    assert.deepEqual(errors, []);
    console.log(name, 'ok 16-18 keyboard dismissal, skip and narrow-screen focus');
  } finally { await context.close(); }
}
try {
  for (const type of [chromium, webkit, firefox]) if (!engine || type.name() === engine) await run(type);
} finally { server.close(); }
