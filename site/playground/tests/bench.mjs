// Measure in-browser conversion speed of the WebAssembly build.
//   node site/playground/tests/bench.mjs <chrome> <pkg-dir> <input-dir> [mode]
// Serves pkg/ and the input's .rt/.rs files from a temp directory on
// 127.0.0.1, then times migrate() in headless Chrome (best of 5 runs).
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';

const [chrome, pkg, input, mode = 'audit'] = process.argv.slice(2);
function walk(dir, base = dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('.') || entry.name === 'target') continue;
    const full = path.join(dir, entry.name);
    if (fs.statSync(full).isDirectory()) walk(full, base, out);
    else if (/\.(rt|rs|antt)$/.test(entry.name)) out.push(path.relative(base, full));
  }
  return out;
}
const files = walk(input).sort().flatMap((r) => [r.split(path.sep).join('/'), fs.readFileSync(path.join(input, r), 'utf8')]);
// Count .rt/.rs lines only, like the README's CLI figure; .antt files are listed, not parsed.
const lines = files.reduce((n, text, i) => (i % 2 === 1 && /\.r[ts]$/.test(files[i - 1]) ? n + text.split('\n').length - (text.endsWith('\n') ? 1 : 0) : n), 0);
const page = `<!doctype html><script type="module">
import init, { migrate } from './pkg/unrattle_wasm.js';
await init();
const files = await (await fetch('files.json')).json();
const times = [];
for (let i = 0; i < 6; i++) { const t = performance.now(); migrate(files, true, 'bench', undefined, ${JSON.stringify(mode)}); times.push(performance.now() - t); }
document.title = JSON.stringify(times.slice(1));
</script>`;
const server = http.createServer((req, res) => {
  const name = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (name === '/') { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(page); }
  if (name === '/files.json') { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify(files)); }
  const file = path.join(pkg, path.basename(name));
  if (!name.startsWith('/pkg/') || !fs.existsSync(file)) { res.writeHead(404); return res.end(); }
  res.writeHead(200, { 'content-type': file.endsWith('.wasm') ? 'application/wasm' : 'text/javascript' });
  res.end(fs.readFileSync(file));
}).listen(0, '127.0.0.1');
await new Promise((r) => server.on('listening', r));
const port = 9800 + Math.floor(Math.random() * 100);
const proc = spawn(chrome, ['--headless=new', '--disable-gpu', `--remote-debugging-port=${port}`, `--user-data-dir=${fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-bench-'))}`, 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let target;
for (let i = 0; i < 80 && !target; i++) { await sleep(150); try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page'); } catch {} }
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener('open', r));
let id = 0; const pending = new Map();
ws.addEventListener('message', (e) => { const m = JSON.parse(e.data); if (pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } });
const send = (method, params = {}) => new Promise((r) => { pending.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/` });
let times;
for (let i = 0; i < 600 && !times; i++) {
  await sleep(100);
  const r = await send('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  if (r.result.result.value?.startsWith('[')) times = JSON.parse(r.result.result.value);
}
ws.close(); proc.kill(); server.close();
const best = Math.min(...times);
const median = times.slice().sort((a, b) => a - b)[Math.floor(times.length / 2)];
console.log(`${path.basename(input)}: ${files.length / 2} files, ${lines} lines, mode ${mode}`);
console.log(`best ${best.toFixed(0)} ms (${(best * 1000 / lines).toFixed(1)} ms per 1000 lines), median ${median.toFixed(0)} ms (${(median * 1000 / lines).toFixed(1)} ms per 1000 lines)`);
