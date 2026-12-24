// End-to-end test of the Playground in headless Chrome over the DevTools protocol.
//   node site/playground/tests/e2e.mjs <chrome> <base-url> <cli-binary> [screenshot-dir] [before-base-url]
// Checks: load, example switch, mode switch, rejection highlight, zip download
// (unpacked and compared with the CLI), share link restore, language switch,
// and that only explicit imports may fetch a public GitHub source.
import { spawn, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [chrome, base, cli, shots, before] = process.argv.slice(2);
if (!chrome || !base || !cli) {
  throw new Error('Usage: node site/playground/tests/e2e.mjs <chrome> <base-url> <cli-binary> [screenshot-dir] [before-base-url]');
}
const url = new URL('playground/', base).href;
const origin = new URL(base).origin;
const download = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-e2e-'));
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-e2e-profile-'));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const STARTUP_TIMEOUT_MS = 30_000;
const STDERR_LIMIT = 16_384;
const startMs = Date.now();
const chromeArgs = [
  '--headless=new',
  '--disable-gpu',
  '--no-first-run',
  '--no-default-browser-check',
  '--disable-background-networking',
  '--disable-component-update',
  '--disable-sync',
  '--disable-extensions',
  '--disable-default-apps',
  '--metrics-recording-only',
  '--password-store=basic',
  '--use-mock-keychain',
  '--disable-dev-shm-usage',
  '--remote-debugging-port=0',
  `--user-data-dir=${profile}`,
  '--lang=en-US',
  'about:blank',
];
const proc = spawn(chrome, chromeArgs, { stdio: ['ignore', 'pipe', 'pipe'] });
let chromeStderr = '';
let detectedBrowserWsUrl = null;
let spawnError = null;
let exitInfo = null;
const captureOutput = (chunk) => {
  const text = chunk.toString('utf8');
  chromeStderr = (chromeStderr + text).slice(-STDERR_LIMIT);
  if (!detectedBrowserWsUrl) {
    const match = chromeStderr.match(/DevTools listening on (ws:\/\/[^\s]+)/);
    if (match) detectedBrowserWsUrl = match[1];
  }
};
proc.stderr.on('data', captureOutput);
proc.stdout.on('data', captureOutput);
proc.on('error', (err) => { spawnError = err; });
proc.on('exit', (code, signal) => { exitInfo = { code, signal }; });

function readDevToolsEndpoint() {
  if (detectedBrowserWsUrl) {
    return { port: Number(new URL(detectedBrowserWsUrl).port), browserWsUrl: detectedBrowserWsUrl };
  }
  const portFile = path.join(profile, 'DevToolsActivePort');
  if (fs.existsSync(portFile)) {
    const [portLine, wsPath] = fs.readFileSync(portFile, 'utf8').trim().split(/\r?\n/);
    const port = Number(portLine);
    if (Number.isInteger(port) && port > 0) {
      return { port, browserWsUrl: wsPath ? `ws://127.0.0.1:${port}${wsPath}` : null };
    }
  }
  return null;
}

async function fetchJson(endpoint, init = {}) {
  const res = await fetch(endpoint, { ...init, signal: AbortSignal.timeout(3000) });
  const text = await res.text();
  if (!res.ok) throw new Error(`${init.method ?? 'GET'} ${endpoint} -> HTTP ${res.status}: ${text.slice(0, 200)}`);
  return JSON.parse(text);
}

function openWebSocket(wsUrl, timeoutMs = 10_000) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(wsUrl);
    const cleanup = () => {
      clearTimeout(timer);
      socket.removeEventListener('open', onOpen);
      socket.removeEventListener('error', onError);
      socket.removeEventListener('close', onClose);
    };
    const onOpen = () => { cleanup(); resolve(socket); };
    const onError = (event) => { cleanup(); reject(new Error(`WebSocket error on ${wsUrl}: ${event.message ?? 'connection failed'}`)); };
    const onClose = (event) => { cleanup(); reject(new Error(`WebSocket closed before opening (${event.code}) on ${wsUrl}`)); };
    const timer = setTimeout(() => {
      cleanup();
      socket.close();
      reject(new Error(`timed out after ${timeoutMs}ms opening WebSocket ${wsUrl}`));
    }, timeoutMs);
    socket.addEventListener('open', onOpen);
    socket.addEventListener('error', onError);
    socket.addEventListener('close', onClose);
  });
}

async function createTargetViaBrowserWs(browserWsUrl) {
  const browserWs = await openWebSocket(browserWsUrl, 5000);
  try {
    return await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('timed out waiting for Target.createTarget')), 5000);
      browserWs.addEventListener('message', (event) => {
        const msg = JSON.parse(event.data);
        if (msg.id !== 1) return;
        clearTimeout(timer);
        if (msg.error) reject(new Error(`Target.createTarget failed: ${msg.error.message}`));
        else resolve(msg.result?.targetId);
      });
      browserWs.addEventListener('close', () => {
        clearTimeout(timer);
        reject(new Error('browser WebSocket closed during Target.createTarget'));
      }, { once: true });
      browserWs.send(JSON.stringify({ id: 1, method: 'Target.createTarget', params: { url: 'about:blank' } }));
    });
  } finally {
    browserWs.close();
  }
}

