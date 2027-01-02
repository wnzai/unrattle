// NODE_PATH=<playwright install>/node_modules node site/tests/visual_audit.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const { chromium, webkit, firefox } = createRequire(import.meta.url)('playwright');
const root = new URL(process.argv[2] || 'http://127.0.0.1:8770/');
const viewports = [[1440, 900], [1024, 768], [390, 844], [320, 640], [320, 568]];
const themes = ['light', 'dark'];
const locales = ['en', 'zh-CN', 'ja', 'de', 'zh-TW', 'ko', 'es', 'fr'];
const pages = [['home', ''], ['playground', 'playground/']];
const { AUDIT_DIR: screenshots, AUDIT_PHASE: phase, AUDIT_ENGINE: onlyEngine } = process.env;
const warm = ([r, g, b]) => r - b >= 5 && r > g && g >= b && (g - b) / (r - b) >= 0.3;
const css = ['../home.css', '../playground/playground.css']
  .map(path => readFileSync(new URL(path, import.meta.url), 'utf8')).join('\n');
assert.ok(![...css.matchAll(/#([0-9a-f]{6})\b/gi)].some(([, hex]) =>
  warm([0, 2, 4].map(i => parseInt(hex.slice(i, i + 2), 16)))), 'warm palette token');

const results = [];
for (const [engine, browserType] of Object.entries({ chromium, webkit, firefox })) {
  if (onlyEngine && onlyEngine !== engine) continue;
  const browser = await browserType.launch();
  try {
    for (const [name, path] of pages) for (const [width, height] of viewports) for (const theme of themes) {
      const states = name === 'playground' ? ['fresh', 'draft'] : ['fresh'];
      for (const lang of locales) for (const state of states) {
        const context = await browser.newContext({
          viewport: { width, height }, colorScheme: theme, reducedMotion: 'reduce',
          serviceWorkers: 'block', hasTouch: width <= 390,
        });
        if (state === 'draft') await context.addInitScript(() => {
          const malformed = '{"files":"<img src=x onerror=alert(1)>"' + 'x'.repeat(300000);
          const pending = JSON.stringify({ files: { 'x.rs': '<script>alert(1)</script>' } });
          for (const storage of [localStorage, sessionStorage]) {
            storage.setItem('unrattle-tab-draft', malformed);
            storage.setItem('unrattle-pending-reload', pending);
          }
          window.alert = () => { window.__auditAlert = true; };
        });
        const page = await context.newPage();
        const errors = [];
        page.on('console', msg => {
          if (msg.type() === 'error') errors.push(msg.text());
        });
        page.on('pageerror', error => errors.push(error.message));
        page.on('response', response => {
          if (response.status() >= 400 && new URL(response.url()).origin === root.origin) {
            errors.push(`HTTP ${response.status()} ${response.url()}`);
          }
        });
        await page.goto(new URL(`${path}?lang=${lang}`, root).href);
        if (name === 'playground') await page.waitForSelector('#version:not(:empty)');
        await page.waitForFunction(lang => document.documentElement.lang === lang, lang);
        const measurePage = ({ name, width, feedback }) => {
          const canvas = document.createElement('canvas');
          canvas.width = canvas.height = 1;
          const ctx = canvas.getContext('2d', { willReadFrequently: true });
          const colors = new Map();
          const rgba = value => {
            if (!colors.has(value)) {
              ctx.clearRect(0, 0, 1, 1);
              ctx.fillStyle = value;
              ctx.fillRect(0, 0, 1, 1);
              const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
              colors.set(value, [r, g, b, a / 255]);
            }
            return colors.get(value);
          };
          const over = ([r, g, b, a], bg) => [r, g, b].map((c, i) => c * a + bg[i] * (1 - a));
          const background = el => {
            if (!el) return [255, 255, 255];
            const color = rgba(getComputedStyle(el).backgroundColor);
            return color[3] === 1 ? color.slice(0, 3) : over(color, background(el.parentElement));
          };
          const luminance = rgb => rgb.reduce((sum, c, i) => {
            const x = c / 255;
            return sum + [0.2126, 0.7152, 0.0722][i] * (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
          }, 0);
          const ratio = (fg, bg) => {
            const a = luminance(fg);
            const b = luminance(bg);
            return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
          };
          if (feedback) {
            const button = document.querySelector(feedback);
            const icon = getComputedStyle(button, '::after');
            const bg = background(button);
            return {
              labelAlpha: rgba(getComputedStyle(button).color)[3],
              symbol: icon.content,
              contrast: ratio(over(rgba(icon.color), bg), bg),
              width: button.getBoundingClientRect().width,
            };
          }
          const visible = el => el.getClientRects().length > 0 && getComputedStyle(el).visibility === 'visible';
          const label = el => el.id ? '#' + el.id : el.classList[0] ? '.' + el.classList[0] : el.localName;
          const measure = (elements, pairs) => elements.filter(visible).map(el => {
            const [fg, bg, threshold] = pairs(el);
            return { element: label(el), ratio: Number(ratio(fg, bg).toFixed(2)), threshold };
          });
          const query = selector => [...document.querySelectorAll(selector)];
          const text = query(name === 'home'
            ? 'h1, h2, h3, p, a[href], .scenes button, .copy, .star-btn, #lang, pre code, .code .k, .code .c, .code .g, .code .r, .code .p'
            : '.brand, .tag, .privacy, .status, .foot a, button:enabled, select, .modes label, .highlight .kw, .highlight .cm, .highlight .st, .highlight .at, .out .kw, .out .cm, .out .st, .out .at, .pill, .filter-chip, .sjb-msg, .sjb-fix, .sjb-tag, .sjb-loc, .entry-code, .entry-cat, .entry-loc, .entry-tag')
            .filter(el => el.textContent.trim());
          const contrast = measure(text, el => {
            const style = getComputedStyle(el);
            const bg = background(el);
            const base = background(el.parentElement);
            const composite = color => over([...color, Number(style.opacity)], base);
            return [composite(over(rgba(style.color), bg)), composite(bg), 4.5];
          });
          const outlined = query(name === 'home'
            ? '.btn, .star-btn, #lang, .copy, .scenes button'
            : 'button:enabled:not(.tabs button, .sjb-step, .entry-jump), select, #url');
          const boundaries = measure(outlined.filter(el => !el.matches('.report-jump') || parseFloat(getComputedStyle(el).borderTopWidth) > 0), el => {
            const style = getComputedStyle(el);
            const bg = background(el.parentElement);
            return [over(rgba(style.borderTopColor), background(el)), bg, 4.5];
          });
          const controls = query(name === 'home'
            ? 'a[href]:not(.skip), #lang, .scenes button, .copy'
            : '.brand, .foot a, button, select, .modes label, #import-tools summary, #url').filter(visible);
          const undersized = width <= 390 ? controls.filter(el => {
            const box = el.getBoundingClientRect();
            return box.width < 44 || box.height < 44;
          }).map(label) : [];
          const clipped = controls.filter(el => {
            if (getComputedStyle(el).display !== 'inline') {
              return el.scrollHeight > el.clientHeight + 2 || el.scrollWidth > el.clientWidth + 2;
            }
            // Inline links have no client box. Check each wrapped fragment against clipping ancestors.
            const fragments = [...el.getClientRects()];
            for (let parent = el.parentElement; parent; parent = parent.parentElement) {
              const style = getComputedStyle(parent);
              if (style.overflowX === 'visible' && style.overflowY === 'visible') continue;
              const rect = parent.getBoundingClientRect();
              const left = rect.left + parent.clientLeft;
              const top = rect.top + parent.clientTop;
              if (fragments.some(box =>
                (style.overflowX !== 'visible' && (box.left < left - 2 || box.right > left + parent.clientWidth + 2)) ||
                (style.overflowY !== 'visible' && (box.top < top - 2 || box.bottom > top + parent.clientHeight + 2)))) return true;
            }
            return false;
          }).map(label);
          const navHidden = query('nav a').filter(el => el.getBoundingClientRect().right > width).length;
          const warm = query('body, header, main, .pane, .stage, .entry-tag, .pill').some(el => {
            const [r, g, b] = background(el);
            return r - b >= 5 && r > g && g >= b && (g - b) / (r - b) >= 0.3;
          });
          const body = getComputedStyle(document.body);
          const hero = document.querySelector('.hero-line');
          return {
            palette: [body.backgroundColor, body.color, body.getPropertyValue('--line').trim()],
            heroLines: hero && Math.round(hero.getBoundingClientRect().height / parseFloat(getComputedStyle(hero).lineHeight)),
            overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
            undersized, clipped, navHidden, warm, alert: Boolean(window.__auditAlert),
            minText: Math.min(...contrast.map(item => item.ratio)),
            minBoundary: Math.min(...boundaries.map(item => item.ratio)),
            lowText: contrast.filter(item => item.ratio < item.threshold),
            lowBoundaries: boundaries.filter(item => item.ratio < item.threshold),
          };
        };
        const metrics = await page.evaluate(measurePage, { name, width });
        // WebKit injects an inline style during screenshots, triggering the site CSP.
        if (screenshots && state === 'fresh' && engine === 'chromium' && ((lang === 'en' && width !== 320) || (lang === 'ja' && width === 320))) {
          await page.screenshot({ caret: 'initial', path: join(screenshots, `${phase}-${engine}-${name}-${width}x${height}-${theme}-${lang}.png`) });
        }
        await page.keyboard.press('Tab');
        const { focus, smallSkip } = await page.evaluate(({ name, width }) => {
          const el = document.activeElement;
          const style = getComputedStyle(el);
          const box = el.getBoundingClientRect();
          const focus = el !== document.body && el.matches(':focus-visible') && parseFloat(style.outlineWidth) >= 2 &&
            box.right > 0 && box.left < innerWidth && box.bottom > 0 && box.top < innerHeight;
          if (name !== 'home' || width > 390) return { focus, smallSkip: false };
          // WebKit's keyboard preferences can put a form control first in the tab order.
          const skip = document.querySelector('.skip');
          skip.focus();
          const target = skip.getBoundingClientRect();
          return { focus, smallSkip: target.width < 44 || target.height < 44 ||
            target.left < 0 || target.right > innerWidth };
        }, { name, width });
        if (smallSkip) metrics.undersized.push('.skip');
        if (name === 'playground' && state === 'fresh' && width <= 390) {
          await page.selectOption('#example', 'rejected/platform_cfg');
          await page.tap('#tab-report');
          const jump = page.locator('.report-jump', { hasText: 'src/storage.rs:2:5' });
          await jump.waitFor();
          // Borderless links still participate in text contrast and target geometry.
          const report = await page.evaluate(measurePage, { name, width });
          for (const key of ['undersized', 'clipped', 'lowText', 'lowBoundaries']) metrics[key].push(...report[key]);
          metrics.minText = Math.min(metrics.minText, report.minText);
          metrics.minBoundary = Math.min(metrics.minBoundary, report.minBoundary);
          metrics.overflow = Math.max(metrics.overflow, report.overflow);
          await page.keyboard.press('Tab');
          await jump.focus();
          assert.ok(await jump.evaluate(el => el.matches(':focus-visible') && parseFloat(getComputedStyle(el).outlineWidth) >= 2));
          await page.keyboard.press('Enter');
          await page.waitForSelector('.sjb-main:focus-visible');
          assert.equal(await page.inputValue('#file'), 'src/storage.rs');
          assert.equal(await page.textContent('.sjb-loc'), 'src/storage.rs:2:5');
          assert.equal(await page.getAttribute('#tab-source', 'aria-pressed'), 'true');
          if (screenshots && engine === 'chromium' && lang === 'de' && height !== 568) {
            await page.screenshot({ path: join(screenshots, `${phase}-cfg-${width}x${height}-${theme}-de.png`) });
          }
          const source = await page.evaluate(measurePage, { name, width });
          metrics.sourceContrast = source.minText;
          metrics.lowText.push(...source.lowText);
          metrics.minText = Math.min(metrics.minText, source.minText);
          metrics.overflow = Math.max(metrics.overflow, source.overflow);
          await page.keyboard.press('Escape');
          metrics.returnFocus = await jump.evaluate(el => el === document.activeElement && el.matches(':focus-visible'));
          await page.tap('#tab-rust');
          assert.ok(await page.isVisible('#output-pane'));
        }
        if (state === 'fresh') {
          if (name === 'playground') {
            await page.selectOption('#example', 'rejected/contract');
            await page.locator('#problems li[data-code=UR2002]').first().press('Enter');
          }
          const feedback = name === 'home' ? '[data-copy="install-cmd"]' : '#sjb-copy-fix';
          const button = page.locator(feedback);
          const original = await button.evaluate(el => el.getBoundingClientRect().width);
          for (const ok of [true, false]) {
            await page.evaluate(ok => {
              Object.defineProperty(navigator, 'clipboard', {
                configurable: true, value: { writeText: async () => { if (!ok) throw new Error('Denied'); } },
              });
            }, ok);
            await button.press('Enter');
            const result = await page.evaluate(measurePage, { feedback });
            assert.equal(result.labelAlpha, 0, feedback + ' label must not overlap the icon');
            assert.ok(result.symbol.includes(ok ? '✓' : '×'), feedback + ' feedback icon');
            assert.equal(result.width, original, feedback + ' stable width');
            assert.ok(result.contrast >= 4.5, feedback + ' icon contrast ' + result.contrast);
            metrics[ok ? 'successContrast' : 'errorContrast'] = result.contrast;
          }
          if (name === 'playground') {
            await page.press('#sjb-dismiss', 'Enter');
            assert.ok(await page.locator('#problems li[data-code=UR2002]:focus').isVisible());
          }
        }
        results.push({ engine, name, width, height, theme, lang, state, ...metrics, focus, errors });
        await context.close();
      }
    }
  } finally {
    await browser.close();
  }
}
console.log(JSON.stringify(results, null, 2));
assert.ok(results.length, 'no audited browser');
if (phase !== 'before') {
  for (const row of results) {
    const id = `${row.engine} ${row.name} ${row.width}x${row.height} ${row.theme} ${row.lang} ${row.state}`;
    if (row.returnFocus !== undefined) assert.ok(row.returnFocus, `${id}: Escape returns to the report link`);
    if (row.lang === 'ja' && row.name === 'home' && row.width === 320) {
      assert.equal(row.heroLines, 1, `${id}: orphaned product name`);
    }
    const lightBg = row.name === 'home' ? 'rgb(255, 255, 255)' : 'rgb(248, 250, 252)';
    assert.deepEqual(row.palette.slice(0, 2), row.theme === 'light'
      ? [lightBg, 'rgb(10, 10, 10)'] : ['rgb(11, 11, 14)', 'rgb(230, 230, 236)'], id);
    if (row.theme === 'light') assert.equal(row.palette[2], '#e5e7eb', id);
    assert.equal(row.overflow, 0, `${id}: horizontal overflow`);
    assert.equal(row.navHidden, 0, `${id}: hidden navigation items`);
    assert.deepEqual(row.undersized, [], `${id}: touch targets`);
    assert.deepEqual(row.clipped, [], `${id}: clipped controls`);
    assert.deepEqual(row.lowText, [], `${id}: text contrast`);
    assert.deepEqual(row.lowBoundaries, [], `${id}: control boundary contrast`);
    assert.equal(row.focus, true, `${id}: visible keyboard focus`);
    assert.equal(row.warm, false, `${id}: warm palette`);
    assert.equal(row.alert, false, `${id}: hostile draft triggered an alert`);
    assert.deepEqual(row.errors, [], `${id}: page errors`);
  }
}
