// NODE_PATH=<playwright install>/node_modules node site/playground/tests/diagnostics.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { zip } from '../zip.js';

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
      page.setDefaultTimeout(3500);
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
        if (screenshots && theme === 'dark') {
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
      await loadZip('symlink.zip');
      await page.waitForSelector('#status.bad');
      await check('symlinkNamesEntry', async () => {
        const status = await page.locator('#status').textContent();
        return status.includes('src/link') && status.includes('symbolic link') &&
          (await page.locator('#file').inputValue()) === 'src/main.rt';
      });
      await check('symlinkEscapesBidi', async () =>
        (await page.locator('#status').textContent()).includes('link\\u{202E}.rt') &&
        !(await page.locator('#status').textContent()).includes('\u202e'));
      await screenshot('symlink');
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
      const source = '#![dialect(Rust)]\n#[no_mangle]\nfn main() { /* 🦀 */ unsafe { std::ptr::read(&5); } }\nfn bad(x: &pin u8) {}\n';
      await page.fill('#input', source);
      await click('#tab-rust');
      await page.waitForSelector('#problems button.entry-jump', { timeout: 6000 }).catch(() => {});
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
      collect.push(row);
      await context.close();
    }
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
