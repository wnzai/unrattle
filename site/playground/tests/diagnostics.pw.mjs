// NODE_PATH=<playwright install>/node_modules node site/playground/tests/diagnostics.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { zip } from '../zip.js';
import { SUGGESTIONS, TEXT } from '../messages.js';

const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const url = new URL('playground/?lang=en', process.argv[2] || 'http://127.0.0.1:8770/');
const { AUDIT_DIR: screenshots, AUDIT_PHASE: phase, AUDIT_ENGINE: onlyEngine } = process.env;
const deep = 'nested/'.repeat(20) + 'hidden\u202e.rt';
const escaped = 'nested/'.repeat(20) + 'hidden\\u{202E}.rt';
const main = '#![dialect(Rust)]\nfn main() {}\n';
const separatorPaths = ['nested/a\u2028line.rt', 'nested/b\u2029paragraph.rt'];
const excludedPaths = [...separatorPaths, deep];
const fixture = zip([
  ['demo/src/main.rt', main],
  ...excludedPaths.map(path => ['demo/' + path, 'const VALUE: u8 = 1;\n']),
]);
const symlink = zip([['demo/src/link\u202e.rt', 'main.rt']]);
symlink[new DataView(symlink.buffer).getUint32(symlink.length - 6, true) + 41] = 0xa0;
const collect = [];

