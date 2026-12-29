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
} finally {
  await browser.close();
}
