// NODE_PATH=<node_modules> node site/playground/tests/resilience.pw.mjs <site-root-or-playground-url> [chromium|firefox|webkit]
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { TEXT, FIRST } from '../messages.js';

const { chromium, firefox, webkit } = createRequire(import.meta.url)('playwright');
const engine = process.argv[3] || 'chromium';
const browserType = { chromium, firefox, webkit }[engine];
assert.ok([chromium, firefox, webkit].includes(browserType), `Unsupported engine: ${engine}`);
const base = new URL(process.argv[2]);
base.search = base.hash = '';
base.pathname = base.pathname.replace(/(?:\/playground(?:\/index\.html)?|\/index\.html)?\/?$/, '/');
const playground = new URL('playground/?lang=en', base).href;
const draft = '#![dialect(Rust)]\nfn main() { println!("RESILIENCE_DRAFT"); }\n';
const browser = await browserType.launch();

async function contrast(page, selectors) {
  const values = await page.evaluate((selectors) => {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    const rgba = (color) => {
      ctx.clearRect(0, 0, 1, 1);
      ctx.fillStyle = color;
      ctx.fillRect(0, 0, 1, 1);
      return Array.from(ctx.getImageData(0, 0, 1, 1).data);
    };
    const blend = (above, below) => below.map((v, i) => (v * (255 - above[3]) + above[i] * above[3]) / 255);
    const luminance = (rgb) => rgb.reduce((sum, value, i) => {
      const c = value / 255;
      return sum + [0.2126, 0.7152, 0.0722][i] * (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    }, 0);
    return selectors.flatMap((selector) => [...document.querySelectorAll(selector)].filter(
      (el) => el.getClientRects().length && !el.disabled,
    ).map((el) => {
      const layers = [];
      for (let node = el; node; node = node.parentElement) {
        layers.unshift(rgba(getComputedStyle(node).backgroundColor));
      }
      const bg = layers.reduce((prev, layer) => blend(layer, prev), [255, 255, 255]);
      const fg = blend(rgba(getComputedStyle(el).color), bg);
      const levels = [luminance(bg), luminance(fg)].sort((a, b) => a - b);
      return [selector, (levels[1] + 0.05) / (levels[0] + 0.05)];
    }));
  }, selectors);
  assert.ok(values.length);
  for (const [selector, ratio] of values) {
    assert.ok(ratio >= 4.5, `${selector}: contrast ${ratio.toFixed(2)}`);
  }
}

async function noOverflow(page, desc) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  assert.ok(overflow <= 0, `${desc}: ${overflow}px horizontal overflow`);
}

