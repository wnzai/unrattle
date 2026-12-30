// NODE_PATH=<playwright install>/node_modules node site/tests/not_found.pw.mjs <site-dir> [screenshot-dir]
// Serves <site-dir> the way Cloudflare Pages does once a root 404.html exists
// (missing path -> HTTP 404 with 404.html as the body) and checks the page in
// Chromium and WebKit at deep missing paths: status, CSP violations and console
// errors, links to / and /playground/, 1440/1024/390/320px × light/dark with no
// horizontal overflow, text contrast >= 4.5, 44px touch targets, no warm
// off-white or brown-black colors, and the exact light/dark backgrounds.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { createServer } from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const [dir = path.resolve(import.meta.dirname, '..'), shots] = process.argv.slice(2);
const root = path.resolve(dir);
assert.ok(fs.existsSync(path.join(root, '404.html')), `${root}/404.html is missing`);
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml', '.ico': 'image/x-icon', '.png': 'image/png', '.json': 'application/json', '.webmanifest': 'application/manifest+json' };
const server = createServer((req, res) => {
  const pathname = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  let file = path.join(root, pathname);
  if (!file.startsWith(root)) file = root + '/missing';
  if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, 'index.html');
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404, { 'Content-Type': types['.html'], 'Cache-Control': 'no-store' });
    return res.end(fs.readFileSync(path.join(root, '404.html')));
  }
  res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-cache' });
  res.end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

const viewports = [[1440, 900], [1024, 768], [390, 844], [320, 568]];
const deep = ['/playground/v/nonexistent.wasm', '/v/missing.0123456789ab.js', '/playground/v/unrattle_wasm_bg.000000000000.wasm', '/docs/a/b/c/'];
const hexes = [...fs.readFileSync(path.join(root, '404.html'), 'utf8').matchAll(/#([0-9a-f]{6})\b/gi)].map((m) => m[1].toLowerCase());
const warm = ([r, g, b]) => {
  const rn = r / 255, gn = g / 255, bn = b / 255, max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn), d = max - min;
  if (!d) return false;
  let h = max === rn ? ((gn - bn) / d) % 6 : max === gn ? (bn - rn) / d + 2 : (rn - gn) / d + 4;
  h = (h * 60 + 360) % 360;
  const l = (max + min) / 2, s = d / (1 - Math.abs(2 * l - 1) || 1);
  return h >= 18 && h <= 58 && s >= 0.16 && r - b >= 5;
};
assert.ok(warm([244, 239, 230]) && warm([20, 17, 14]) && !warm([248, 250, 252]) && !warm([11, 11, 14]), 'warm-color detector');
for (const hex of hexes) {
  assert.ok(!['f4efe6', '14110e', 'fef7e8'].includes(hex), `404.html uses forbidden #${hex}`);
  assert.ok(!warm([0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16))), `404.html uses warm #${hex}`);
}

