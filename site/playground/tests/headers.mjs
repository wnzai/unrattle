// Verify the staged Pages artifact against its Cloudflare Pages `_headers`.
//   node site/playground/tests/headers.mjs _site
// Checks: every rule uses valid Cloudflare syntax (at most one `*` splat,
// `:placeholder` segments), every content-hashed JS/CSS/WASM file is immutable,
// HTML entry points and Service Workers always revalidate, no file receives two
// Cache-Control values, no unhashed static asset is left outside `v/`, and every
// HTML/JS/CSS/Service Worker reference resolves to a staged file.
// Missing-path checks: a root 404.html exists (Cloudflare Pages then answers
// missing paths with 404 instead of 200 + index.html), it loads nothing
// relative and its CSP hashes match, and no URL outside the staged hashed files,
// including missing /v/ and /playground/v/ names, matches an immutable rule.
// Cloudflare applies _headers to 404 responses too, so this is what keeps a
// missing hashed URL out of long-lived caches.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const [root = '_site'] = process.argv.slice(2);
const IMMUTABLE = 'public, max-age=31536000, immutable';
const REVALIDATE = 'public, max-age=0, must-revalidate';
const HASHED = /^(?:v|playground\/v)\/[^/]+\.[0-9a-f]{12}\.(?:js|css|wasm)$/;
let checks = 0;
const fail = (message) => { throw new Error(`FAIL: ${message}`); };
const ok = (condition, message) => { if (!condition) fail(message); checks++; };

// Parse `_headers` the way Cloudflare Pages does: unindented URL lines, indented
// `Name: value` lines, `#` comments, blank lines ignored.
const rules = [];
for (const [index, raw] of fs.readFileSync(path.join(root, '_headers'), 'utf8').split(/\r?\n/).entries()) {
  const line = raw.replace(/\s+$/, '');
  if (!line.trim() || line.trim().startsWith('#')) continue;
  if (!/^\s/.test(line)) {
    const pattern = line.trim();
    ok(pattern.startsWith('/') || pattern.startsWith('https://'), `line ${index + 1}: rule must start with / or https:// (${pattern})`);
    ok((pattern.match(/\*/g) ?? []).length <= 1, `line ${index + 1}: Cloudflare allows a single splat only (${pattern})`);
    ok(!/\*\*/.test(pattern), `line ${index + 1}: ** is not Cloudflare syntax (${pattern})`);
    ok(!/[?#]/.test(pattern), `line ${index + 1}: query/fragment cannot be matched (${pattern})`);
    for (const ph of pattern.match(/:[^/]*/g) ?? []) ok(/^:[A-Za-z]\w*$/.test(ph), `line ${index + 1}: invalid placeholder ${ph}`);
    rules.push({ pattern, headers: [] });
  } else {
    const match = line.trim().match(/^(!\s)?([A-Za-z0-9-]+)(?::\s*(.*))?$/);
    ok(match && rules.length, `line ${index + 1}: header line must follow a rule (${line.trim()})`);
    rules.at(-1).headers.push({ detach: !!match[1], name: match[2].toLowerCase(), value: match[3] ?? '' });
  }
}
ok(rules.length > 0, '_headers has rules');
// https://developers.cloudflare.com/pages/configuration/headers/
ok(rules.length <= 100, `_headers has ${rules.length} rules; Cloudflare Pages allows 100`);
ok(fs.readFileSync(path.join(root, '_headers'), 'utf8').split(/\r?\n/).every((l) => l.length <= 2000), '_headers lines are at most 2,000 characters');
ok(!fs.readFileSync(path.join(root, '_headers'), 'utf8').includes('@hashed-assets'), '_headers marker was replaced by generated rules');

const toRegex = (pattern) => new RegExp('^' + pattern
  .replace(/[.+?^${}()|[\]\\]/g, '\\$&')
  .replace(/\*/g, '.*')
  .replace(/:[A-Za-z]\w*/g, '[^/]+') + '$');
// Headers a request URL path receives (rules apply in file order; matches merge).
function headersFor(urlPath) {
  const out = new Map();
  for (const rule of rules) {
    if (!toRegex(rule.pattern).test(urlPath)) continue;
    for (const h of rule.headers) {
      if (h.detach) { out.delete(h.name); continue; }
      out.set(h.name, [...(out.get(h.name) ?? []), h.value]);
    }
  }
  return out;
}
const cacheOf = (urlPath) => headersFor(urlPath).get('cache-control') ?? [];

const files = [];
(function walk(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full);
    else files.push(path.relative(root, full).split(path.sep).join('/'));
  }
})(root);

