// NODE_PATH=<playwright install>/node_modules node navigation.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { SUGGESTIONS, TEXT } from '../messages.js';

const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const home = process.argv[2];
const url = new URL('playground/', home).href;
const total = Object.keys(SUGGESTIONS).find(key => key.startsWith('Remove `{0}` and cover'));
for (const engine of [chromium, webkit]) {
  const browser = await engine.launch();
  try {
    const page = await browser.newPage({
      hasTouch: true, colorScheme: 'dark', serviceWorkers: 'block', locale: 'en-US',
      viewport: { width: 1280, height: 800 }, userAgent: 'OrcaQA/run70',
    });
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    const ready = () => page.waitForSelector('#version:not(:empty)');
    await page.goto(url);
    await ready();
    const draft = '// 未导出的草稿\n' + await page.inputValue('#input');
    await page.fill('#input', draft);
    await page.goto(home);
    assert.ok(await page.evaluate(() => sessionStorage.getItem('unrattle-tab-draft')?.includes('未导出的草稿')));
    await page.locator('a[data-text="title"]').press('Enter');
    await ready();
    assert.equal(await page.inputValue('#input'), draft);
    assert.ok(await page.isVisible('#draft-banner'));
    assert.ok(await page.evaluate(async () =>
      !JSON.stringify(localStorage).includes('未导出的草稿') && !(await indexedDB.databases()).length));

    const shared = 'fn main() {}\n';
    const hash = '#code=' + Buffer.from(JSON.stringify({
      v: 1, m: 'strict', f: { 'main.rt': shared }, c: 'main.rt',
    })).toString('base64url');
    await page.goto(url + '?example=word_frequency');
    await ready();
    assert.equal(await page.inputValue('#example'), 'upstream/word_frequency');
    await page.reload();
    await ready();
    assert.equal(await page.inputValue('#example'), 'upstream/word_frequency');
    await page.goto(url);
    await ready();
    assert.equal(await page.inputValue('#input'), draft);
    await page.goto(url + hash);
    await page.waitForFunction(text => document.querySelector('#input').value === text, shared);
    await page.reload();
    await ready();
    assert.equal(await page.inputValue('#input'), shared);
    await page.goto(home);
    await page.goto(url + '?lang=de');
    await ready();
    assert.equal(await page.inputValue('#input'), draft);

    await page.setViewportSize({ width: 320, height: 568 });
    await page.goto(url + '?lang=en&example=rejected/contract');
    await ready();
    const fix = '#problems li[data-code=UR2002] .entry-fix-text';
    const check = async code => {
      await page.waitForSelector(fix, { state: 'attached' });
      assert.equal(await page.inputValue('#lang'), code);
      assert.equal(await page.getAttribute('html', 'lang'), code);
      assert.equal(await page.textContent('#share'), TEXT[code].share);
      assert.equal(await page.textContent(fix), TEXT[code].fixLabel + SUGGESTIONS[total][code].replace('{0}', '#[total]'));
      assert.equal(await page.evaluate(() => localStorage.getItem('unrattle-lang')), code);
    };
    await page.evaluate(() => {
      history.replaceState = () => { throw new DOMException('Throttled', 'SecurityError'); };
    });
    await page.selectOption('#lang', 'de');
    await check('de');
    await page.reload();
    await ready();
    await check('de');
    assert.equal(new URL(page.url()).searchParams.get('lang'), 'de');
    await page.evaluate(() => {
      const menu = document.querySelector('#lang');
      for (let i = 0; i < 110; i++) {
        menu.value = i % 2 ? 'ja' : 'de';
        menu.dispatchEvent(new Event('change'));
      }
    });
    await check('ja');
    await page.waitForFunction(() => new URL(location.href).searchParams.get('lang') === 'ja');
    await page.reload();
    await ready();
    await check('ja');
    assert.deepEqual(errors, []);
    console.log(engine.name(), 'same-tab draft, explicit links, private storage and language recovery ok');
  } finally {
    await browser.close();
  }
}