function formatChromeFailure(reason, details = {}) {
  const lines = [
    `Chrome startup failed after ${Date.now() - startMs}ms: ${reason}`,
    `binary: ${chrome}`,
    exitInfo ? `process exit: code=${exitInfo.code} signal=${exitInfo.signal}` : 'process state: still running',
  ];
  if (details.port) lines.push(`devtools port: ${details.port}`);
  if (details.lastTargets !== undefined) lines.push(`last /json/list: ${JSON.stringify(details.lastTargets)}`);
  if (details.lastError) lines.push(`last probe error: ${details.lastError}`);
  const stderrText = chromeStderr.trim();
  lines.push(`chrome stderr:\n${stderrText || '(empty)'}`);
  return lines.join('\n');
}

async function waitForPageTarget() {
  const deadline = startMs + STARTUP_TIMEOUT_MS;
  let port = null;
  let browserWsUrl = null;
  let lastTargets;
  let lastError = null;
  let emptyListSince = null;

  while (Date.now() < deadline) {
    if (spawnError) throw new Error(formatChromeFailure(`spawn error: ${spawnError.message}`));
    if (exitInfo) throw new Error(formatChromeFailure('process exited before DevTools became ready'));

    const endpoint = readDevToolsEndpoint();
    if (endpoint) {
      port = endpoint.port;
      browserWsUrl = endpoint.browserWsUrl ?? browserWsUrl;
    }
    if (!port) {
      await sleep(100);
      continue;
    }

    try {
      const targets = await fetchJson(`http://127.0.0.1:${port}/json/list`);
      lastTargets = Array.isArray(targets) ? targets.map((t) => ({ id: t.id, type: t.type, url: t.url })) : targets;
      const page = Array.isArray(targets) ? targets.find((t) => t.type === 'page' && t.webSocketDebuggerUrl) : null;
      if (page) return { target: page, port, source: 'existing-page' };

      // DevTools is up without a page target yet: give about:blank a brief moment,
      // then explicitly create a page target via PUT /json/new or CDP Target.createTarget.
      emptyListSince ??= Date.now();
      if (Date.now() - emptyListSince >= 400) {
        try {
          const created = await fetchJson(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' });
          if (created?.webSocketDebuggerUrl) return { target: created, port, source: 'put-json-new' };
        } catch (putErr) {
          lastError = putErr.message;
          try {
            const version = await fetchJson(`http://127.0.0.1:${port}/json/version`);
            const wsEndpoint = version.webSocketDebuggerUrl ?? browserWsUrl;
            if (wsEndpoint) {
              const targetId = await createTargetViaBrowserWs(wsEndpoint);
              const refreshed = await fetchJson(`http://127.0.0.1:${port}/json/list`);
              const created = Array.isArray(refreshed)
                ? refreshed.find((t) => (t.id === targetId || t.type === 'page') && t.webSocketDebuggerUrl)
                : null;
              if (created) return { target: created, port, source: 'cdp-create-target' };
            }
          } catch (cdpErr) {
            lastError = `${putErr.message}; ${cdpErr.message}`;
          }
        }
      }
    } catch (err) {
      lastError = err.message;
    }
    await sleep(150);
  }
  throw new Error(formatChromeFailure(`timed out after ${STARTUP_TIMEOUT_MS}ms waiting for a page target`, { port, lastTargets, lastError }));
}

let ws;
let id = 0; const pending = new Map(); const requests = []; const errors = [];
const send = (method, params = {}) => new Promise((resolve, reject) => {
  if (!ws || ws.readyState !== WebSocket.OPEN) return reject(new Error(`CDP socket not open for ${method}`));
  pending.set(++id, { resolve, reject });
  ws.send(JSON.stringify({ id, method, params }));
});
async function js(expression) {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.result.exceptionDetails) throw new Error(`${expression}: ${r.result.exceptionDetails.exception?.description}`);
  return r.result.result.value;
}
// Polls until the expression is truthy. Errors count as "not yet": right after a
// navigation the old document or about:blank may still be current.
async function until(expression, what, ms = 20000) {
  let last = '';
  for (let t = 0; t < ms; t += 100) {
    try { if (await js(expression)) return; } catch (error) { last = error.message; }
    await sleep(100);
  }
  throw new Error(`timed out waiting for ${what} ${last}`);
}
let passed = 0;
function check(condition, message) { if (!condition) throw new Error(`FAIL: ${message}`); passed++; console.log(`ok - ${message}`); }
async function shot(name, scheme, width, full = false) {
  if (!shots || (before && !/^(before|after)-/.test(name))) return;
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] });
  await send('Emulation.setDeviceMetricsOverride', { width, height: 820, deviceScaleFactor: 1, mobile: width < 500 });
  await sleep(400);
  const options = { format: 'png' };
  if (full) {
    await js('Promise.all([...document.images].map(img => { img.loading = "eager"; return img.decode(); }))');
    check(await js('document.documentElement.scrollWidth <= innerWidth && [...document.images].every(i => i.naturalWidth)'), name + ' layout and images');
    options.captureBeyondViewport = true;
    options.clip = { x: 0, y: 0, width, height: await js('document.documentElement.scrollHeight'), scale: 1 };
  }
  const r = await send('Page.captureScreenshot', options);
  fs.mkdirSync(shots, { recursive: true });
  fs.writeFileSync(path.join(shots, name), Buffer.from(r.result.data, 'base64'));
}