for (const [engine, browserType] of Object.entries({ chromium, webkit })) {
  if (onlyEngine && onlyEngine !== engine) continue;
  const browser = await browserType.launch();
  try {
    for (const width of [390, 320]) for (const theme of ['light', 'dark']) {
      const context = await browser.newContext({
        viewport: { width, height: width === 320 ? 568 : 844 }, hasTouch: true,
        colorScheme: theme, reducedMotion: 'reduce', serviceWorkers: 'block',
      });
      const page = await context.newPage();
      page.setDefaultTimeout(5000);
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      page.on('console', msg => {
        if (msg.type() === 'error') errors.push(msg.text());
      });
      page.on('dialog', dialog => dialog.accept());
      await page.addInitScript(() => {
        // WebKit and Chromium expose different headless clipboard permissions.
        Object.defineProperty(navigator, 'clipboard', {
          value: { writeText: async text => { window.copiedText = text; } },
        });
      });
      await page.goto(url.href);
      await page.waitForSelector('#version:not(:empty)');
      const row = { engine, width, theme };
      const check = async (name, fn) => {
        try { row[name] = await fn(); }
        catch (error) { row[name] = false; row[name + 'Error'] = String(error.message).split('\n')[0]; }
      };
      const loadZip = filename => page.setInputFiles('#single', {
        name: filename, mimeType: 'application/zip',
        buffer: Buffer.from(filename === 'symlink.zip' ? symlink : fixture),
      });
      await loadZip('deep.zip');
      await page.waitForFunction(count => document.querySelector('#file').options.length === count, excludedPaths.length + 1);
      const screenshot = async name => {
        if (screenshots && engine === 'chromium' && theme === 'dark') {
          await page.screenshot({ path: join(screenshots, `${phase}-${engine}-${name}-${width}.png`) });
        }
      };
      await check('exclusionShortcut', async () => {
        const shortcut = page.locator('#excluded-report');
        if (!await shortcut.isVisible()) return false;
        await shortcut.tap();
        return await page.locator('#tab-report').getAttribute('aria-pressed') === 'true'
          && await page.locator('#out .excluded-line').first().isVisible();
      });
      await check('exclusionSeparatorsCountAndFocus', async () => {
        const shortcut = page.locator('#excluded-report');
        if (!await shortcut.isVisible()) return false;
        assert.equal(await shortcut.textContent(), `Excluded (${excludedPaths.length})`);
        await shortcut.tap();
        const lines = page.locator('#out .excluded-line');
        assert.equal(await lines.count(), excludedPaths.length);
        const text = await lines.allTextContents();
        assert.doesNotMatch(await page.locator('#out').textContent(), /[\u2028\u2029]/u);
        const expected = ['nested/a\\u{2028}line.rt', 'nested/b\\u{2029}paragraph.rt'];
        assert.ok(expected.every(path => text.some(line => line.startsWith(`    ${path}:`))));
        return await lines.first().evaluate((line, path) =>
          line === document.activeElement && line.textContent.startsWith(`    ${path}:`), expected[0]);
      });
      const click = async selector => {
        if (phase !== 'before') return page.tap(selector);
        try { await page.tap(selector, { timeout: 1200 }); }
        catch { await page.locator(selector).evaluate(el => el.click()); }
      };
      await check('reportTabPointer', async () => {
        await page.tap('#tab-report');
        return await page.locator('#tab-report').getAttribute('aria-pressed') === 'true';
      });
      await click('#tab-report');
      await check('reportEscapesBidi', async () => {
        const report = await page.locator('#out').textContent();
        return report.includes(escaped + ':') && report.includes('[excluded]') && !report.includes('\u202e');
      });
      await check('fileLabelsEscapeBidi', async () =>
        (await page.locator('#file').textContent()).includes(escaped)
        && !(await page.locator('#file').textContent()).includes('\u202e'));
      await check('copyReport', async () => {
        await click('#copy');
        await page.waitForFunction(() => Boolean(window.copiedText));
        return (await page.evaluate(() => window.copiedText)).includes(escaped);
      });
      await check('cargoZip', async () => {
        const saved = page.waitForEvent('download', { timeout: 7000 });
        await click('#download');
        const download = await saved;
        const bytes = await readFile(await download.path());
        return download.suggestedFilename().endsWith('-rs.zip') &&
          bytes.includes(Buffer.from('MIGRATION.md')) && bytes.includes(Buffer.from(escaped)) &&
          !bytes.includes(Buffer.from('hidden\u202e.rt'));
      });
      await check('visibleDownloadFeedback', async () =>
        await page.locator('#download-feedback').isVisible() &&
        (await page.locator('#download-feedback').textContent()).includes('.zip'));
      assert.match(await page.locator('#import-banner-message').textContent(), /deep\.zip/);
      const previousSource = await page.inputValue('#input');
      await loadZip('symlink.zip');
      await page.waitForSelector('#status.bad');
      await check('failedImportKeepsProject', async () =>
        await page.locator('#import-banner').isHidden() &&
        await page.textContent('#import-banner-message') === '' &&
        await page.inputValue('#input') === previousSource &&
        await page.locator('#file option').count() === excludedPaths.length + 1);
      await check('symlinkNamesEntry', async () => {
        const status = await page.locator('#status').textContent();
        return status.includes('src/link') && status.includes('symbolic link') &&
          (await page.locator('#file').inputValue()) === 'src/main.rt';
      });
      await check('symlinkEscapesBidi', async () =>
        (await page.locator('#status').textContent()).includes('link\\u{202E}.rt') &&
        !(await page.locator('#status').textContent()).includes('\u202e'));
      await screenshot('symlink');
      if (width === 390 && theme === 'light') {
        for (const locale of Object.keys(TEXT)) {
          await page.selectOption('#lang', locale);
          await loadZip('deep.zip');
          await page.waitForSelector('#import-banner:not([hidden])');
          assert.match(await page.textContent('#import-banner-message'), /deep\.zip/);
          await loadZip('symlink.zip');
          const expected = TEXT[locale].symlink.replace('{0}', 'demo/src/link\\u{202E}.rt');
          await page.waitForFunction(text => document.querySelector('#status.bad')?.textContent === text, expected);
          assert.ok(await page.isHidden('#import-banner'));
          assert.equal(await page.inputValue('#input'), previousSource);
        }
        await page.selectOption('#lang', 'en');
      }
      await check('importedGeometry', async () => await page.evaluate(() =>
        document.documentElement.scrollWidth === document.documentElement.clientWidth));
      await check('githubSymlink', async () => {
        const tree = 'https://api.github.com/repos/test/linked/git/trees/HEAD?recursive=1';
        let rawRequests = 0;
        await page.route('https://api.github.com/repos/test/linked/git/trees/**', route => {
          assert.equal(route.request().url(), tree);
          return route.fulfill({ json: { tree: [
            { path: 'src/main.rt', type: 'blob', mode: '100644', size: main.length },
            { path: 'src/repo-link\u202e.rt', type: 'blob', mode: '120000', size: 7 },
          ], truncated: false }, headers: { 'access-control-allow-origin': '*' } });
        });
        await page.route('https://raw.githubusercontent.com/test/linked/**', route => {
          rawRequests++;
          return route.fulfill({ body: main, headers: { 'access-control-allow-origin': '*' } });
        });
        if (!await page.locator('#import-tools').evaluate(el => el.open)) await click('#import-tools summary');
        await page.fill('#url', 'https://github.com/test/linked');
        await click('#imports button[type=submit]');
        await page.waitForFunction(() => document.querySelector('#status').textContent.includes('repo-link'), null, { timeout: 2000 });
        const status = await page.locator('#status').textContent();
        return rawRequests === 0 && status.includes('repo-link\\u{202E}.rt') &&
          !status.includes('re-pack the ZIP') && await page.locator('#file').inputValue() === 'src/main.rt';
      });
      if (await page.locator('#import-tools').evaluate(el => el.open)) await click('#import-tools summary');
      await page.selectOption('#example', 'rejected/unsafe_code');
      await click('#tab-source');
      const source = '#![dialect(Rust)]\n#[no_mangle]\nfn main() { /* 🦀 <img src=x onerror=alert(1)> & 雪 */ unsafe { std::ptr::read(&5); } }\nfn bad(x: &pin u8) {}\n';
      await page.fill('#input', source);
      await click('#tab-rust');
      await page.waitForSelector('#problems button.entry-jump', { timeout: 6000 }).catch(() => {});
      assert.equal(await page.locator('#problems img, #highlight img').count(), 0);
      assert.match(await page.textContent('#problems'), /<img src=x onerror=alert\(1\)> & 雪/);
      await screenshot('diagnostics');
      await check('categoryFilterKeepsFocus', async () => {
        const chip = page.locator('#problem-filters button[data-cat=unsafe]');
        if (!await chip.isVisible()) return false;
        const cat = await chip.getAttribute('data-cat');
        await chip.focus();
        await page.keyboard.press('Enter');
        return await chip.getAttribute('aria-pressed') === 'true' &&
          await chip.evaluate(el => el === document.activeElement) &&
          await page.locator(`#problems li:not([data-category="${cat}"])`).count() === 0;
      });
      await check('preciseJump', async () => {
        const jump = page.locator('#problems li[data-line="3"][data-col] button.entry-jump').first();
        if (!await jump.isVisible()) return false;
        const item = jump.locator('..');
        const line = Number(await item.getAttribute('data-line'));
        const col = Number(await item.getAttribute('data-col'));
        const lines = source.split('\n');
        const offset = lines.slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0)
          + [...lines[line - 1]].slice(0, col - 1).join('').length;
        await jump.focus();
        await page.keyboard.press('Enter');
        await page.waitForFunction(offset => document.querySelector('#input').selectionStart === offset, offset, { timeout: 3000 });
        return await page.locator('#tab-source').getAttribute('aria-pressed') === 'true' &&
          await page.locator(`#highlight [data-line="${line}"] [data-col="${col}"]`).first().isVisible();
      });
      await check('jumpFocusVisible', async () => await page.locator('#source-jump-bar').evaluate(bar =>
        bar.contains(document.activeElement) && document.activeElement.matches(':focus-visible')));
      await check('narrowTabs', async () => {
        for (const tab of ['source', 'manifest', 'report', 'rust']) {
          await page.tap('#tab-' + tab);
          if (await page.locator('#' + (tab === 'source' ? 'source' : 'output') + '-pane').isHidden()) return false;
        }
        return true;
      });
      await check('draftReload', async () => {
        await page.reload();
        await page.waitForSelector('#version:not(:empty)');
        return await page.locator('#input').inputValue() === source;
      });
      // Mixed readiness in a three-file project. A source filter must not hide
      // the destination, and the report must retain the exact CLI text.
      await page.selectOption('#example', 'rejected/platform_cfg');
      await page.tap('#tab-source');
      await page.tap('[data-filter=clean]');
      await page.tap('#tab-report');
      assert.match(await page.textContent('#readiness-pct'), /33%/);
      assert.match(await page.textContent('#readiness-compatible'), /1/);
      await page.tap('#readiness-reviews');
      assert.equal(await page.locator('#problems li.review').count(), 2);
      await page.tap('#readiness-blockers');
      assert.deepEqual(await page.locator('#problems .entry-code').allTextContents(), ['UR4012', 'UR4013']);
      const report = await page.textContent('#out');
      assert.ok(report.includes('UR4013 (module) | loc: src/storage.rs:2:5'));
      await page.tap('[data-code=UR4012] .entry-jump');
      const verifyJump = async (file, line, col) => {
        const loc = `${file}:${line}:${col}`;
        await page.waitForSelector(`#highlight .jump-target[data-line="${line}"] .col-target[data-col="${col}"]`);
        assert.equal(await page.inputValue('#file'), file);
        assert.equal(await page.getAttribute('#file-list [aria-current=true]', 'data-file'), file);
        assert.equal(await page.textContent('.sjb-loc'), loc);
        const source = await page.inputValue('#input');
        const offset = source.split('\n').slice(0, line - 1).join('\n').length + col;
        await page.waitForFunction(pos => document.querySelector('#input').selectionStart === pos, offset);
        assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll('.sjb-actions button')]
          .filter(el => {
            const box = el.getBoundingClientRect();
            return box.width < 44 || box.height < 44 || box.right > el.closest('.pane').getBoundingClientRect().right;
          }).map(el => el.id)), []);
      };
      await verifyJump('src/platform.rs', 5, 5);
      await page.tap('#sjb-back');
      assert.equal(await page.getAttribute('#tab-report', 'aria-pressed'), 'true');
      const location = page.locator('.report-jump', { hasText: 'src/storage.rs:2:5' });
      await location.focus();
      await page.keyboard.press('Enter');
      await verifyJump('src/storage.rs', 2, 5);
      assert.ok(await page.locator('.sjb-actions').evaluate(el => el.offsetHeight <= 48));      assert.ok(await page.locator('.editor').evaluate(el => el.clientHeight >= 160));
      await screenshot('cfg');
      const edited = (await page.inputValue('#input')).replace('not(unix, windows)', 'not(unix)');
      await page.fill('#input', edited);
      await page.tap('#tab-report');
      await page.waitForSelector('[data-code=UR4013]', { state: 'detached' });
      await page.tap('[data-code=UR4012] .entry-jump');
      await verifyJump('src/platform.rs', 5, 5);
      await page.reload();
      await page.waitForSelector('#version:not(:empty)');
      assert.equal(await page.inputValue('#file'), 'src/platform.rs');
      await page.tap('#tab-source');
      await page.fill('#input', (await page.inputValue('#input')).replace('cfg(unix)', 'cfg(not(unix))'));
      await page.tap('#tab-rust');
      await page.waitForSelector('#status.ok');
      assert.ok(await page.isDisabled('#readiness-blockers'));
      await page.selectOption('#generated', 'storage.rs');
      assert.ok((await page.textContent('#out')).includes('cfg(not(unix))'));
      row.platformCfg = true;

      // Load the real converter's retained diagnostic through the ZIP importer.
      await page.setInputFiles('#single', {
        name: 'inherited.zip', mimeType: 'application/zip',
        buffer: Buffer.from(zip([
          ['src/lib.rt', '#![dialect(Rust)]\n#[cfg(windows)] pub mod outer;\n'],
          ['src/outer.rt', '// inherited\npub mod 雪;\n'],
          ['src/outer/雪.rt', 'pub mod next;\n'],
          ['src/outer/雪/next.rt', 'pub fn f() {}\n'],
        ])),
      });
      await page.waitForFunction(() => document.querySelector('#file').value === 'src/lib.rt');
      await page.tap('#tab-report');
      const inherited = page.locator('.report-jump', { hasText: 'src/outer.rt:2:9' });
      await inherited.focus();
      await page.keyboard.press('Enter');
      await verifyJump('src/outer.rt', 2, 9);
      assert.equal(await page.textContent('.sjb-code'), 'UR4005');
      assert.match(await page.textContent('.sjb-fix'), /mod\.rt/);
      assert.ok(await page.isVisible('.source-jump-bar.review'));
      await page.keyboard.press('Escape');
      assert.ok(await inherited.evaluate(el => el === document.activeElement));
      await page.tap('#tab-rust');
      await page.selectOption('#generated', 'outer.rs');
      assert.match(await page.textContent('#out'), /pub mod 雪;/);
      row.inheritedCfg = true;

      // Dispatch in one task so neither the jump nor the edit gets a frame
      // before Escape. Check the live link after both callbacks could run.
      await page.tap('#tab-report');
      for (const edit of [false, true]) {
        const restored = await inherited.evaluate(async (link, edit) => {
          link.focus();
          link.click();
          const input = document.querySelector('#input');
          if (edit) {
            input.focus();
            input.value += '// latest edit\n';
            input.dispatchEvent(new Event('input', { bubbles: true }));
          }
          document.activeElement.dispatchEvent(
            new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
          await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
          return document.activeElement.matches('.report-jump[aria-current=true]')
            && document.activeElement.textContent === 'src/outer.rt:2:9';
        }, edit);
        assert.ok(restored, 'report focus survives immediate Escape, edit=' + edit);
      }
      await page.tap('#tab-rust');
      await page.selectOption('#generated', 'outer.rs');
      assert.match(await page.textContent('#out'), /latest edit/);
      row.immediateEscape = true;
      assert.deepEqual(errors, []);
      collect.push(row);
      await context.close();
    }
  } finally {
    await browser.close();
  }
}
// Wide screens show the problem list and the jump bar together. Load a German
// multi-file project with Bazel and module blockers through the ZIP importer.
const mixed = zip([
  ['mixed/BUILD.bazel', 'rattle_library(\n    name = "mixed",\n    deps = ["//third_party/serde"],\n    debug_assertions = False,\n)\n'],
  ['mixed/src/main.rt', '#![dialect(Rust)]\nmod helper;\nmod missing;\nfn main() { helper::f(); }\n'],
  ['mixed/src/helper.rt', 'pub fn f() {}\n'],
]);
for (const [engine, browserType] of Object.entries({ chromium, webkit })) {
  if (onlyEngine && onlyEngine !== engine) continue;
  const browser = await browserType.launch();
  try {
    for (const [width, height] of [[1440, 900], [1024, 768]]) {
      const context = await browser.newContext({ viewport: { width, height }, reducedMotion: 'reduce', serviceWorkers: 'block' });
      const page = await context.newPage();
      page.setDefaultTimeout(5000);
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      page.on('console', msg => {
        if (msg.type() === 'error') errors.push(msg.text());
      });
      await page.goto(new URL('?lang=de', url).href);
      await page.waitForSelector('#version:not(:empty)');
      await page.setInputFiles('#single', { name: 'mixed.zip', mimeType: 'application/zip', buffer: Buffer.from(mixed) });
      await page.waitForSelector('#problems [data-code=UR4001]');
      const row = { engine, width, theme: 'light' };
      // Each blocker keeps a code-specific translation instead of the generic
      // "Manuelle Migration erforderlich" line.
      const generic = TEXT.de.manual;
      const messages = await page.$$eval('#problems li', items => items.map(li =>
        [li.dataset.code, li.querySelector('.entry-msg').textContent]));
      const codes = messages.map(([code]) => code).sort();
      assert.deepEqual(codes, ['UR4001', 'UR5002', 'UR5003'], `${engine} ${width}: blocker codes`);
      row.localizedBlockers = messages.every(([, text]) => text !== generic && text.trim().length > 0);
      row.genericBlockers = messages.filter(([, text]) => text === generic).map(([code]) => code);
      // Enter on a list item opens the jump bar; Escape returns to that item.
      const item = page.locator('#problems li[data-code=UR4001]');
      await item.focus();
      await page.keyboard.press('Enter');
      await page.waitForSelector('.sjb-main:focus');
      assert.equal(await page.textContent('.sjb-loc'), 'src/main.rt:3:5');
      row.jumpBarMessageLocalized = (await page.textContent('.sjb-msg')) !== generic;
      await page.keyboard.press('Escape');
      row.escapeReturnsToItem = await page.evaluate(() => {
        const el = document.activeElement;
        return el.matches('#problems li.selected') && el.dataset.code === 'UR4001';
      });
      // Tab into the jump bar actions, then Escape from a button.
      await page.keyboard.press('Enter');
      await page.waitForSelector('.sjb-main:focus');
      await page.locator('#sjb-copy-fix').focus();
      await page.keyboard.press('Escape');
      row.escapeFromActionReturnsToItem = await page.evaluate(() =>
        document.activeElement.matches('#problems li.selected[data-code=UR4001]'));
      // Escape in the editor itself must not steal the caret.
      await page.locator('#input').focus();
      await page.keyboard.press('Escape');
      row.editorEscapeKeepsCaret = await page.evaluate(() => document.activeElement.id === 'input');
      row.overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth) === 0;
      row.noErrors = errors.length === 0;
      if (screenshots && engine === 'chromium' && width === 1440) {
        await item.focus();
        await page.screenshot({ path: join(screenshots, `${phase}-${engine}-desktop-de-blockers-${width}.png`) });
      }
      collect.push(row);
      await context.close();
    }
  } finally {
    await browser.close();
  }
}
// Switching the interface language translates the fix suggestion in the
// problem list, the jump bar and Copy fix. MIGRATION.md keeps the CLI text.
const totalFix = 'Remove `{0}` and cover its guarantees with `#[test]` unit/property tests or an external verifier (e.g. Kani).';
const englishFix = totalFix.replace('{0}', '#[total]');
for (const [engine, browserType] of Object.entries({ chromium, webkit })) {
  if (onlyEngine && onlyEngine !== engine) continue;
  const browser = await browserType.launch();
  try {
    const context = await browser.newContext({
      viewport: { width: 1280, height: 800 }, hasTouch: engine === 'webkit', reducedMotion: 'reduce', serviceWorkers: 'block',
    });
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('console', msg => {
      if (msg.type() === 'error') errors.push(msg.text());
    });
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'clipboard', { value: { writeText: async text => { window.copiedText = text; } } });
    });
    await page.goto(url.href);
    await page.waitForSelector('#version:not(:empty)');
    await page.selectOption('#example', 'rejected/contract');
    const fixText = '#problems li[data-code=UR2002] .entry-fix-text';
    await page.waitForSelector(fixText);
    const row = { engine, width: 1280, theme: 'suggestions' };
    const label = async () => page.textContent('#problems li[data-code=UR2002] .entry-fix-label');
    row.englishFix = (await page.textContent(fixText)) === (await label()) + englishFix;
    for (const locale of Object.keys(TEXT).filter(code => code !== 'en')) {
      await page.selectOption('#lang', locale);
      await page.waitForFunction(lang => document.documentElement.lang === lang, locale);
      const want = SUGGESTIONS[totalFix][locale].replace('{0}', '#[total]');
      row[`list_${locale}`] = (await page.textContent(fixText)) === TEXT[locale].fixLabel + want;
    }
    await page.selectOption('#lang', 'es');
    const esFix = SUGGESTIONS[totalFix].es.replace('{0}', '#[total]');
    await page.waitForFunction(text => document.querySelector('#problems li[data-code=UR2002] .entry-fix-text')?.textContent.endsWith(text), esFix);
    // WebKit taps the jump button; Chromium opens the jump bar with Enter.
    if (engine === 'webkit') await page.tap('#problems li[data-code=UR2002] .entry-jump');
    else {
      await page.locator('#problems li[data-code=UR2002]').focus();
      await page.keyboard.press('Enter');
    }
    await page.waitForSelector('#source-jump-bar:not([hidden]) .sjb-fix');
    row.jumpBarLoc = (await page.textContent('.sjb-loc')) === 'contract.rt:3:1';
    row.jumpBarFix = (await page.textContent('.sjb-fix')) === TEXT.es.fixLabel + esFix;
    if (engine === 'webkit') await page.tap('#sjb-copy-fix');
    else {
      await page.locator('#sjb-copy-fix').focus();
      await page.keyboard.press('Enter');
    }
    await page.waitForFunction(() => Boolean(window.copiedText));
    row.copyFix = (await page.evaluate(() => window.copiedText)) === esFix;
    if (engine === 'webkit') await page.tap('#tab-report');
    else await page.click('#tab-report');
    await page.waitForFunction(() => document.querySelector('#out')?.textContent.includes('fix:'));
    const report = await page.textContent('#out');
    row.reportKeepsCliText = report.includes(`fix: ${englishFix}`) && !report.includes(esFix);
    row.noErrors = errors.length === 0;
    collect.push(row);
    await context.close();
  } finally {
    await browser.close();
  }
}
console.log(JSON.stringify(collect, null, 2));
assert.ok(collect.length, 'no diagnostics runs');
if (phase !== 'before') {
  for (const row of collect) {
    for (const [name, value] of Object.entries(row)) {
      if (typeof value === 'boolean') assert.ok(value, `${row.engine} ${row.width} ${row.theme}: ${name} ${row[name + 'Error'] || ''}`);
    }
  }
}