const statics = files.filter((f) => /\.(?:js|css|wasm)$/.test(f) && !f.endsWith('sw.js'));
ok(statics.length > 0, 'artifact contains static assets');
for (const file of statics) {
  ok(HASHED.test(file), `static asset is content-hashed under v/: ${file}`);
  const cache = cacheOf('/' + file);
  ok(cache.length === 1 && cache[0] === IMMUTABLE, `/${file} is immutable (got ${JSON.stringify(cache)})`);
}
for (const file of files.filter((f) => !HASHED.test(f))) {
  const cache = cacheOf('/' + file);
  ok(!cache.includes(IMMUTABLE), `/${file} is not cached immutably`);
  ok(cache.length <= 1, `/${file} has a single Cache-Control (got ${JSON.stringify(cache)})`);
}
// Prefixes reserved for hashed files must not contain anything else.
ok(!files.some((f) => /^(?:v|playground\/v)\//.test(f) && !HASHED.test(f)), 'v/ directories hold only hashed assets');

const entries = ['/', '/index.html', '/playground/', '/playground/index.html', '/playground/sw.js'];
if (files.includes('sw.js')) entries.push('/sw.js');
for (const url of entries) {
  const cache = cacheOf(url);
  ok(cache.length === 1 && cache[0] === REVALIDATE, `${url} revalidates (got ${JSON.stringify(cache)})`);
}
ok(cacheOf('/sw.js').length === 1 && cacheOf('/sw.js')[0] === REVALIDATE, '/sw.js revalidates');
const social = headersFor('/assets/social-preview.png');
ok(social.get('content-type')?.[0] === 'image/png' && !social.has('cache-control'), '/assets/social-preview.png keeps Content-Type: image/png');

// Missing paths: a root 404.html turns off Cloudflare's SPA fallback, and no
// rule that sets an immutable Cache-Control may match a path that is not a
// staged hashed file. Exact rules (no splat, no placeholder) are the only safe form.
ok(files.includes('404.html'), 'artifact has a root 404.html (Cloudflare serves HTTP 404, not the SPA index.html)');
for (const rule of rules) {
  if (!rule.headers.some((h) => h.name === 'cache-control' && /immutable/.test(h.value))) continue;
  ok(!/[*:]/.test(rule.pattern), `immutable rule ${rule.pattern} is exact (no splat or placeholder)`);
  ok(HASHED.test(rule.pattern.slice(1)) && files.includes(rule.pattern.slice(1)), `immutable rule ${rule.pattern} names a staged hashed file`);
}
const hashedFiles = files.filter((f) => HASHED.test(f));
const missing = ['/v/missing.0123456789ab.js', '/v/home.000000000000.css', '/playground/v/unrattle_wasm_bg.000000000000.wasm',
  '/playground/v/nonexistent.wasm', '/playground/v/', '/v/', '/playground/v/a/b.js', '/playground/pkg/unrattle_wasm_bg.wasm',
  '/v/' + (hashedFiles.find((f) => f.startsWith('v/')) ?? 'x').slice(2) + '.map', '/playground/v/x.js',
  '/' + (hashedFiles[0] ?? 'v/x.js').toUpperCase(), '/nope', '/playground/nope'];
for (const hashed of hashedFiles) missing.push('/' + hashed.replace(/\.([0-9a-f]{12})\./, (_, d) => '.' + [...d].reverse().join('') + '.'));
for (const url of missing.filter((u) => !files.includes(u.slice(1)))) {
  const cache = cacheOf(url);
  ok(!cache.some((v) => /immutable|max-age=[1-9]/.test(v)), `missing ${url} matches no long-lived Cache-Control (got ${JSON.stringify(cache)})`);
}
{
  // Cloudflare pretty URLs: /404.html -> 308 -> /404 (200, same page). Both
  // hops carry one explicit revalidating Cache-Control and nothing immutable.
  for (const url of ['/404.html', '/404', '/404/']) {
    const cache = cacheOf(url);
    if (url === '/404/') { ok(!cache.some((v) => /immutable|max-age=[1-9]/.test(v)), `${url} is never long-lived (got ${JSON.stringify(cache)})`); continue; }
    ok(cache.length === 1 && cache[0] === REVALIDATE, `${url} revalidates (got ${JSON.stringify(cache)})`);
  }
  const html = fs.readFileSync(path.join(root, '404.html'), 'utf8');
  const local = [...html.matchAll(/\s(?:src|href)=["']([^"']+)["']/g)].map((m) => m[1]).filter((u) => !/^(?:\/|data:|https:)/.test(u));
  ok(local.length === 0, `404.html has no relative src/href that breaks at deep paths (${local.join(', ')})`);
  ok(!/<link[^>]+rel=["']stylesheet|<script[^>]+src=/.test(html), '404.html inlines its style and script');
  const csp = html.match(/http-equiv="Content-Security-Policy" content="([^"]+)"/)?.[1] ?? '';
  const sha = (text) => `'sha256-${crypto.createHash('sha256').update(text).digest('base64')}'`;
  const style = [...html.matchAll(/<style>([\s\S]*?)<\/style>/g)].map((m) => m[1]);
  const script = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  ok(/default-src 'none'/.test(csp), '404.html CSP defaults to none');
  for (const text of style) ok(csp.includes(`style-src ${sha(text)}`), '404.html CSP hash matches its <style>');
  for (const text of script) ok(csp.includes(`script-src ${sha(text)}`), '404.html CSP hash matches its <script>');
  ok(!/\sstyle=|\son[a-z]+=/i.test(html), '404.html has no inline style or event attributes');
}

// Every local reference must resolve to a staged file.
const isLocal = (url) => url && !/^(?:[a-z][a-z0-9+.-]*:|\/\/|#|\{|\$)/i.test(url);
const stripQuery = (url) => url.replace(/[?#].*$/, '');
function resolveRef(from, url) {
  const base = url.startsWith('/') ? '' : path.posix.dirname(from);
  let target = path.posix.normalize(path.posix.join(base, stripQuery(url).replace(/^\//, '')));
  if (target === '.' || target.endsWith('/') || stripQuery(url).endsWith('/')) target = path.posix.join(target, 'index.html');
  return target;
}
const patterns = {
  html: [/\s(?:src|href)=["']([^"'<>]+)["']/g],
  js: [
    /(?:^|[;\n}])\s*(?:import|export)\b[^;'"()]*?\bfrom\s*['"]([^'"\n]+)['"]/g,
    /(?:^|[;\n}])\s*import\s*['"]([^'"\n]+)['"]/g,
    /\bimport\s*\(\s*['"]([^'"\n]+)['"]\s*\)/g,
    /\bnew\s+URL\s*\(\s*['"]([^'"\n]+)['"]\s*,\s*import\.meta\.url\s*\)/g,
  ],
  css: [/\burl\(\s*["']?([^"')\s]+)["']?\s*\)/g, /@import\s+["']([^"']+)["']/g],
};
let refs = 0;
for (const file of files) {
  const ext = path.extname(file).slice(1);
  if (!patterns[ext]) continue;
  const text = fs.readFileSync(path.join(root, file), 'utf8');
  for (const re of patterns[ext]) {
    for (const m of text.matchAll(re)) {
      const url = m[1];
      if (!isLocal(url)) continue;
      // Site-root and repository URLs are links, not staged assets.
      if (ext === 'html' && /^(?:\.\.\/)*(?:demo\/|playground\/(?:\?.*)?$|\?|\.\/$|\.\.\/$|\.\.\/\?)/.test(url)) continue;
      const target = resolveRef(file, url);
      ok(files.includes(target), `${file}: ${url} resolves (${target})`);
      refs++;
    }
  }
}
for (const worker of files.filter((f) => f.endsWith('sw.js'))) {
  const shell = fs.readFileSync(path.join(root, worker), 'utf8').match(/const shell = (\[.*?\]);/s);
  if (!shell) continue;
  for (const entry of JSON.parse(shell[1])) {
    const target = resolveRef(worker, entry);
    ok(files.includes(target), `${worker}: precache ${entry} resolves (${target})`);
    if (/\.(?:js|css|wasm)$/.test(entry)) ok(HASHED.test(target), `${worker}: precache ${entry} is hashed`);
    refs++;
  }
}

console.log(`headers: ${rules.length} rules valid, ${statics.length} hashed assets immutable, ${missing.length} missing paths not immutable, 404.html present, ${entries.length} entry points revalidate, ${refs} references resolve (${checks} checks)`);
