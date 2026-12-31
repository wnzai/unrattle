// NODE_PATH=<playwright install>/node_modules node deep-folder.pw.mjs <site-url> <chromium|webkit>
//
// WebKit's folder picker (input[webkitdirectory]) builds its FileList by
// recursing with one open directory per level and silently drops directories
// about 250 levels below the selected folder. The page cannot enumerate what
// was dropped, so a WebKit folder pick must never look like a clean success.
// Drag and drop goes through the Entries API, which reaches every level, so
// deep files are either listed or rejected by the shared 256-segment limit
// (browser paths include the selected folder's name, like a ZIP wrapper).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';

const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const [baseUrl, engine] = process.argv.slice(2);
assert.ok(baseUrl && engine, 'usage: deep-folder.pw.mjs <site-url> <chromium|webkit>');
const browserType = { chromium, webkit }[engine];
assert.ok(browserType, `unsupported engine: ${engine}`);

const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-deep-folder-'));
// src/main.rt plus src/<n x d/>deep.rt. The CLI accepts n = 254 (256 path
// segments from the selected root) and rejects n = 255.
function project(name, levels, mainSource = '#![dialect(Rust)]\nfn main() {}\n') {
  const root = path.join(scratch, name);
  fs.mkdirSync(path.join(root, 'src'), { recursive: true });
  fs.writeFileSync(path.join(root, 'src', 'main.rt'), mainSource);
  const deep = path.join(root, 'src', ...Array(levels).fill('d'));
  fs.mkdirSync(deep, { recursive: true });
  fs.writeFileSync(path.join(deep, 'deep.rt'), 'const X: u8 = 1;\n');
  return root;
}
const deep254 = project('deep_src_254', 254);
const deep200 = project('deep_src_200', 200);
const shallow = project('shallow_src_3', 3);
const deepRelPage = `src/${'d/'.repeat(200)}deep.rt`;
const depthError = /exceeds the maximum folder nesting depth \(256 levels\)/;
const warning = /may leave out files nested about 250 or more folders deep/;

