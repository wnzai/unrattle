// NODE_PATH=<playwright install>/node_modules node navigation.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { SUGGESTIONS, TEXT } from '../messages.js';

const { chromium, webkit, firefox } = createRequire(import.meta.url)('playwright');
const home = process.argv[2];
const url = new URL('playground/', home).href;
const total = Object.keys(SUGGESTIONS).find(key => key.startsWith('Remove `{0}` and cover'));
for (const engine of [chromium, webkit, firefox]) {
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
    await page.goto(home + '?lang=de');
    await page.evaluate(() => {
      Object.defineProperty(navigator, 'clipboard', { configurable: true, value: {
        writeText: async text => {
          if (text !== document.getElementById('try-cmd').textContent) throw new Error('Denied');
        },
      } });
    });
    for (const [id, message] of [['try-cmd', TEXT.de.copied], ['install-cmd', TEXT.de.copyError]]) {
      const command = page.locator('#' + id);
      assert.equal(await command.evaluate(el => el.tabIndex), 0);
      const button = page.locator(`[data-copy="${id}"]`);
      const width = (await button.boundingBox()).width;
      await button.press('Enter');
      await page.waitForFunction(text => document.querySelector('#copy-status[role=status]').textContent === text, message);
      assert.equal((await button.boundingBox()).width, width);
      assert.equal(await button.textContent(), TEXT.de.copy);
    }

    const race = async (first, second, status, expected) => {
      await page.evaluate(() => {
        let calls = 0;
        Object.defineProperty(navigator, 'clipboard', { configurable: true, value: {
          writeText: () => ++calls === 1
            ? new Promise((_, reject) => { window.rejectOld = reject; })
            : Promise.resolve(),
        } });
      });
      await page.press(first, 'Enter');
      await page.press(second, 'Enter');
      assert.equal(await page.textContent(status), expected);
      await page.evaluate(() => window.rejectOld(new Error('Late rejection')));
      await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => resolve())));
      assert.equal(await page.textContent(status), expected);
      assert.ok(await page.locator(second).evaluate(el => el.classList.contains('copied') && !el.classList.contains('copy-error')));
    };
    const install = '[data-copy="install-cmd"]';
    await race(install, install, '#copy-status', TEXT.de.copied);
    await race('[data-copy="try-cmd"]', install, '#copy-status', TEXT.de.copied);

    // With motion enabled a separate horizontal reveal can cancel vertical centering.
    await page.setViewportSize({ width: 1024, height: 768 });
    await page.goto(url + '?lang=de&example=rejected/contract');
    await ready();
    const source = (await page.inputValue('#input')).replace('#[total]',
      '// 雪\n'.repeat(100) + ' '.repeat(140) + '#[total]') + '\n// tail'.repeat(120);
    await page.fill('#input', source);
    for (const mobile of [false, true]) {
      if (mobile) {
        await page.setViewportSize({ width: 320, height: 568 });
        await page.press('#tab-source', 'Enter');
        await page.locator('.editor').evaluate(el => el.scrollTo({ left: 0, top: 0, behavior: 'instant' }));
        await page.press('#tab-rust', 'Enter');
      }
      const item = page.locator('#problems li[data-code=UR2002][data-line="103"][data-col="141"]');
      if (mobile) await item.press('Enter');
      else await item.locator('.entry-jump').tap();
      await page.waitForFunction(() => {
        const editor = document.querySelector('.editor').getBoundingClientRect();
        const col = document.querySelector('#highlight .jump-target .col-target')?.getBoundingClientRect();
        return col && col.left >= editor.left && col.right <= editor.right &&
          col.top >= 0 && col.bottom <= innerHeight &&
          Math.abs(col.y + col.height / 2 - editor.y - editor.height / 2) < 3;
      });
      assert.equal(await page.locator('#input').evaluate(el => el.selectionStart), source.indexOf('#[total]'));
      if (mobile) {
        await race('#sjb-copy-fix', '#sjb-copy-fix', '#toast', TEXT.de.copiedFix);
        await page.selectOption('#lang', 'fr');
        assert.equal(await page.textContent('#toast'), '');
        await page.evaluate(() => {
          navigator.clipboard.writeText = () => new Promise(resolve => { window.finishOld = resolve; });
        });
        await page.press('#sjb-copy-fix', 'Enter');
        await page.selectOption('#lang', 'de');
        await page.evaluate(() => window.finishOld());
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => resolve())));
        assert.equal(await page.textContent('#toast'), '');
        assert.equal(await page.textContent('#sjb-copy-fix'), TEXT.de.copyFix);
      }
      if (mobile) await page.tap('#sjb-dismiss');
      else await page.press('#sjb-dismiss', 'Enter');
      assert.ok(await item.evaluate(el => el === document.activeElement && !el.hasAttribute('aria-current') &&
        el.getBoundingClientRect().bottom > 0 && el.getBoundingClientRect().top < innerHeight));
    }
    // A diagnostic may disappear while the source pane is open.
    await page.press('#problems li[data-code=UR2002]', 'Enter');
    await page.locator('#problems li.selected').evaluate(el => el.remove());
    await page.press('#sjb-dismiss', 'Enter');
    assert.ok(await page.locator('#input:focus').isVisible());
    assert.deepEqual(errors, []);
    console.log(engine.name(), 'same-tab draft, explicit links, private storage, language recovery, copy feedback and long diagnostic jumps ok');
  } finally {
    await browser.close();
  }
}