const summary = [];
try {
  for (const [name, type] of [['chromium', chromium], ['webkit', webkit]]) {
    const browser = await type.launch();
    const result = { engine: name, pages: 0, overflow: 0, contrastMin: Infinity, touchMin: Infinity };
    try {
      for (const scheme of ['light', 'dark']) {
        for (const [width, height] of viewports) {
          const context = await browser.newContext({ viewport: { width, height }, colorScheme: scheme, serviceWorkers: 'block', reducedMotion: 'reduce', locale: 'en-US' });
          await context.addInitScript(() => {
            window.__csp = [];
            addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
          });
          const page = await context.newPage();
          const errors = [];
          page.on('pageerror', (e) => errors.push(e.message));
          page.on('console', (m) => { if (m.type() === 'error' && !/404 \(Not Found\)|status of 404/.test(m.text())) errors.push(m.text()); });
          page.on('requestfailed', (r) => errors.push(`failed ${r.url()}`));
          page.on('response', (r) => { if (r.request().resourceType() !== 'document' && r.status() >= 400) errors.push(`HTTP ${r.status()} ${r.url()}`); });
          for (const [index, missing] of deep.entries()) {
            const lang = index === 1 ? 'zh-CN' : null;
            const response = await page.goto(origin + missing + (lang ? `?lang=${lang}` : ''), { waitUntil: 'load' });
            assert.equal(response.status(), 404, `${missing} answers HTTP 404`);
            assert.match(response.headers()['content-type'], /^text\/html/);
            const m = await page.evaluate(() => {
              const parse = (v) => { const p = v.match(/rgba?\(([^)]+)\)/)?.[1].split(/[\s,/]+/).filter(Boolean).map(Number); return p && (p.length < 4 || p[3] === 1) ? p.slice(0, 3) : null; };
              const lum = (c) => c.reduce((s, v, i) => { v /= 255; return s + [0.2126, 0.7152, 0.0722][i] * (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); }, 0);
              const bgOf = (el) => { for (let n = el; n; n = n.parentElement) { const c = parse(getComputedStyle(n).backgroundColor); if (c) return c; } return [255, 255, 255]; };
              const visible = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden'; };
              const text = [...document.querySelectorAll('h1,p,a,code,span')].filter((e) => visible(e) && e.textContent.trim());
              const ratios = text.map((e) => { const a = lum(parse(getComputedStyle(e).color)), b = lum(bgOf(e)); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); });
              const links = [...document.querySelectorAll('a')];
              const colors = [...document.querySelectorAll('*')].flatMap((e) => { const s = getComputedStyle(e); return [s.color, s.backgroundColor, s.borderTopColor].map(parse).filter(Boolean); });
              return {
                overflow: document.documentElement.scrollWidth - innerWidth,
                contrast: Math.min(...ratios),
                touch: Math.min(...links.map((a) => Math.min(a.getBoundingClientRect().height, a.getBoundingClientRect().width))),
                colors, bg: getComputedStyle(document.documentElement).backgroundColor,
                hrefs: Object.fromEntries(links.map((a) => [a.id, a.href])),
                lang: document.documentElement.lang, title: document.querySelector('h1').textContent,
                path: document.querySelector('#path').hidden ? null : document.querySelector('#path-value').textContent,
                csp: window.__csp, sheets: document.styleSheets.length,
              };
            });
            const label = `${name} ${scheme} ${width}px ${missing}`;
            assert.ok(m.overflow <= 0, `${label}: ${m.overflow}px horizontal overflow`);
            assert.ok(m.contrast >= 4.5, `${label}: contrast ${m.contrast.toFixed(2)}`);
            assert.ok(m.touch >= 44, `${label}: link target ${m.touch}px`);
            assert.equal(m.colors.filter(warm).length, 0, `${label}: warm colors`);
            assert.equal(m.bg, scheme === 'dark' ? 'rgb(11, 11, 14)' : 'rgb(255, 255, 255)', `${label}: background`);
            assert.ok(m.sheets >= 1, `${label}: inline style applied under CSP`);
            assert.deepEqual(m.csp, [], `${label}: CSP violations`);
            const suffix = lang ? `?lang=${lang}` : '';
            assert.deepEqual(m.hrefs, { brand: `${origin}/${suffix}`, home: `${origin}/${suffix}`, playground: `${origin}/playground/${suffix}` }, `${label}: absolute links`);
            assert.equal(m.lang, lang || 'en', `${label}: language`);
            if (lang) assert.equal(m.title, '页面不存在');
            assert.equal(m.path, missing, `${label}: shows the requested path`);
            result.pages++;
            result.contrastMin = Math.min(result.contrastMin, m.contrast);
            result.touchMin = Math.min(result.touchMin, m.touch);
          }
          assert.deepEqual(errors, [], `${name} ${scheme} ${width}px: 404 page console/network errors`);
          if (shots) {
            // Taken after the error check: WebKit reports the style Playwright
            // injects for screenshots as a violation of this page's strict CSP.
            await page.goto(origin + deep[0]);
            fs.mkdirSync(shots, { recursive: true });
            await page.screenshot({ path: path.join(shots, `404-${name}-${scheme}-${width}.png`), fullPage: true });
          }
          // The links work from a deep missing path: follow both. Requests the
          // next navigation cancels on the destination pages are not errors.
          errors.length = 0;
          await page.goto(origin + deep[0]);
          const follow = async (selector, target) => {
            const response = page.waitForResponse((r) => r.request().isNavigationRequest() && r.url() === origin + target);
            // Keyboard activation: Playwright's WebKit build on macOS does not
            // follow anchors on synthetic mouse clicks, even on plain pages.
            await page.focus(selector);
            await page.keyboard.press('Enter');
            await page.waitForURL(origin + target);
            return (await response).status();
          };
          assert.equal(await follow('#home', '/'), 200, `${name} ${scheme} ${width}px: home link loads`);
          await page.goto(origin + deep[0]);
          // Safari/WebKit on macOS moves focus to links with Option+Tab.
          await page.keyboard.press(name === 'webkit' && process.platform === 'darwin' ? 'Alt+Tab' : 'Tab');
          assert.equal(await page.evaluate(() => document.activeElement.id), 'brand', 'keyboard reaches the first link');
          assert.ok(await page.evaluate(() => getComputedStyle(document.activeElement).outlineStyle !== 'none'), 'focus ring is visible');
          assert.equal(await follow('#playground', '/playground/'), 200, `${name} ${scheme} ${width}px: Playground link loads`);
          await context.close();
        }
      }
    } finally {
      await browser.close();
    }
    summary.push(result);
  }
} finally {
  server.close();
}
for (const r of summary) {
  console.log(`ok - ${r.engine}: 404.html at ${deep.length} deep paths × 4 widths × 2 themes (${r.pages} loads): HTTP 404, 0 overflow, min contrast ${r.contrastMin.toFixed(2)}, min target ${r.touchMin}px, 0 warm colors, 0 CSP/console errors, links reach / and /playground/`);
}
