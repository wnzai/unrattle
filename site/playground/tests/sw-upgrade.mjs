// node sw-upgrade.mjs <chrome> [current site or CI artifact root]
// node sw-upgrade.mjs <chrome> <previous Pages root> <current Pages root>
import { strict as assert } from 'node:assert';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { createServer } from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { launchChrome } from './chrome.mjs';
import { local } from '../import.js';
import { TEXT } from '../messages.js';

const [chrome, input, target] = process.argv.slice(2);
const previous = target ? input : undefined;
const current = target || input;
if (!chrome) throw new Error('Missing Chrome executable');
const root = path.resolve(import.meta.dirname, '../../..');
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-upgrade-'));
const profile = path.join(temp, 'profile');
const downloads = path.join(temp, 'downloads');
const oldSite = path.join(temp, 'old');
const newSite = path.join(temp, 'new');
const stamp = (dir) => execFileSync('python3', [path.join(root, 'scripts/sw-cache.py'),
  path.join(dir, 'playground')], { encoding: 'utf8' }).trim();
const cacheName = (dir) => fs.readFileSync(path.join(dir, 'playground/sw.js'), 'utf8')
  .match(/const cacheName = '([^']+)'/)[1];
// Locate a Playground asset in either the source tree (playground/pkg/x.wasm)
// or a content-hashed Pages artifact (playground/v/x.<hash>.wasm).
const asset = (dir, name, ext) => {
  const hashed = path.join(dir, 'playground/v');
  const hit = fs.existsSync(hashed) && fs.readdirSync(hashed).find((f) => new RegExp(`^${name}\\.[0-9a-f]{12}\\.${ext}$`).test(f));
  if (hit) return 'playground/v/' + hit;
  return ext === 'wasm' || name === 'unrattle_wasm' ? `playground/pkg/${name}.${ext}` : `playground/${name}.${ext}`;
};
let css = 'playground/playground.css';
const color = "getComputedStyle(document.documentElement).getPropertyValue('--cm').trim()";
const ready = "navigator.serviceWorker.controller && document.querySelector('#status.ok')";
const edit = "document.querySelector('#input').value.includes('Upgraded words:') && document.querySelector('#out').textContent.includes('Upgraded words:')";
async function checkPreferences(client, stage) {
  const actual = await client.js(`({
    marker: localStorage.getItem('other-site-key'),
    language: document.documentElement.lang,
    selected: document.querySelector('#lang').value,
    autoCheck: document.querySelector('#update-auto').checked,
    storedLanguage: localStorage.getItem('unrattle-lang'),
    storedAutoCheck: JSON.parse(localStorage.getItem('unrattle-update-prefs') || '{}').autoCheck,
  })`);
  assert.deepEqual(actual, {
    marker: 'keep',
    language: 'zh-CN', selected: 'zh-CN', autoCheck: false,
    storedLanguage: 'zh-CN', storedAutoCheck: false,
  }, `${stage}: language and automatic update preferences: ${JSON.stringify(actual)}`);
}
const data = "localStorage.getItem('other-site-key') === 'keep' && caches.match('/marker').then(r => r.text()).then(s => s === 'keep')";
const types = { '.json': 'application/json', '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.wasm': 'application/wasm' };
let site = oldSite;
let failCss = false;
let failures = 0;
const server = createServer((req, res) => {
  const pathname = new URL(req.url, 'http://localhost').pathname;
  if (failCss && pathname === '/' + css) {
    failures++;
    req.socket.destroy();
    return;
  }
  const file = path.join(site, pathname.endsWith('/') ? pathname + 'index.html' : pathname);
  if (!fs.existsSync(file)) return res.writeHead(404).end();
  res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-cache' });
  res.end(fs.readFileSync(file));
});