const browser = await browserType.launch();
let failed = false;
try {
  async function fresh() {
    const context = await browser.newContext({ viewport: { width: 1280, height: 820 }, serviceWorkers: 'block' });
    const page = await context.newPage();
    await page.goto(new URL('playground/?lang=en', baseUrl).href, { waitUntil: 'domcontentloaded' });
    await page.waitForSelector('#status.ok', { timeout: 60000 });
    return { context, page };
  }
  async function pickFolder(page, dir) {
    await page.evaluate(() => { window.settled = null; });
    await page.setInputFiles('#directory', dir);
    // open() ends by either loading the files (src/main.rt in #file) or showing an error.
    await page.waitForFunction(() => {
      const s = document.querySelector('#status');
      return document.querySelector('#progress').hidden
        && ([...document.querySelector('#file').options].some(o => o.value === 'src/main.rt') || s.className === 'status bad');
    }, null, { timeout: 30000 });
    return page.evaluate(() => ({
      status: document.querySelector('#status').textContent,
      cls: document.querySelector('#status').className,
    }));
  }
  async function reportText(page) {
    await page.locator('#tab-report').evaluate(el => el.click());
    await page.waitForFunction(() => document.querySelector('#tab-report').getAttribute('aria-pressed') === 'true');
    return page.locator('#out').textContent();
  }

  // 1. Folder picker with a file 254 levels down.
  {
    const { context, page } = await fresh();
    // The page clears the input after reading it, so record the FileList in a
    // capturing listener that runs before the page's own change handler.
    await page.evaluate(() => document.addEventListener('change', e => {
      if (e.target.id === 'directory') window.delivered = [...e.target.files].map(f => f.webkitRelativePath).sort();
    }, true));
    const r = await pickFolder(page, deep254);
    const delivered = await page.evaluate(() => window.delivered);
    const both = [`deep_src_254/src/${'d/'.repeat(254)}deep.rt`, 'deep_src_254/src/main.rt'].sort();
    if (engine === 'chromium' || process.platform !== 'darwin') {
      // Chromium always, and other WebKit ports possibly, deliver every file.
      assert.ok(
        JSON.stringify(delivered) === JSON.stringify(both)
          || (engine === 'webkit' && JSON.stringify(delivered) === JSON.stringify(['deep_src_254/src/main.rt'])),
        `${engine}: unexpected folder picker FileList ${JSON.stringify(delivered)}`,
      );
    } else {
      // macOS WebKit drops the 254-level file before the page sees it.
      assert.deepEqual(delivered, ['deep_src_254/src/main.rt'], 'webkit (macOS): folder picker drops the 254-level file');
    }
    assert.notEqual(r.cls, 'status ok', `${engine}: deep folder pick must not show a clean success: ${r.status}`);
    if (delivered.length === 2) {
      // The 257-segment browser path (folder name + src + 254 x d + deep.rt)
      // is rejected with its path, exactly like a ZIP with a wrapper folder.
      assert.equal(r.cls, 'status bad', `${engine}: ${r.status}`);
      assert.match(r.status, depthError, `${engine}: ${r.status}`);
      assert.ok(r.status.includes(both[0]), `${engine}: error names the deep path`);
    } else {
      assert.equal(r.cls, 'status warn', `${engine}: deep folder pick shows a warning: ${r.status}`);
      assert.match(r.status, warning, `${engine}: status names the omission risk: ${r.status}`);
      assert.match(r.status, /ZIP/);
      assert.match(r.status, /CLI/);
      const report = await reportText(page);
      assert.match(report, warning, `${engine}: MIGRATION.md records the omission risk`);
    }
    await context.close();
  }

  // 2. A shallow folder: WebKit still warns (it cannot tell), Chromium is clean.
  {
    const { context, page } = await fresh();
    const r = await pickFolder(page, shallow);
    const shallowFiles = await page.evaluate(() => [...document.querySelector('#file').options].map(o => o.value).sort());
    assert.deepEqual(shallowFiles, ['src/d/d/d/deep.rt', 'src/main.rt'], `${engine}: shallow file reaches the page`);
    assert.match(r.status, /^Converted\. 2 source file\(s\) convertible/, `${engine}: ${r.status}`);
    if (engine === 'webkit') {
      assert.match(r.cls, /status warn/, `webkit: ${r.status}`);
      assert.match(r.status, warning);
    } else {
      assert.match(r.cls, /status ok/, `chromium: ${r.status}`);
      assert.doesNotMatch(r.status, warning);
    }
    // Switching to a built-in example clears the folder warning.
    await page.selectOption('#example', 'upstream/word_frequency');
    await page.waitForFunction(() => document.querySelector('#status').className === 'status ok');
    assert.doesNotMatch(await page.locator('#status').textContent(), warning, `${engine}: example has no folder warning`);
    await context.close();
  }

  // 3. Drag and drop through the Entries API reaches every level in both engines.
  async function drop(page, dir) {
    if (engine === 'chromium') {
      const cdp = await page.context().newCDPSession(page);
      const data = { items: [], files: [dir], dragOperationsMask: 1 };
      for (const type of ['dragEnter', 'dragOver', 'drop']) await cdp.send('Input.dispatchDragEvent', { type, x: 400, y: 300, data });
      return;
    }
    // WebKit: Playwright's public drop() refuses directories, so hand a
    // directory path to a plain file input through the protocol channel (the
    // public setInputFiles rejects directories on non-webkitdirectory inputs).
    // WebKit exposes that File as a FileSystemDirectoryEntry, the same object a
    // real Finder drop yields, and the page walks it with readEntries.
    await page.evaluate(() => {
      const input = document.createElement('input');
      input.type = 'file';
      input.id = 'drop-source';
      document.body.append(input);
    });
    const handle = await page.$('#drop-source');
    await handle._channel.setInputFiles({ localPaths: [dir] });
    const kind = await page.evaluate(() => {
      const file = document.querySelector('#drop-source').files[0];
      const transfer = new DataTransfer();
      transfer.items.add(file);
      const entry = transfer.items[0].webkitGetAsEntry();
      document.querySelector('#imports').dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, bubbles: true, cancelable: true }));
      document.querySelector('#drop-source').remove();
      return entry?.isDirectory;
    });
    assert.equal(kind, true, 'webkit: dropped item is a directory entry');
  }
  {
    const { context, page } = await fresh();
    await drop(page, deep200);
    await page.waitForFunction(() => [...document.querySelector('#file').options].some(o => o.value === 'src/main.rt'), null, { timeout: 30000 });
    await page.waitForFunction(() => document.querySelector('#file').options.length === 2, null, { timeout: 30000 });
    const status = await page.locator('#status').textContent();
    assert.equal(await page.locator('#status').getAttribute('class'), 'status ok', `${engine}: drop ${status}`);
    assert.match(status, /^Converted\. 2 source file\(s\) convertible/, `${engine}: drop ${status}`);
    assert.doesNotMatch(status, warning, `${engine}: drop is walked, no warning`);
    const droppedFiles = await page.evaluate(() => [...document.querySelector('#file').options].map(o => o.value).sort());
    assert.deepEqual(droppedFiles, [deepRelPage, 'src/main.rt'].sort(), `${engine}: dropped deep file reaches the converter`);
    const report = await reportText(page);
    assert.doesNotMatch(report, warning);
    await context.close();
  }
  {
    // The case WebKit's folder picker drops silently: the Entries API walk
    // reaches it and the depth limit names it.
    const { context, page } = await fresh();
    await drop(page, deep254);
    await page.waitForSelector('#status.bad', { timeout: 30000 });
    const status = await page.locator('#status').textContent();
    assert.match(status, depthError, `${engine}: ${status}`);
    assert.ok(status.includes(`deep_src_254/src/${'d/'.repeat(254)}deep.rt`), `${engine}: drop error names the deep path`);
    await context.close();
  }
  console.log(`ok - ${engine}: deep folder picks never look clean, drops are walked and depth-checked`);
} catch (error) {
  failed = true;
  throw error;
} finally {
  await browser.close();
  fs.rmSync(scratch, { recursive: true, force: true });
  if (failed) process.exitCode = 1;
}
