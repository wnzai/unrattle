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
  async function open(width, colorScheme, serviceWorkers = 'allow') {
    const page = await browser.newPage({ viewport: { width, height: 844 }, colorScheme, serviceWorkers });
    page.setDefaultTimeout(7000);
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', msg => { if (msg.type() === 'error') errors.push(msg.text()); });
    await page.goto(url);
    return page;
  }
  for (const width of [390, 320, 1440, 1024]) {
    for (const theme of ['light', 'dark']) {
      const page = await open(width, theme, 'block');
      await page.waitForSelector('#version:not(:empty)');
      const mobile = width < 860;
      const source = await page.inputValue('#input');
      for (let i = 0; i < 20; i++) {
        await page.evaluate(() => document.querySelector('#tab-report').click());
        const label = await page.locator('.report-jump').first().evaluate(link => {
          const text = link.textContent;
          link.click();
          const input = document.querySelector('#input');
          input.focus();
          if (!document.execCommand('insertText', false, 'x')) throw new Error('insert failed');
          return text;
        });
        // Exercise both frame orderings, including a transiently missing diagnostic.
        if (mobile && i % 2) await page.evaluate(() => new Promise(requestAnimationFrame));
        if (mobile) {
          await page.keyboard.press('Backspace');
          await page.keyboard.press('Escape');
        }
        const ok = await page.evaluate(async ({ mobile, label }) => {
          await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
          const active = document.activeElement;
          return mobile ? active.matches('.report-jump[aria-current=true]') && active.textContent === label
            : active.id === 'input';
        }, { mobile, label });
        assert.ok(ok, `${width} ${theme} jump ${i}: lost focus`);
        if (!mobile) {
          assert.notEqual(await page.inputValue('#input'), source);
          await page.keyboard.press('Backspace');
          await page.evaluate(() => new Promise(requestAnimationFrame));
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
    await page.click('#retry');
    await page.waitForSelector('#version:not(:empty)');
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