try {
  const context = await browser.newContext({ serviceWorkers: 'block', reducedMotion: 'reduce', viewport: { width: 390, height: 900 } });
  const page = await context.newPage();
  const home = await context.newPage();

  // A stalled first request, an HTTP failure on retry, and recovery on the third fetch.
  const wasmRoute = '**/unrattle_wasm_bg.*wasm*'; // plain or content-hashed
  let fetches = 0;
  let unblockInitialWasm;
  const initialWasm = new Promise((resolve) => { unblockInitialWasm = resolve; });
  await page.route(wasmRoute, async (route) => {
    fetches++;
    if (fetches === 1) {
      await initialWasm;
      await route.abort().catch(() => {});
    } else if (fetches === 2) {
      await route.fulfill({ status: 503, body: 'Unavailable' });
    } else {
      await route.continue();
    }
  });
  await page.clock.install();
  const wasmStarted = page.waitForRequest(wasmRoute);
  const response = await page.goto(playground, { waitUntil: 'domcontentloaded' });
  assert.ok(response.ok(), `Playground ${playground} returned HTTP ${response.status()}`);
  await wasmStarted;
  await page.locator('#tab-source').click();
  await page.locator('#input').fill(draft);
  await page.clock.fastForward(8_000);
  await page.waitForFunction((message) => document.querySelector('#status').textContent === message, TEXT.en.wasmSlow);
  assert.equal(await page.locator('#retry').isEnabled(), true);
  await page.clock.fastForward(12_000);
  await page.waitForFunction((message) => document.querySelector('#status').textContent === message, TEXT.en.wasmTimeout);
  unblockInitialWasm();
  await page.locator('#retry').click();
  await page.waitForFunction((message) => document.querySelector('#status').textContent === message, FIRST.en.failed);
  assert.equal(await page.locator('#input').inputValue(), draft);
  assert.equal(await page.locator('#download').isDisabled(), true);

  // The CI offline bundle includes the Playground shell and language.js only.
  const homeResponse = await home.goto(new URL('index.html?lang=en', base).href);
  const hasHome = homeResponse.ok();
  if (hasHome) {
    await home.waitForSelector('#lang option[value="en"]', { state: 'attached' });
  } else {
    assert.equal(homeResponse.status(), 404, 'Expected a homepage or the Playground-only CI artifact');
    console.log('skip - homepage absent from the Playground-only artifact');
  }
  const pages = hasHome ? [page, home] : [page];
  for (const theme of ['light', 'dark']) {
    await Promise.all(pages.map((p) => p.emulateMedia({ colorScheme: theme })));
    for (const width of [1440, 1024, 390, 320]) {
      await Promise.all(pages.map((p) => p.setViewportSize({ width, height: 900 })));
      for (const lang of Object.keys(TEXT)) {
        await Promise.all(pages.map((p) => p.locator('#lang').selectOption(lang)));
        assert.equal(await page.locator('#status').textContent(), FIRST[lang].failed);
        for (const p of pages) {
          await noOverflow(p, `${p === home ? 'Home' : 'Playground'} ${theme} ${width}px ${lang}`);
        }
        if (hasHome) await contrast(home, ['h1', '.btn.primary', 'footer a']);
        await contrast(page, ['#status', '#retry', '#recovery a', '#copy-source']);
      }
    }
  }
  await page.locator('#lang').selectOption('en');
  await page.locator('#retry').click();
  await page.waitForSelector('#status.ok');
  assert.equal(await page.locator('#input').inputValue(), draft);
  await page.locator('#tab-rust').click();
  assert.match(await page.locator('#out').textContent(), /RESILIENCE_DRAFT/);
  assert.equal(await page.locator('#download').isEnabled(), true);
  console.log('ok - WASM slow, timeout, HTTP failure and retry preserve edits');
  console.log(`ok - ${engine}: ${hasHome ? 'Home and Playground' : 'Playground'} 4 widths × 2 themes × 8 languages, no page overflow and selected text contrast ≥ 4.5`);

  const tree = 'https://api.github.com/repos/example/project/git/trees/main%3Anested?recursive=1';
  const raw = 'https://raw.githubusercontent.com/example/project/main/nested/src/main.rt';
  const imported = '#![dialect(Rust)]\nfn main() { println!("IMPORTED"); }\n';
  const headers = { 'Access-Control-Allow-Origin': '*' };
  let requests = 0;
  await page.route(tree, async (route) => {
    requests++;
    if (requests === 2) {
      await route.fulfill({ status: 429, headers, body: 'Rate limited' });
    } else {
      await route.fulfill({ headers, json: { tree: [
        { path: 'src/main.rt', type: 'blob', mode: '100644', size: Buffer.byteLength(imported) },
      ] } });
    }
  });
  let unblockRaw;
  const pendingRaw = new Promise((resolve) => { unblockRaw = resolve; });
  await page.route(raw, async (route) => {
    if (requests === 1) await pendingRaw;
    await route.fulfill({ headers, body: imported }).catch(() => {});
  });
  await page.locator('#import-tools summary').click();
  await page.locator('#url').fill('https://github.com/example/project/tree/main/nested');
  const rawStarted = page.waitForRequest(raw);
  await page.locator('#imports [type=submit]').click();
  await rawStarted;
  await page.clock.fastForward(8_000);
  await page.waitForSelector('#import-slow');
  await noOverflow(page, 'GitHub import at 320px');
  await contrast(page, ['#import-slow', '#cancel']);
  const aborted = page.waitForEvent('requestfailed', { predicate: (request) => request.url() === raw });
  await page.locator('#cancel').click();
  await aborted;
  unblockRaw();
  assert.equal(await page.locator('#input').inputValue(), draft);

  await page.locator('#imports [type=submit]').click();
  await page.waitForSelector('#import-retry');
  assert.match(await page.locator('#status').textContent(), /429/);
  assert.equal(await page.locator('#input').inputValue(), draft);
  await contrast(page, ['#status', '#import-retry']);
  await page.locator('#import-retry').click();
  await page.waitForFunction(() => document.querySelector('#input').value.includes('IMPORTED'));
  await page.locator('#example').selectOption('samples/structs_traits');
  assert.equal(await page.locator('#input').inputValue(), draft);
  console.log('ok - GitHub subdirectory cancellation aborts the request and retry preserves the prior draft');
  await context.close();

  // QA run 43, item 2: an edited imported .rt stays on its own "Imported draft"
  // entry. Switching to a built-in example and then to the built-in
  // word_frequency shows that example's pristine source; choosing the imported
  // entry again restores the edit, and it survives a reload.
  {
    const ctx = await browser.newContext({ serviceWorkers: 'block', viewport: { width: 390, height: 900 } });
    const p = await ctx.newPage();
    await p.goto(playground);
    await p.waitForSelector('#status.ok');
    await p.locator('#single').setInputFiles({ name: 'main.rt', mimeType: 'text/plain', buffer: Buffer.from('#![dialect(Rust)]\nfn main() { println!("QA_IMPORTED_ORIGINAL"); }\n') });
    await p.waitForFunction(() => document.querySelector('#example').value === '' && document.querySelector('#out').textContent.includes('QA_IMPORTED_ORIGINAL'));
    await p.evaluate(() => { const a = document.querySelector('#input'); a.value = a.value.replace('QA_IMPORTED_ORIGINAL', 'QA_IMPORTED_EDITED'); a.dispatchEvent(new Event('input')); });
    await p.waitForFunction(() => document.querySelector('#out').textContent.includes('QA_IMPORTED_EDITED'));
    await p.locator('#example').selectOption('samples/structs_traits');
    await p.waitForFunction(() => document.querySelector('#example').value === 'samples/structs_traits' && document.querySelector('#status.ok'));
    await p.locator('#example').selectOption('upstream/word_frequency');
    await p.waitForFunction(() => document.querySelector('#example').value === 'upstream/word_frequency' && document.querySelector('#status.ok'));
    assert.ok(!(await p.locator('#input').inputValue()).includes('QA_IMPORTED'), 'built-in word_frequency shows its own source');
    assert.match(await p.locator('#example option[value=""]').textContent(), /main\.rt/);
    await p.reload();
    await p.waitForSelector('#status.ok');
    await p.locator('#example').selectOption('');
    await p.waitForFunction(() => document.querySelector('#input').value.includes('QA_IMPORTED_EDITED') && document.querySelector('#out').textContent.includes('QA_IMPORTED_EDITED'));
    console.log('ok - edited import survives switching to built-in examples and word_frequency, and a reload, on its Imported draft entry');
    await ctx.close();
  }

  // QA run 43, item 3a: a WASM download that breaks mid-transfer can still end
  // as a complete 200 with a short body. With the Service Worker enabled, that
  // truncated module must not be installed into the offline cache, otherwise
  // "Retry conversion" is answered from the cache and can never recover.
  if (engine === 'chromium') {
    const ctx = await browser.newContext({ viewport: { width: 390, height: 900 } });
    let truncate = true;
    // context.route also sees Service Worker fetches in Chromium.
    await ctx.route(/unrattle_wasm_bg(?:\.[0-9a-f]{12})?\.wasm/, async (route) => {
      if (!truncate) return route.continue();
      const response = await route.fetch();
      const body = await response.body();
      await route.fulfill({ response, body: body.subarray(0, body.length >> 1) });
    });
    const p = await ctx.newPage();
    await p.goto(playground);
    await p.waitForFunction((message) => document.querySelector('#status.bad')?.textContent === message && !document.querySelector('#recovery').hidden, FIRST.en.failed);
    // Wait until the Service Worker install attempt has settled. register()
    // returns the in-flight registration; its worker ends as 'redundant' when
    // install rejects the truncated module (which also deletes its cache), or
    // 'activated' if it was wrongly accepted (caught by the cache check below).
    const swState = await p.evaluate(async () => {
      const reg = await navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' });
      const worker = reg.installing || reg.waiting || reg.active;
      if (!worker) return 'none';
      while (!['activated', 'redundant'].includes(worker.state)) {
        await new Promise((resolve) => worker.addEventListener('statechange', resolve, { once: true }));
      }
      return worker.state;
    });
    assert.equal(swState, 'redundant', 'Service Worker refuses to install a truncated WASM');
    assert.equal(await p.evaluate(async () => {
      for (const key of await caches.keys()) {
        for (const request of await (await caches.open(key)).keys()) {
          if (/\.wasm$/.test(new URL(request.url).pathname)) {
            const bytes = await (await caches.match(request)).arrayBuffer();
            if (!WebAssembly.validate(bytes)) return request.url;
          }
        }
      }
      return null;
    }), null, 'no truncated WASM in the offline cache');
    await p.locator('#tab-source').click();
    await p.locator('#input').fill(draft);
    truncate = false;
    await p.locator('#retry').click();
    await p.waitForSelector('#status.ok');
    assert.equal(await p.locator('#input').inputValue(), draft);
    assert.equal(await p.locator('#recovery').isHidden(), true);
    console.log('ok - truncated mid-transfer WASM with Service Worker shows Retry, is not cached, and retry recovers with the draft');
    await ctx.close();
  }

  // A successful retry must also repair the next ordinary offline load.
  {
    const ctx = await browser.newContext();
    const p = await ctx.newPage();
    await p.goto(playground);
    await p.waitForSelector('#status.ok');
    await p.evaluate(async () => {
      await navigator.serviceWorker.ready;
      for (const key of await caches.keys()) {
        const cache = await caches.open(key);
        for (const request of await cache.keys()) {
          if (request.url.endsWith('.wasm')) {
            await cache.put(request, new Response(new Uint8Array([0]), {
              headers: { 'Content-Type': 'application/wasm' },
            }));
            return;
          }
        }
      }
      throw new Error('Missing cached WASM');
    });
    await p.reload();
    await p.waitForSelector('#status.bad');
    await p.click('#retry');
    await p.waitForSelector('#status.ok');
    await ctx.setOffline(true);
    await p.reload();
    await p.waitForSelector('#status.ok, #status.bad');
    assert.equal(await p.locator('#status.ok').count(), 1, 'retry repairs cached WASM');
    await ctx.close();
  }

  // QA run 43, item 3b: the network drops while the Playground module itself
  // is downloading. No Playground code runs, so boot.js must still show the
  // localized failure notice and a Retry that recovers without losing the draft.
  {
    const ctx = await browser.newContext({ serviceWorkers: 'block', viewport: { width: 320, height: 900 } });
    const p = await ctx.newPage();
    await p.goto(playground);
    await p.waitForSelector('#status.ok');
    await p.locator('#tab-source').click();
    await p.locator('#input').fill(draft);
    await p.waitForFunction(() => (sessionStorage.getItem('unrattle-tab-draft') || '').includes('RESILIENCE_DRAFT'));
    const moduleUrl = /\/playground\/(?:v\/)?playground(?:\.[0-9a-f]{12})?\.js(?:\?|$)/;
    await p.route(moduleUrl, (route) => route.abort('internetdisconnected'));
    await p.reload();
    await p.waitForFunction((message) => document.querySelector('#status.bad')?.textContent === message && !document.querySelector('#recovery').hidden, FIRST.en.failed);
    assert.equal(await p.locator('#retry').textContent(), FIRST.en.retry);
    await noOverflow(p, 'module load failure at 320px');
    await contrast(p, ['#status', '#retry']);
    await p.unroute(moduleUrl);
    await p.locator('#retry').click();
    await p.waitForSelector('#status.ok');
    assert.equal(await p.locator('#input').inputValue(), draft);
    assert.match(await p.locator('#out').textContent(), /RESILIENCE_DRAFT/);
    console.log('ok - Playground module failing mid-load shows localized Retry, and retry recovers with the draft');
    await ctx.close();
  }
} finally {
  await browser.close();
}
