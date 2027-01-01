// NODE_PATH=<playwright install>/node_modules node recovery.pw.mjs <staged-site>
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const { chromium } = createRequire(import.meta.url)('playwright');
const root = process.argv[2];
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css',
  '.wasm': 'application/wasm', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon', '.webmanifest': 'application/manifest+json', '.zip': 'application/zip' };
let truncate = false;
let failures = 0;
const server = createServer(async (req, res) => {
  const url = new URL(req.url, 'http://localhost');
  const path = url.pathname.endsWith('/') ? url.pathname + 'index.html' : url.pathname;
  let bytes;
  try { bytes = readFileSync(join(root, path)); }
  catch { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'Content-Type': types[extname(path)] || 'application/octet-stream', 'Cache-Control': 'no-store' });
  // Break both the page loader and the worker's independent shell fetch.
  if (truncate && path.endsWith('.wasm') && !url.searchParams.has('retry')) {
    failures++;
    for (let i = 0; i < 6; i++) {
      await delay(25);
      res.write(bytes.subarray(i * 32768, (i + 1) * 32768));
    }
    res.end();
  } else res.end(bytes);
});
const browser = await chromium.launch();
const errors = [];
try {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const url = 'http://127.0.0.1:' + server.address().port + '/playground/?lang=en&example=word_frequency';
  async function open(width, colorScheme, serviceWorkers = 'allow', start = url) {
    const page = await browser.newPage({ viewport: { width, height: 844 }, colorScheme, serviceWorkers });
    page.setDefaultTimeout(7000);
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', msg => { if (msg.type() === 'error') errors.push(msg.text()); });
    if (serviceWorkers === 'allow') await page.addInitScript(() => {
      const sw = navigator.serviceWorker;
      if (!sw) return;
      const register = sw.register.bind(sw);
      window.registrations = 0;
      sw.register = (...args) => {
        window.registrations++;
        return register(...args);
      };
    });
    await page.goto(start);
    return page;
  }
  const shared = 'fn main() {}\n';
  const payload = { v: 1, m: 'strict', f: { 'main.rt': shared }, c: 'main.rt' };
  const share = url + '#code=' + Buffer.from(JSON.stringify(payload)).toString('base64url');
  for (const route of ['back', 'full', 'forward', 'offline']) {
    const page = await open(1440, 'light', 'block', new URL('/', url).href);
    await page.goto(share);
    await page.waitForSelector('#version:not(:empty)');
    if (route === 'full') {
      await page.evaluate(() => {
        for (let i = 0; i < 55; i++) history.pushState(null, '', location.href);
      });
      assert.equal(await page.evaluate(() => history.length), 50);
    }
    const edited = '// old draft\n' + shared;
    await page.fill('#input', edited);
    await page.click('[data-i18n=checked]');
    if (route === 'offline') {
      await page.context().setOffline(true);
      await assert.rejects(page.reload(), /ERR_INTERNET_DISCONNECTED/);
      await page.waitForFunction(() => location.protocol === 'chrome-error:');
      await page.context().setOffline(false);
      await page.reload();
    } else {
      if (route === 'back') await page.goBack();
      else await page.goto('about:blank');
      await page.goto(share);
    }
    await page.waitForSelector('#version:not(:empty)');
    assert.equal(await page.inputValue('#input'), route === 'offline' ? edited : shared, route);
    assert.equal(await page.isChecked('[name=mode][value=checked]'), route === 'offline');
    if (route !== 'offline') assert.equal(page.url(), share);
    assert.equal(await page.evaluate(() => sessionStorage.getItem('unrattle-tab-reload')), null);
    await page.close();
    console.log('share', route, 'ok');
  }

  // Hash-only navigation reuses the existing document and its session storage.
  const second = '// share B\nfn main() {}\n';
  const linkB = url + '#code=' + Buffer.from(JSON.stringify({
    ...payload, f: { 'main.rt': second },
  })).toString('base64url');
  for (const method of ['replace', 'goto']) for (const offline of [false, true]) {
    const page = await open(1440, 'light', 'block', share);
    await page.waitForSelector('#version:not(:empty)');
    await page.fill('#input', '// edited A\n' + shared);
    await page.click('[data-i18n=checked]');
    assert.ok(await page.evaluate(() => sessionStorage.getItem('unrattle-tab-draft')?.includes('edited A')));
    if (method === 'replace') await page.evaluate(link => location.replace(link), linkB);
    else await page.goto(linkB);
    await page.waitForFunction(text => document.querySelector('#input').value === text, second);
    const checkB = async () => {
      assert.equal(await page.inputValue('#input'), second);
      assert.equal(page.url(), linkB);
      assert.ok(await page.isChecked('[name=mode][value=strict]'));
      assert.ok(await page.isHidden('#draft-banner'));
      assert.equal(await page.evaluate(() => sessionStorage.getItem('unrattle-tab-draft')), null);
    };
    await checkB();
    // A stale dirty flag would silently write another snapshot on mode change.
    await page.click('[data-i18n=checked]');
    await page.click('[data-i18n=strict]');
    await checkB();
    if (offline) {
      await page.context().setOffline(true);
      await assert.rejects(page.reload(), /ERR_INTERNET_DISCONNECTED/);
      await page.waitForFunction(() => location.protocol === 'chrome-error:');
      await page.context().setOffline(false);
    }
    await page.reload();
    await page.waitForSelector('#version:not(:empty)');
    await checkB();
    await page.close();
    console.log('hash-only share', method, offline ? 'offline' : 'online', 'ok');
  }

  // A malformed fragment must not discard an edit in the current document.
  {
    const page = await open(1440, 'light', 'block', share);
    await page.waitForSelector('#version:not(:empty)');
    const edited = '// keep this edit\n' + shared;
    await page.fill('#input', edited);
    await page.evaluate(() => new Promise(resolve => {
      addEventListener('hashchange', () => resolve(), { once: true });
      location.hash = '#code=bad';
    }));
    assert.equal(await page.inputValue('#input'), edited);
    await page.reload();
    await page.waitForSelector('#version:not(:empty)');
    assert.equal(await page.inputValue('#input'), edited);
    await page.close();
  }

  for (const width of [390, 320, 1440, 1024]) {
    for (const theme of ['light', 'dark']) {
      const page = await open(width, theme, 'block');
      await page.waitForSelector('#version:not(:empty)');
      const mobile = width < 860;
      const source = await page.inputValue('#input');
      const frame = () => page.evaluate(() => new Promise(requestAnimationFrame));
      for (let i = 0; i < 20; i++) {
        const edit = ['backspace', 'undo', 'replace', 'newline', 'remove'][i % 5];
        await page.evaluate(() => document.querySelector('#tab-report').click());
        const link = page.locator('.report-jump').first();
        const label = await link.textContent();
        if (!mobile && edit === 'backspace') {
          await link.click();
          const offset = await page.locator('#input').evaluate(el => el.selectionStart);
          await page.keyboard.type('abc');
          assert.equal(await page.inputValue('#input'), source.slice(0, offset) + 'abc' + source.slice(offset));
          assert.equal(await page.locator('#input').evaluate(el => el.selectionStart), offset + 3);
          await page.keyboard.press('Backspace');
          await page.keyboard.press('Backspace');
        } else {
          await link.evaluate((link, { mobile, edit }) => {
            link.click();
            const input = document.querySelector('#input');
            if (mobile) input.focus();
            if (document.activeElement !== input) throw new Error('jump missed editor');
            if (edit === 'newline') input.setSelectionRange(0, 0);
            if (edit === 'remove') input.select();
            const text = { newline: '\n', remove: 'fn main() {}', backspace: 'x' }[edit] ?? 'ab测试❄';
            if (!document.execCommand('insertText', false, text)) throw new Error('insert failed');
          }, { mobile, edit });
        }
        // Let a transient result render on alternating rounds. In either
        // ordering the editor must keep focus without help from the test.
        if (i % 2) {
          await frame();
          assert.equal(await page.evaluate(() => document.activeElement.id), 'input');
        }
        if (edit === 'backspace') await page.keyboard.press('Backspace');
        if (edit === 'undo') await page.evaluate(() => document.execCommand('undo'));
        if (edit === 'replace') await page.fill('#input', source);
        await page.keyboard.press('Escape');
        await frame();
        await frame();
        const active = await page.evaluate(() => {
          const el = document.activeElement;
          return el.matches('.report-jump[aria-current=true]') ? el.textContent : el.id;
        });
        const expected = edit === 'remove' ? 'input' : edit === 'newline' ? 'src/main.rt:5:1' : label;
        assert.equal(active, expected, `${width} ${theme} ${edit} jump ${i}`);
        if (edit === 'remove' || edit === 'newline') {
          await page.evaluate(source => {
            const input = document.querySelector('#input');
            input.value = source;
            input.dispatchEvent(new Event('input', { bubbles: true }));
          }, source);
          await frame();
        }
        assert.equal(await page.inputValue('#input'), source);
      }
      console.log(width, theme, '20/20');
      await page.close();
    }
  }
  // Also cover browsers where no worker can install. Chromium reloads
  // through its error document as a fresh navigation after reconnecting.
  for (const repair of [true, false, true, false, true, false]) {
    failures = 0;
    truncate = true;
    const page = await open(1440, 'light', repair ? 'allow' : 'block');
    await page.waitForSelector('#retry');
    const expected = repair ? 2 : 1;
    for (let n = 0; failures < expected && n < 100; n++) await delay(50);
    assert.ok(failures >= expected, 'expected truncated WASM downloads');
    truncate = false;
    await page.evaluate(() => {
      for (let i = 0; i < 8; i++) window.dispatchEvent(new Event('online'));
      document.querySelector('#retry').click();
    });
    await page.waitForSelector('#version:not(:empty)');
    if (repair) assert.equal(await page.evaluate(() => window.registrations), 2, 'initial install + one repair');
    await page.selectOption('#lang', 'zh-CN');
    await page.click('[data-i18n=checked]');
    const draft = await page.inputValue('#input') + '// 雪🐟e\u0301  \t\n';
    await page.fill('#input', draft);
    await page.context().setOffline(true);
    if (repair) {
      await page.reload();
    } else {
      await assert.rejects(page.reload(), /ERR_INTERNET_DISCONNECTED/);
      await page.waitForFunction(() => location.protocol === 'chrome-error:');
      await page.context().setOffline(false);
      await page.reload();
    }
    await page.waitForSelector('#version:not(:empty)');
    assert.equal(await page.evaluate(() => !!navigator.serviceWorker.controller), repair);
    assert.equal(await page.inputValue('#lang'), 'zh-CN');
    assert.equal(await page.inputValue('#input'), draft);
    assert.ok(await page.isChecked('[name=mode][value=checked]'));
    await page.reload();
    await page.waitForSelector('#status.ok');
    assert.equal(await page.inputValue('#input'), draft);
    assert.ok(await page.isChecked('[name=mode][value=checked]'));
    console.log(repair ? 'offline shell repaired' : 'reconnected after error page', 'draft intact');
    await page.close();
  }
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
  server.close();
}