async function verifyZip(browser, label, expected) {
  const zip = path.join(downloads, 'word_frequency-rs.zip');
  fs.rmSync(zip, { force: true });
  await browser.js("document.querySelector('#download').click()");
  for (let i = 0; i < 100 && !fs.existsSync(zip); i++) await new Promise(resolve => setTimeout(resolve, 100));
  const dest = path.join(temp, label);
  execFileSync('unzip', ['-q', zip, '-d', dest]);
  const project = path.join(dest, 'word_frequency-rs');
  assert.ok(fs.readFileSync(path.join(project, 'src/main.rs'), 'utf8').includes(expected));
  execFileSync('cargo', ['check', '--offline', '--quiet'], { cwd: project });
  console.log('ok -', label, 'ZIP contains expected source and passes cargo check --offline');
}

let browser;
try {
  fs.mkdirSync(downloads);
  fs.cpSync(current || path.join(root, 'site'), newSite, { recursive: true });
  css = asset(newSite, 'playground', 'css');
  const newCache = stamp(newSite);
  if (current) assert.equal(cacheName(current), newCache, 'Staged worker must match its assets');
  assert.equal(stamp(newSite), newCache, 'stamping is reproducible');
  if (previous) {
    fs.cpSync(previous, oldSite, { recursive: true });
  } else {
    // CI changes only CSS, with no manual cache bump. Also check built-only changes.
    fs.cpSync(newSite, oldSite, { recursive: true });
    const wasmPath = asset(oldSite, 'unrattle_wasm_bg', 'wasm');
    const wasm = path.join(oldSite, wasmPath);
    fs.appendFileSync(wasm, 'changed');
    assert.notEqual(stamp(oldSite), newCache);
    fs.copyFileSync(path.join(newSite, wasmPath), wasm);
    const file = path.join(oldSite, css);
    fs.appendFileSync(file, '\n:root { --cm: #6b6b7b !important; }\n');
    stamp(oldSite);
  }
  const oldCache = cacheName(oldSite);
  assert.notEqual(oldCache, newCache);
  console.log('# upgrade', oldCache, '->', newCache);

  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const url = 'http://127.0.0.1:' + server.address().port + '/playground/?example=word_frequency';
  async function open() {
    browser = await launchChrome(chrome, profile, downloads);
    await browser.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
    await browser.send('Page.navigate', { url });
    await browser.until(ready, 'controlled page with conversion');
    assert.equal(await browser.js('location.origin'), new URL(url).origin);
  }

  await open();
  // A real previous deployment has its own theme, whereas CI synthesizes a distinct CSS marker.
  const oldColor = await browser.js(color);
  if (previous) assert.ok(oldColor, 'Expected the previous deployment to define --cm');
  else assert.equal(oldColor, '#6b6b7b');
  await browser.js(`(async () => {
    const lang = document.querySelector('#lang');
    if (!lang.querySelector('option[value="zh-CN"]')) throw Error('Missing zh-CN language option');
    lang.value = 'zh-CN';
    lang.dispatchEvent(new Event('change'));
    const auto = document.querySelector('#update-auto');
    if (auto.checked) auto.click();
    localStorage.setItem('other-site-key', 'keep');
    await (await caches.open('other-app-cache')).put('/marker', new Response('keep'));
  })()`);
  await checkPreferences(browser, 'initial preference change');
  assert.ok((await browser.js('caches.keys()')).includes(oldCache));
  await browser.close({ preserveProfile: true });
  browser = null;
  await open();
  const { js, until, send } = browser;
  assert.equal(await js(color), oldColor);
  await checkPreferences(browser, 'online profile restart');
  assert.ok(await js(data));
  console.log('ok - online reopen kept the original cache and profile');

  site = newSite;
  failCss = true;
  await js(`(async () => {
    const reg = await navigator.serviceWorker.getRegistration();
    await reg.update().catch(() => {});
  })()`);
  await until('navigator.serviceWorker.getRegistration().then(r => !r.installing)', 'failed installation');
  assert.ok(failures > 0, 'install requested the failing CSS');
  assert.deepEqual((await js('caches.keys()')).sort(), [oldCache, 'other-app-cache'].sort());
  assert.ok(await js('navigator.serviceWorker.getRegistration().then(r => !r.waiting)'));
  const network = offline => send('Network.emulateNetworkConditions', {
    offline, latency: 0, downloadThroughput: -1, uploadThroughput: -1,
  });
  await network(true);
  await js('window.beforeReload = true');
  await send('Page.reload');
  await until('!window.beforeReload && ' + ready, 'offline reload after failed installation');
  assert.equal(await js(color), oldColor);
  await checkPreferences(browser, 'offline fallback');
  console.log('ok - interrupted installation kept the old offline conversion and preferences');

  failCss = false;
  await network(false);
  await js(`(() => {
    window.editing = true;
    document.querySelector('input[value=checked]').click();
    const input = document.querySelector('#input');
    input.value = input.value.replace('Words:', 'Upgraded words:');
    input.dispatchEvent(new Event('input'));
  })()`);
  await until(edit, 'edited conversion');
  await js('navigator.serviceWorker.getRegistration().then(r => r.update())');
  await until("!document.querySelector('#update-banner').hidden && !document.querySelector('#update-refresh').hidden", 'refresh prompt');
  assert.ok(await js('navigator.serviceWorker.getRegistration().then(r => !!r.waiting)'));
  assert.ok(await js("document.querySelector('#update-message').textContent.includes('新版本')"));
  await js('new Promise(resolve => setTimeout(resolve, 300))');
  assert.equal(await js(color), oldColor);
  assert.ok(await js('window.editing && ' + edit));
  console.log('ok - waiting update prompts without interrupting edits');

  await js("document.querySelector('#update-refresh').click()");
  await until('!window.editing && ' + ready, 'explicit refresh');
  assert.equal(await js(color), '#9da3b4');
  assert.ok(await js(edit));
  assert.ok(await js("document.querySelector('input[name=mode]:checked').value === 'checked'"));
  await checkPreferences(browser, 'explicit upgrade');
  assert.ok(await js(data));
  assert.deepEqual((await js('caches.keys()')).sort(), [newCache, 'other-app-cache'].sort());
  console.log('ok - explicit refresh preserved edits, mode, preferences and unrelated data');
  // A subsequent manual browser reload must still keep the restored edits.
  await js('window.afterUpgradeReload = true');
  await send('Page.reload');
  await until('!window.afterUpgradeReload && ' + ready, 'post-upgrade manual reload');
  assert.ok(await js(edit), 'subsequent reload after SW upgrade preserved edits');
  assert.ok(await js("document.querySelector('input[name=mode]:checked').value === 'checked'"));
  console.log('ok - subsequent manual reload after SW upgrade still kept restored edits');
  await verifyZip(browser, 'updated', 'Upgraded words:');

  // Exercise the current client against a subsequent release, including a stale share link.
  const next = path.join(temp, 'next');
  fs.cpSync(newSite, next, { recursive: true });
  fs.appendFileSync(path.join(next, css), '\n/* next release */\n');
  const nextCache = stamp(next);
  await js(`(() => {
    const example = document.querySelector('#example');
    example.value = 'samples/modules';
    example.dispatchEvent(new Event('change'));
    document.querySelector('#share').click();
  })()`);
  assert.ok(await js('location.hash.startsWith("#code=")'));
  site = next;
  await js('navigator.serviceWorker.getRegistration().then(r => r.update())');
  await until("!document.querySelector('#update-refresh').hidden", 'next update');
  const files = await js(`(async () => {
    // examples.js may be content-hashed (v/examples.<hash>.js) in a Pages artifact.
    const examplesUrl = performance.getEntriesByType('resource').map((e) => e.name.split(/[?#]/)[0])
      .find((u) => /\\/examples(?:\\.[0-9a-f]{12})?\\.js$/.test(u)) ?? new URL('./examples.js', location.href).href;
    const { EXAMPLES } = await import(examplesUrl);
    const { files } = EXAMPLES.find(e => e.id === 'samples/modules');
    const current = 'src/main.rt';
    const input = document.querySelector('#input');
    const select = document.querySelector('#file');
    for (const path of ['src/report.rt', current]) {
      select.value = path;
      select.dispatchEvent(new Event('change'));
      input.value += '\\n// 中文编辑 ' + path;
      input.dispatchEvent(new Event('input'));
      files[path] = input.value;
    }
    // The cap covers the complete tab, including the earlier word-frequency edits.
    const size = sessionStorage.getItem('unrattle-tab-draft').length;
    input.value += '字'.repeat(256 * 1024 + 1 - size);
    input.dispatchEvent(new Event('input'));
    files[current] = input.value;
    window.editing = true;
    return files;
  })()`);
  const refresh = "document.querySelector('#update-refresh').click()";
  const paused = "window.editing && !document.querySelector('#update-save').hidden && document.querySelector('#update-message').textContent.includes('保存源码')";
  await js(refresh);
  assert.ok(await js(paused), 'oversized project blocks refresh');
  const sourceZip = path.join(downloads, 'playground-source.zip');
  await js("document.querySelector('#update-save').click()");
  for (let i = 0; i < 100 && !fs.existsSync(sourceZip); i++) await new Promise(resolve => setTimeout(resolve, 100));
  const recovered = await local([['source.zip', new File([fs.readFileSync(sourceZip)], 'source.zip')]]);
  assert.deepEqual({ ...recovered.files }, files);
  console.log('ok - oversized Chinese project stayed open and source ZIP reimports all files');

  await js(`(() => {
    const input = document.querySelector('#input');
    input.value = input.value.slice(0, -1);
    input.dispatchEvent(new Event('input'));
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key === 'unrattle-pending-reload') throw new DOMException('Quota exceeded', 'QuotaExceededError');
      return setItem.call(this, key, value);
    };
    document.querySelector('#update-refresh').click();
    Storage.prototype.setItem = setItem;
  })()`);
  await js('new Promise(resolve => setTimeout(resolve, 1700))');
  assert.ok(await js(paused), 'storage failure did not reload');
  assert.ok(await js('navigator.serviceWorker.getRegistration().then(r => !!r.waiting)'));
  assert.equal(await js("document.querySelector('#input').value.length"), files['src/main.rt'].length - 1);
  for (const [lang, text] of Object.entries(TEXT)) {
    assert.ok(text.updateSaveRequired && text.updateSaveSource, lang);
  }
  await js(refresh);
  await until('!window.editing && ' + ready, 'retry at the exact limit');
  assert.equal(await js("document.querySelector('#input').value"), files['src/main.rt'].slice(0, -1));
  assert.ok(await js("document.querySelector('#out').textContent.includes('中文编辑 src/report.rt')"));
  assert.ok(await js("document.querySelector('input[name=mode]:checked').value === 'checked'"));
  assert.ok(await js("!location.hash && sessionStorage.getItem('unrattle-pending-reload') === null"));
  assert.ok(await js("sessionStorage.getItem('unrattle-tab-draft').includes('Upgraded words:')"));
  assert.deepEqual((await js('caches.keys()')).sort(), [nextCache, 'other-app-cache'].sort());
  console.log('ok - failed storage write paused refresh, retry restored both edits over stale link');

  const { result: { root: documentRoot } } = await send('DOM.getDocument');
  const { result: { nodeId } } = await send('DOM.querySelector', { nodeId: documentRoot.nodeId, selector: '#single' });
  await send('DOM.setFileInputFiles', { nodeId, files: [sourceZip] });
  await until("document.querySelector('#example').value === '' && document.querySelector('#status.ok')", 'source ZIP import');
  assert.equal(await js("document.querySelector('#input').value"), files['src/main.rt']);
  assert.ok(await js("document.querySelector('#out').textContent.includes('中文编辑 src/report.rt')"));
  console.log('ok - source ZIP restored both edits through the Playground file picker');

  await browser.close({ preserveProfile: true });
  browser = null;
  await new Promise(resolve => server.close(resolve));
  await open();
  assert.equal(await browser.js(color), '#9da3b4');
  await checkPreferences(browser, 'offline restart');
  assert.ok(await browser.js(data));
  assert.ok(await browser.js("document.querySelector('input[name=mode]:checked').value === 'strict'"));
  assert.ok(await browser.js("document.querySelector('#out').textContent.includes('count_words')"));
  await verifyZip(browser, 'offline', 'Words:');
  console.log('ok - fresh Chrome process reopened the new shell with the server stopped');
} finally {
  await browser?.close();
  server.close();
  fs.rmSync(temp, { recursive: true, force: true, maxRetries: 5 });
}
