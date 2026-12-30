// NODE_PATH=<playwright install>/node_modules node unsafe-import.pw.mjs <playground-url> [chromium|webkit|firefox]
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium, firefox, webkit } = createRequire(import.meta.url)('playwright');
const [baseUrl, engine = 'chromium'] = process.argv.slice(2);
assert.ok(baseUrl, 'usage: unsafe-import.pw.mjs <playground-url> [engine]');
const browserType = { chromium, firefox, webkit }[engine];
assert.ok(browserType, `unsupported engine: ${engine}`);

const browser = await browserType.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
  await page.goto(new URL('playground/?lang=en', baseUrl).href, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('#status.ok', { timeout: 30000 });
  await page.selectOption('#example', 'upstream/word_frequency');
  await page.waitForFunction(() => document.querySelector('#example').value === 'upstream/word_frequency');
  const before = await page.locator('#input').inputValue();
  const zip = await page.evaluate(async () => {
    const url = performance.getEntriesByType('resource').map(e => e.name.split(/[?#]/)[0])
      .find(u => /\/zip(?:\.[0-9a-f]{12})?\.js$/.test(u)) ?? new URL('./zip.js', location.href).href;
    return [...await import(url).then(({ zip }) => zip([['%2E%2e/evil.rt', 'fn main() {}']]))];
  });
  await page.setInputFiles('#single', { name: 'encoded.zip', mimeType: 'application/zip', buffer: Buffer.from(zip) });
  await page.waitForSelector('#status.bad');
  assert.ok((await page.locator('#status').textContent()).trim().length > 0, `${engine}: unsafe ZIP has a message`);
  assert.equal(await page.locator('#example').inputValue(), 'upstream/word_frequency', `${engine}: example survives unsafe ZIP`);
  assert.equal(await page.locator('#input').inputValue(), before, `${engine}: source survives unsafe ZIP`);

  const empty = await page.evaluate(async () => {
    const url = performance.getEntriesByType('resource').map(e => e.name.split(/[?#]/)[0])
      .find(u => /\/zip(?:\.[0-9a-f]{12})?\.js$/.test(u)) ?? new URL('./zip.js', location.href).href;
    return [...await import(url).then(({ zip }) => zip([]))];
  });
  await page.setInputFiles('#single', { name: 'empty.zip', mimeType: 'application/zip', buffer: Buffer.from(empty) });
  await page.waitForSelector('#status.bad');
  assert.ok((await page.locator('#status').textContent()).trim().length > 0, `${engine}: empty ZIP has a message`);
  assert.equal(await page.locator('#example').inputValue(), 'upstream/word_frequency', `${engine}: example survives empty ZIP`);
  assert.equal(await page.locator('#input').inputValue(), before, `${engine}: source survives empty ZIP`);
  console.log(`ok - ${engine}: rejected unsafe and empty ZIPs while preserving draft`);
} finally {
  await browser.close();
}
