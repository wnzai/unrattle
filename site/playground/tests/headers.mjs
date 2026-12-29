// Verify the staged Pages artifact against its Cloudflare Pages `_headers`.
//   node site/playground/tests/headers.mjs _site
// Checks: every rule uses valid Cloudflare syntax (at most one `*` splat,
// `:placeholder` segments), every content-hashed JS/CSS/WASM file is immutable,
// HTML entry points and Service Workers always revalidate, no file receives two
// Cache-Control values, no unhashed static asset is left outside `v/`, and every
// HTML/JS/CSS/Service Worker reference resolves to a staged file.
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

console.log(`headers: ${rules.length} rules valid, ${statics.length} hashed assets immutable, ${entries.length} entry points revalidate, ${refs} references resolve (${checks} checks)`);