try {
  const { target, port, source: targetSource } = await waitForPageTarget();
  let browserVersion = 'unknown';
  try { browserVersion = (await fetchJson(`http://127.0.0.1:${port}/json/version`)).Browser ?? browserVersion; } catch {}
  console.log(`# chrome ready in ${Date.now() - startMs}ms (${browserVersion}, target=${targetSource})`);
  ws = await openWebSocket(target.webSocketDebuggerUrl);
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (pending.has(m.id)) { pending.get(m.id).resolve(m); pending.delete(m.id); }
    if (m.method === 'Network.requestWillBeSent') requests.push(m.params.request.url);
    if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
  });
  ws.addEventListener('close', () => {
    for (const { reject } of pending.values()) reject(new Error('CDP WebSocket closed unexpectedly'));
    pending.clear();
  });
  await send('Network.enable'); await send('Runtime.enable'); await send('Page.enable');
  await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: download, eventsEnabled: true });
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 820, deviceScaleFactor: 1, mobile: false });
  const cliVersion = spawnSync(cli, ['--version'], { encoding: 'utf8' }).stdout.trim().split(' ')[1];
  const releaseApi = 'https://api.github.com/repos/wnzai/unrattle/releases/latest';
  let releaseMock = {
    status: 200,
    headers: [{ name: 'Access-Control-Allow-Origin', value: '*' }, { name: 'Content-Type', value: 'application/json' }],
    body: JSON.stringify({ tag_name: 'v' + cliVersion, prerelease: false, draft: false, html_url: 'https://github.com/wnzai/unrattle/releases/tag/v' + cliVersion }),
  };
  const onReleaseIntercept = (e) => {
    const { method, params } = JSON.parse(e.data);
    if (method === 'Fetch.requestPaused' && params.request.url === releaseApi) {
      send('Fetch.fulfillRequest', {
        requestId: params.requestId,
        responseCode: releaseMock.status,
        body: Buffer.from(releaseMock.body).toString('base64'),
        responseHeaders: releaseMock.headers,
      });
    }
  };
  ws.addEventListener('message', onReleaseIntercept);
  await send('Fetch.enable', { patterns: [{ urlPattern: releaseApi }] });
  // Browser language detection: zh-CN first, then en-US for the rest of the run.
  await send('Emulation.setLocaleOverride', { locale: 'zh-CN' });
  await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 UnRattle-e2e', acceptLanguage: 'zh-CN' });
  await send('Page.navigate', { url });
  await until(`navigator.serviceWorker.controller && document.getElementById('status')?.classList.contains('ok')`, 'zh conversion');
  await until(`JSON.parse(localStorage.getItem('unrattle-update-prefs') || '{}').lastChecked > 0`, 'initial rate-limited update check');
  check(await js("performance.getEntriesByType('navigation')[0].type") === 'navigate', 'first service worker install keeps the original page');
  await send('Fetch.disable');
  check(await js(`navigator.language`) === 'zh-CN' && await js(`document.documentElement.lang`) === 'zh-CN', 'Chinese UI for a zh-CN browser');
  check(await js(`document.querySelector('[data-i18n=share]').textContent`) === '分享链接', 'Chinese labels');
  await shot('playground-1280-light-zh.png', 'light', 1280);
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 820, deviceScaleFactor: 1, mobile: false });
  await send('Emulation.setLocaleOverride', { locale: 'en-US' });
  await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 UnRattle-e2e', acceptLanguage: 'en-US' });
  await send('Page.navigate', { url });
  await until(`document.getElementById('status').classList.contains('ok')`, 'initial conversion');

  check(await js("document.getElementById('version').textContent") === 'v' + cliVersion, 'Playground version matches CLI');

  // 1. Load: default sample converts and shows Rust with lowered diff markers.
  check(await js(`document.getElementById('example').value`) === 'samples/structs_traits', 'loads the default example');
  check((await js(`document.getElementById('out').textContent`)).includes('UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml.'), 'shows generated Rust');
  check(await js(`document.querySelectorAll('#highlight .ln.changed').length >= 1 && document.querySelectorAll('#out .diff-note').length >= 1`), 'highlights lowered diff lines in source and output');
  check(await js(`document.documentElement.lang`) === 'en', 'English UI for an English browser');
  check(await js(`document.querySelector('#download').textContent`) === 'Download Cargo ZIP', 'English labels');

  // 2. Example switch, including a multi-file crate.
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/modules'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').textContent.includes('4 source file(s) convertible')`, 'modules example');
  check(await js(`document.getElementById('file').options.length`) === 4, 'multi-file example lists 4 files');
  check((await js(`document.getElementById('out').textContent`)).includes('// ===== src/geometry/mod.rs ====='), 'shows every generated file');

  // 3. Mode switch: contract example is rejected in strict, still rejected in checked (non-equality), reported in audit.
  await js(`(() => { const s = document.getElementById('example'); s.value = 'rejected/contract'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').classList.contains('bad')`, 'contract rejection');
  // 4. Rejection highlight with line numbers.
  const badLines = await js(`[...document.querySelectorAll('#highlight .ln.bad')].map(e => +e.dataset.line)`);
  check(JSON.stringify(badLines) === '[3,5]', `highlights rejected lines 3 and 5 (got ${badLines})`);
  check(await js(`[...document.querySelectorAll('#gutter .bad')].map(e => e.textContent).join()`) === '3,5', 'gutter marks lines 3 and 5');
  check((await js(`document.getElementById('problems').textContent`)).includes('contract.rt:3') , 'problem list names file and line');
  await shot('playground-1280-light-error.png', 'light', 1280);
  await js(`(() => { const r = document.querySelector('input[name=mode][value=audit]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').textContent.includes('Audit')`, 'audit mode');
  await js(`document.getElementById('tab-report').click()`);
  check((await js(`document.getElementById('out').textContent`)).startsWith('# UnRattle migration\n\nMode: audit (strict eligibility).'), 'audit mode shows the report');
  await js(`(() => { const r = document.querySelector('input[name=mode][value=checked]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('out').textContent.includes('Mode: checked.')`, 'checked mode');
  check(true, 'checked mode updates the report');

  // 3b. Unsafe example highlights line 5 and reports unsafe blocker; linear_drop localizes accurately.
  await js(`(() => { const s = document.getElementById('example'); s.value = 'rejected/unsafe_code'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').classList.contains('bad') && document.getElementById('problems').textContent.includes('unsafe_code.rt:5')`, 'unsafe rejection');
  check(JSON.stringify(await js(`[...document.querySelectorAll('#highlight .ln.bad')].map(e => +e.dataset.line)`)) === '[5]', 'unsafe example highlights line 5');

  // Deep-link ?example=rejected/contract and #import mobile auto-open.
  await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await send('Page.navigate', { url: url + '?lang=zh-CN&example=rejected/linear_drop#import' });
  await until(`document.getElementById('status').classList.contains('bad') && document.getElementById('example').value === 'rejected/linear_drop'`, 'zh-CN linear_drop deep link');
  check(await js(`document.getElementById('import-tools').open === true`), '#import auto-opens import tray on mobile');
  check(await js(`document.getElementById('problems').textContent.includes('Drop') && !document.getElementById('problems').textContent.includes('拖入文件')`), 'zh-CN linear_drop shows Drop diagnostic instead of drag-drop label');
  check(await js(`document.documentElement.scrollWidth <= innerWidth`), '390px Playground has no horizontal overflow');
  await send('Emulation.setDeviceMetricsOverride', { width: 320, height: 640, deviceScaleFactor: 1, mobile: true });
  await sleep(150);
  check(await js(`document.documentElement.scrollWidth <= innerWidth`), '320px Playground has no horizontal overflow');
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 820, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: url + '?lang=en' });
  await until(`document.getElementById('status').classList.contains('ok')`, 'return to English Playground');

  // Live editing: fixing the code clears the highlight.
  await js(`(() => { const a = document.getElementById('input'); a.value = '#![dialect(Rust)]\\nfn main() { println!("hi"); }\\n'; a.dispatchEvent(new Event('input')); })()`);
  await until(`document.getElementById('status').classList.contains('ok')`, 'edited code converts');
  check(await js(`document.querySelectorAll('#highlight .ln.bad').length`) === 0, 'editing to valid code clears highlights');

  // 5. Zip download: unpack and compare with the CLI on the same input.
  await js(`(() => { const r = document.querySelector('input[name=mode][value=strict]'); r.checked = true; r.dispatchEvent(new Event('change')); const s = document.getElementById('example'); s.value = 'upstream/word_frequency'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').classList.contains('ok')`, 'word_frequency');
  await js(`document.getElementById('download').click()`);
  const zipPath = path.join(download, 'word_frequency-rs.zip');
  for (let t = 0; t < 50 && !fs.existsSync(zipPath); t++) await sleep(100);
  check(fs.existsSync(zipPath), 'downloads word_frequency-rs.zip');
  const unpacked = path.join(download, 'unzipped');
  spawnSync('unzip', ['-q', zipPath, '-d', unpacked]);
  fs.rmSync(zipPath);
  const cliOut = path.join(download, 'cli');
  const fixture = path.resolve(path.dirname(new URL(import.meta.url).pathname), '../../../tests/fixtures/official/first_programs/word_frequency');
  spawnSync(cli, ['convert', fixture, '--out', cliOut]);
  const diff = spawnSync('diff', ['-r', path.join(unpacked, 'word_frequency-rs'), cliOut], { encoding: 'utf8' });
  check(diff.status === 0, `zip contents equal the CLI's output directory ${diff.stdout}`);

  // Drop a file, then select a real folder via Chrome's native file input.
  await js(`(() => {
    const transfer = new DataTransfer();
    transfer.items.add(new File(['#![dialect(Rust)]\\nfn main(){println!("dropped");}'], 'single.rt'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#out').textContent.includes('dropped')", 'single file drop');
  check(await js("document.querySelector('#file').value === 'single.rt'"), 'drop converts local source');
  await js(`(async () => {
    const { zip } = await import('./zip.js');
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([['demo/src/main.rs', 'fn main(){println!("archive");}']])], 'demo.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#out').textContent.includes('archive')", 'ZIP drop');
  const modules = path.resolve(fixture, '../../../samples/modules');
  const doc = await send('DOM.getDocument');
  const input = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: '#directory' });
  await send('DOM.setFileInputFiles', { nodeId: input.result.nodeId, files: [modules] });
  await until("document.querySelector('#generated').options.length === 5", 'folder import');
  await js("document.querySelector('#generated').value='geometry/mod.rs';document.querySelector('#generated').dispatchEvent(new Event('change'))");
  check(await js("document.querySelector('#out').textContent.includes('mod ') && !document.querySelector('#out').textContent.includes('=====')"), 'preview one module');
  await js("document.querySelector('#download').click()");
  const archive = path.join(download, 'modules-rs.zip');
  for (let i = 0; i < 60 && !fs.existsSync(archive); i++) await sleep(100);
  check(spawnSync('unzip', ['-q', archive, '-d', unpacked]).status === 0, 'unpack folder ZIP');
  const project = path.join(unpacked, 'modules-rs');
  const reference = path.join(download, 'modules-cli');
  spawnSync(cli, [modules, '--out', reference]);
  check(spawnSync('diff', ['-r', project, reference]).status === 0, 'folder ZIP matches CLI before execution');
  const run = spawnSync('cargo', ['run', '--offline', '--quiet'], { cwd: project, encoding: 'utf8' });
  check(run.status === 0 && run.stdout === fs.readFileSync(path.join(modules, 'expected.txt'), 'utf8'), 'cargo run from ZIP: ' + run.stdout.trim());

  // Intercept only the pinned public URL. The browser still enforces production CSP.
  await js("document.querySelector('#url').value='https://localhost/test.rt';document.querySelector('#imports').requestSubmit()");
  await until("document.querySelector('#status.bad').textContent.includes('GitHub')", 'invalid host');
  const raw = 'https://raw.githubusercontent.com/anthropics/rattle/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt';
  const source = fs.readFileSync(path.join(fixture, 'src/main.rt'), 'utf8');
  const server = process.env.UNRATTLE_LIVE_GITHUB === '1' ? null : createServer((req, res) => res.end(source));
  try {
    if (server) {
      await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
      const response = await fetch('http://127.0.0.1:' + server.address().port + '/main.rt');
      const body = Buffer.from(await response.arrayBuffer()).toString('base64');
      ws.addEventListener('message', e => {
        const { method, params } = JSON.parse(e.data);
        if (method === 'Fetch.requestPaused' && params.request.url === raw) send('Fetch.fulfillRequest', {
          requestId: params.requestId, responseCode: 200, body,
          responseHeaders: [{ name: 'Access-Control-Allow-Origin', value: '*' }],
        });
      });
      await send('Fetch.enable', { patterns: [{ urlPattern: raw }] });
    }
    await js("document.querySelector('#sample').click()");
    await until("document.querySelector('#status.ok') && document.querySelector('#input').value.includes('WordCount')", 'GitHub example');
    check(await js("document.querySelector('#input').value") === source && await js("document.querySelector('#out').textContent.includes('count_words')"), 'GitHub blob to raw to Rust');
    if (server) await send('Fetch.disable');
  } finally { server?.close(); }
  check(requests.filter(r => r === raw).length === 1, 'exactly one explicit GitHub GET');
  await js("document.querySelector('#example').value='upstream/word_frequency';document.querySelector('#example').dispatchEvent(new Event('change'))");

  // 6. Share link round trip in a fresh page load.
  await js(`(() => { const a = document.getElementById('input'); a.value = a.value.replace('Words:', 'Total words:'); a.dispatchEvent(new Event('input')); })()`);
  await js(`(() => { const r = document.querySelector('input[name=mode][value=checked]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
  await js(`document.getElementById('share').click()`);
  const shared = await js('location.href');
  check(/#code=[A-Za-z0-9_-]+$/.test(shared), 'share puts the code in the URL hash');
  await send('Page.navigate', { url: 'about:blank' });
  await sleep(200);
  await send('Page.navigate', { url: shared });
  await until(`document.getElementById('status').classList.contains('ok')`, 'shared page');
  check((await js(`document.getElementById('input').value`)).includes('Total words:'), 'shared link restores the edited code');
  check(await js(`document.querySelector('input[name=mode]:checked').value`) === 'checked', 'shared link restores the mode');

  const choose = (code) => js(`(() => {
    const menu = document.querySelector('#lang');
    menu.value = '${code}';
    menu.dispatchEvent(new Event('change'));
    return document.documentElement.lang === menu.value && localStorage.getItem('unrattle-lang') === menu.value;
  })()`);
  check(await choose('zh-CN') && await js('location.hash.startsWith("#code=")'), 'switch preserves shared source');
  await send('Page.navigate', { url });
  await until("document.querySelector('#status.ok') && !location.hash && document.documentElement.lang === 'zh-CN'", 'stored preference');

  const markers = { en: 'Converted.', 'zh-CN': '转换完成', 'zh-TW': '轉換完成', ja: '変換完了', ko: '변환 완료',
    es: 'Conversión finalizada', de: 'Konvertierung abgeschlossen', fr: 'Conversion terminée' };
  for (const [lang, marker] of Object.entries(markers)) {
    await send('Page.navigate', { url: new URL('?lang=' + lang, base).href });
    await until(`document.querySelector('#hero-title') && document.querySelectorAll('#lang option').length === 8 && document.querySelector('#lang').value === '${lang}'`, lang + ' home');
    check(await js(`document.querySelectorAll('#lang option').length === 8 && !document.body.innerText.includes('undefined') &&
      new URL(document.querySelector('#run-example').href).searchParams.get('lang') === '${lang}'`), lang + ' links');
    const capture = async (page) => {
      if (!shots) return;
      for (const width of [1280, 360]) for (const scheme of ['light', 'dark']) {
        await shot(`${page}-${lang}-${width}-${scheme}.png`, scheme, width, true);
      }
    };
    await capture('home');
    await js("document.querySelector('.primary').click()");
    await until(`document.querySelector('#status.ok') && document.documentElement.lang === '${lang}'`, lang + ' playground');
    check(await js("document.querySelector('#example').value === 'upstream/word_frequency' && document.querySelector('#out').textContent.includes('count_words')"), lang + ' runs the bundled example');
    const status = await js("document.querySelector('#status').textContent");
    check(status.includes(marker) && status.match(/\d+/g)?.join() === '1,0,0,0', lang + ' counts ' + status);
    await capture('playground');
    await js("document.querySelector('#example').value='rejected/contract'; document.querySelector('#example').dispatchEvent(new Event('change'))");
    check(await js("!!document.querySelector('#status.bad') && document.querySelector('#out').textContent.includes('MIGRATION.md')"), lang + ' rejection');
    if (lang !== 'en') {
      const localized = () => js(`!(/source file|blocked|requiring review|project issue|Nothing would|No Rust|Audit report|Converted\\./i.test(
        ['status','problems','out'].map(id => document.getElementById(id).textContent).join(' ')))`);
      check(!status.includes('source file') && await localized(), lang + ' localized rejection');
      await js("document.querySelector('[value=audit]').click()");
      check(await localized() && await js("document.querySelector('#status').textContent.includes('AnTT')"), lang + ' localized audit');
    }
    check(await choose('en'), lang + ' switch');
  }

  // Screenshots for the README and site.
  await send('Page.navigate', { url });
  await until(`document.getElementById('status').classList.contains('ok')`, 'reload');
  await js(`(() => { const s = document.getElementById('example'); s.value = 'upstream/word_frequency'; s.dispatchEvent(new Event('change')); })()`);
  await sleep(200);
  await shot('playground-1280-light.png', 'light', 1280);
  await shot('playground-1280-dark.png', 'dark', 1280);
  await shot('playground-360-light.png', 'light', 360);
  await shot('playground-360-dark.png', 'dark', 360);
  await js(`(() => { const s = document.getElementById('example'); s.value = 'rejected/contract'; s.dispatchEvent(new Event('change')); })()`);
  await sleep(200);
  await shot('playground-1280-dark-error.png', 'dark', 1280);

  async function screenshotPair(label, address, postRun = false) {
    if (!before || !shots) return;
    for (const width of [360, 1280]) {
      await send('Emulation.setDeviceMetricsOverride', { width, height: 820, deviceScaleFactor: 1, mobile: width === 360 });
      await send('Page.navigate', { url: new URL('?lang=en', address).href });
      await until('document.readyState === "complete" && document.querySelector("#hero-title")', label + ' home');
      await shot(label + '-home-' + width + '.png', 'light', width);
      await js("document.querySelector('.primary').click()");
      await until('document.querySelector("#status.ok")', label + ' playground');
      if (!postRun) {
        await js("document.querySelector('#example').value='upstream/word_frequency'; document.querySelector('#example').dispatchEvent(new Event('change'))");
      }
      await shot(label + '-playground-' + width + '.png', 'light', width);
    }
  }
  await send('Network.setBypassServiceWorker', { bypass: true });
  await screenshotPair('before', before ?? base);
  await send('Network.setBypassServiceWorker', { bypass: false });
  await screenshotPair('after', base, true);

  // Force a cold converter failure at both viewport sizes. Use real click/touch
  // input for the primary link and inspection controls, and keep the edit on retry.
  async function tap(selector, mobile) {
    const point = await js(`(async () => {
      const el = document.querySelector('${selector}');
      el.scrollIntoView({ block: 'center', behavior: 'instant' });
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      const r = el.getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    if (mobile) {
      const start = await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] });
      await sleep(80);
      const end = await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      if (start.error || end.error) throw new Error(JSON.stringify(start.error ?? end.error));
    } else {
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', ...point, button: 'left', clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...point, button: 'left', clickCount: 1 });
    }
  }
  const errorsBeforeFailure = errors.length;
  const failWasm = e => {
    const event = JSON.parse(e.data);
    if (event.method === 'Fetch.requestPaused') send('Fetch.failRequest', { requestId: event.params.requestId, errorReason: 'Failed' });
  };
  for (const width of [360, 1280]) {
    const mobile = width === 360;
    await send('Emulation.setDeviceMetricsOverride', { width, height: 820, deviceScaleFactor: 1, mobile });
    await send('Emulation.setTouchEmulationEnabled', { enabled: mobile });
    await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }, { name: 'prefers-color-scheme', value: mobile ? 'light' : 'dark' }] });
    await send('Network.setBypassServiceWorker', { bypass: true });
    await send('Network.setCacheDisabled', { cacheDisabled: true });
    ws.addEventListener('message', failWasm);
    await send('Fetch.enable', { patterns: [{ urlPattern: '*/pkg/unrattle_wasm_bg.wasm' }] });
    await send('Page.navigate', { url: new URL('?lang=en', base).href });
    await until('document.readyState === "complete" && document.querySelector("#lang").value === "en" && document.querySelector("#run-example")', 'sample CTA');
    await tap('#run-example', mobile);
    await until('document.querySelector("#recovery:not([hidden]) #retry:enabled")', 'WASM failure');
    check(await js('document.querySelector("#download").disabled && document.querySelector("#example").value === "upstream/word_frequency"'), width + ' shows failure with bundled source loaded');
    if (mobile) await tap('#tab-source', mobile);
    check(await js('document.querySelector("#input").getBoundingClientRect().height > 0 && document.querySelector("#input").value.includes("WordCount")'), width + ' exposes original source');
    await js(`(() => {
      const input = document.querySelector('#input');
      input.value = input.value.replace('Words:', 'Retried words:');
      input.dispatchEvent(new Event('input'));
    })()`);
    fs.rmSync(zipPath, { force: true });
    await tap('#recovery a', mobile);
    for (let t = 0; t < 50 && !fs.existsSync(zipPath); t++) await sleep(100);
    check(fs.existsSync(zipPath), width + ' downloads the ready-made ZIP while WASM is unavailable');
    await send('Fetch.disable');
    ws.removeEventListener('message', failWasm);
    await tap('#retry', mobile);
    await until('document.querySelector("#status.ok")', 'retry success');
    await tap('#tab-rust', mobile);
    check(await js('document.querySelector("#out").textContent.includes("Retried words:")'), width + ' retry preserved source edit');
    await tap('#tab-report', mobile);
    check(await js('document.querySelector("#out").textContent.includes("UnRattle migration")'), width + ' opens migration report');
    await tap('#tab-manifest', mobile);
    check(await js('document.querySelector("#out").textContent.includes("edition") && document.documentElement.scrollWidth <= innerWidth'), width + ' opens manifest with no page overflow');
    await js('document.querySelector("#tab-rust").focus()');
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    check(await js('document.activeElement.id === "tab-report"'), width + ' keyboard reaches migration report');
    check(await js(`matchMedia('(prefers-reduced-motion: reduce)').matches &&
      getComputedStyle(document.documentElement).colorScheme === "${mobile ? 'light' : 'dark'}"`), width + ' appearance and reduced-motion preferences');
  }
  check(errorsBeforeFailure === 0, `no page errors before failure injection (${errors.join('; ')})`);
  check(errors.length === errorsBeforeFailure, 'failure and recovery produced no unhandled script errors');

  // Use Chrome's OS-style drop input with a real file while offline.
  await send('Network.setBypassServiceWorker', { bypass: false });
  await send('Network.setCacheDisabled', { cacheDisabled: false });
  await send('Page.navigate', { url: url + '?example=word_frequency' });
  await until('navigator.serviceWorker.controller && document.querySelector("#status.ok")', 'offline app shell');
  await send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
  await send('Page.reload');
  await until('document.querySelector("#out").textContent.includes("count_words")', 'offline WASM reload');
  const dropZip = path.join(download, 'offline-example.zip');
  check(spawnSync('zip', ['-qr', dropZip, 'word_frequency/src'], { cwd: path.dirname(fixture) }).status === 0, 'prepare trusted source ZIP');
  const data = { items: [], files: [dropZip], dragOperationsMask: 1 };
  for (const type of ['dragEnter', 'dragOver', 'drop']) {
    const result = await send('Input.dispatchDragEvent', { type, x: 85, y: 160, data });
    check(!result.error, 'Chrome dispatched ' + type);
  }
  await until('document.querySelector("#example").value === "" && document.querySelector("#status.ok")', 'offline desktop ZIP drop and conversion');
  fs.rmSync(zipPath, { force: true });
  await tap('#download', false);
  const offlineZip = path.join(download, 'word_frequency-rs.zip');
  for (let t = 0; t < 50 && !fs.existsSync(offlineZip); t++) await sleep(100);
  const offline = path.join(download, 'offline');
  check(spawnSync('unzip', ['-q', offlineZip, '-d', offline]).status === 0, 'offline browser exported Cargo ZIP');
  const expected = fs.readFileSync(path.join(fixture, 'expected.txt'), 'utf8');
  for (const root of [path.join(unpacked, 'word_frequency-rs'), path.join(offline, 'word_frequency-rs')]) {
    const result = spawnSync('cargo', ['run', '--offline', '--quiet'], { cwd: root, encoding: 'utf8' });
    check(result.status === 0 && result.stdout === expected, 'offline cargo run matches official expected.txt: ' + path.basename(root));
  }
  // Verify that the cached prebuilt recovery ZIP produces the same result.
  const fallback = await js(`fetch('pkg/word_frequency-rs.zip').then(r => r.arrayBuffer())
    .then(bytes => btoa(String.fromCharCode(...new Uint8Array(bytes))))`);
  const fallbackPath = path.join(download, 'fallback.zip');
  fs.writeFileSync(fallbackPath, Buffer.from(fallback, 'base64'));
  const fallbackDir = path.join(download, 'fallback');
  check(spawnSync('unzip', ['-q', fallbackPath, '-d', fallbackDir]).status === 0, 'unpack cached recovery ZIP');
  const fallbackRun = spawnSync('cargo', ['run', '--offline', '--quiet'], { cwd: fallbackDir, encoding: 'utf8' });
  check(fallbackRun.status === 0 && fallbackRun.stdout === expected, 'offline cargo run from recovery ZIP matches official expected.txt');

  // Update check flows: offline, up-to-date, prerelease ignored, rate-limit, newer stable + skip + disable persisted.
  await js("document.querySelector('#check-updates').click()");
  await until("document.querySelector('#update-status').textContent.toLowerCase().includes('offline')", 'offline update status');
  check(await js("document.querySelector('#update-banner').hidden === true"), 'offline check stays non-intrusive');

  await send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  await send('Fetch.enable', { patterns: [{ urlPattern: releaseApi }] });

  releaseMock = {
    status: 200,
    headers: [{ name: 'Access-Control-Allow-Origin', value: '*' }, { name: 'Content-Type', value: 'application/json' }],
    body: JSON.stringify({ tag_name: 'v' + cliVersion, prerelease: false, draft: false }),
  };
  await js("document.querySelector('#check-updates').click()");
  await until("document.querySelector('#update-status').textContent.includes('Up to date')", 'same-version update status');
  check(await js("document.querySelector('#update-banner').hidden === true"), 'same version hides banner');

  releaseMock = {
    status: 200,
    headers: [{ name: 'Access-Control-Allow-Origin', value: '*' }, { name: 'Content-Type', value: 'application/json' }],
    body: JSON.stringify({ tag_name: 'v9.9.9-rc.1', prerelease: true, draft: false }),
  };
  await js("document.querySelector('#check-updates').click()");
  await until("!document.querySelector('#check-updates').disabled", 'prerelease check done');
  check(await js("document.querySelector('#update-banner').hidden === true"), 'prerelease is ignored');

  releaseMock = {
    status: 429,
    headers: [{ name: 'Access-Control-Allow-Origin', value: '*' }, { name: 'x-ratelimit-remaining', value: '0' }],
    body: JSON.stringify({ message: 'rate limit exceeded' }),
  };
  await js("document.querySelector('#check-updates').click()");
  await until("document.querySelector('#update-status').textContent.toLowerCase().includes('rate limit')", 'rate-limit status');

  releaseMock = {
    status: 200,
    headers: [{ name: 'Access-Control-Allow-Origin', value: '*' }, { name: 'Content-Type', value: 'application/json' }],
    body: JSON.stringify({ tag_name: 'v9.9.9', prerelease: false, draft: false, html_url: 'https://github.com/wnzai/unrattle/releases/tag/v9.9.9' }),
  };
  await js("document.querySelector('#check-updates').click()");
  await until("document.querySelector('#update-banner').hidden === false && document.querySelector('#update-message').textContent.includes('9.9.9')", 'newer stable banner');
  check(await js("document.querySelector('#update-link').href === 'https://github.com/wnzai/unrattle/releases/tag/v9.9.9'"), 'banner links to release');
  await js("document.querySelector('#update-auto').click()");
  check(await js("JSON.parse(localStorage.getItem('unrattle-update-prefs')).autoCheck === false"), 'GUI auto-check toggle persists');
  await js("document.querySelector('#update-skip').click()");
  check(await js("document.querySelector('#update-banner').hidden === true && JSON.parse(localStorage.getItem('unrattle-update-prefs')).skippedVersion === '9.9.9'"), 'GUI skip hides banner and persists');
  await send('Page.reload');
  await until("document.querySelector('#status.ok')", 'reload after skip');
  check(await js("document.querySelector('#update-banner').hidden === true"), 'skipped version stays hidden across reload');
  await send('Fetch.disable');
  ws.removeEventListener('message', onReleaseIntercept);

  const foreign = requests.filter((r) => !r.startsWith(origin + '/') && !(before && r.startsWith(new URL(before).origin + '/')) && !r.startsWith('data:') && !r.startsWith('blob:') && r !== 'about:blank' && r !== raw && r !== 'https://api.github.com/repos/wnzai/unrattle' && r !== releaseApi);
  check(foreign.length === 0, `no unexpected requests (${foreign.join(', ')})`);

  console.log(`# ${passed} checks passed`);
} catch (error) {
  console.error(error.message);
  if (ws && ws.readyState === WebSocket.OPEN) {
    try {
      console.error(await js(`({ url: location.href, status: document.querySelector('#status')?.textContent, recovery: document.querySelector('#recovery')?.hidden })`));
    } catch {}
  }
  process.exitCode = 1;
} finally {
  ws?.close();
  if (!exitInfo) {
    const exited = new Promise((resolve) => proc.once('exit', resolve));
    proc.kill('SIGTERM');
    await Promise.race([exited, sleep(3000)]);
    if (!exitInfo) {
      proc.kill('SIGKILL');
      await Promise.race([exited, sleep(1000)]);
    }
  }
  for (const dir of [download, profile]) {
    try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); } catch {}
  }
}
