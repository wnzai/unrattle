// End-to-end test of the Playground in headless Chrome over the DevTools protocol.
//   node site/playground/tests/e2e.mjs <chrome> <base-url> <cli-binary> [screenshot-dir] [before-base-url]
// Checks: load, example switch, mode switch, rejection highlight, zip download
// (unpacked and compared with the CLI), share link restore, language switch,
// and that only explicit imports may fetch a public GitHub source.
import { spawnSync } from 'node:child_process';
import { launchChrome } from './chrome.mjs';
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
let browser, ws, send, js, until;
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

async function checkContrast(selectors, label) {
  for (const scheme of ['light', 'dark']) {
    await send('Emulation.setEmulatedMedia', { features: [
      { name: 'prefers-color-scheme', value: scheme },
      { name: 'prefers-reduced-motion', value: 'reduce' },
    ] });
    const results = await js(`(async () => {
      await Promise.all(document.getAnimations().map(a => a.finished.catch(() => {})));
      const parse = (s) => {
        const m = s.match(/rgba?\\(([^)]+)\\)/);
        if (!m) return [0, 0, 0, 0];
        const p = m[1].split(/[\\s,/]+/).filter(Boolean).map(Number);
        return [p[0], p[1], p[2], p.length > 3 ? p[3] : 1];
      };
      const blend = (fg, bg) => [0, 1, 2].map((i) => Math.round(fg[i] * fg[3] + bg[i] * (1 - fg[3]))).concat(1);
      const effBg = (el) => {
        const stack = [];
        for (let cur = el; cur; cur = cur.parentElement) {
          const c = parse(getComputedStyle(cur).backgroundColor);
          if (c[3] > 0) stack.push(c);
        }
        let bg = [255, 255, 255, 1];
        for (let i = stack.length - 1; i >= 0; i--) bg = blend(stack[i], bg);
        return bg;
      };
      const lum = ([r, g, b]) => [r, g, b].map((v) => { const c = v / 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; }).reduce((a, v, i) => a + v * [0.2126, 0.7152, 0.0722][i], 0);
      const ratio = (el) => {
        const bg = effBg(el);
        const fg = parse(getComputedStyle(el).color);
        for (let cur = el; cur; cur = cur.parentElement) fg[3] *= Number(getComputedStyle(cur).opacity);
        const l1 = lum(blend(fg, bg)), l2 = lum(bg);
        return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
      };
      return ${JSON.stringify(selectors)}.map(selector => {
        const elements = [...document.querySelectorAll(selector)];
        return [selector, elements.length && Math.min(...elements.map(ratio))];
      });
    })()`);
    check(results.every(([, ratio]) => ratio >= 4.5), label + ' contrast in ' + scheme + ' (>= 4.5:1) ' + JSON.stringify(results));
  }
  await send('Emulation.setEmulatedMedia', { features: [] });
}

async function attachCspGuard(targetBrowser) {
  // Listen for every securitypolicyviolation across navigations without relaxing `style-src 'self'`.
  // Keep this check free of Playwright page.screenshot(): WebKit screenshots inject `<style>body {}</style>`
  // via inPagePrepareForScreenshots (syncAnimations), triggering a spurious `style-src-elem` violation.
  const violations = [];
  await targetBrowser.send('Runtime.addBinding', { name: '__unrattleCspViolation' });
  targetBrowser.ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.method === 'Runtime.bindingCalled' && m.params.name === '__unrattleCspViolation') {
      violations.push(m.params.payload);
    }
  });
  await targetBrowser.send('Page.addScriptToEvaluateOnNewDocument', {
    source: `
      window.addEventListener('securitypolicyviolation', (ev) => {
        const detail = [
          ev.effectiveDirective || ev.violatedDirective || 'csp',
          ev.blockedURI || 'inline',
          ev.sourceFile ? ev.sourceFile + ':' + ev.lineNumber : '',
        ].filter(Boolean).join(' ');
        window.__unrattleCspViolation?.(detail);
      }, true);
    `,
  });
  return violations;
}

try {
  browser = await launchChrome(chrome, profile, download);
  ({ ws, send, js, until } = browser);
  const { requests, errors } = browser;
  const cspViolations = await attachCspGuard(browser);
  await send('Page.addScriptToEvaluateOnNewDocument', { source: 'window.confirm = () => true;' });
  // Sibling Playground modules may be content-hashed in a staged Pages artifact
  // (v/zip.<hash>.js); resolve them from the module graph actually loaded.
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__urModule = (name) => {
    const re = new RegExp('/' + name + '(?:\\\\.[0-9a-f]{12})?\\\\.js$');
    const hit = performance.getEntriesByType('resource').map((e) => e.name.split(/[?#]/)[0]).find((u) => re.test(u));
    return hit ?? new URL('./' + name + '.js', location.href).href;
  };` });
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
  check(!requests.includes(releaseApi), 'automatic checks use same-origin metadata');
  check(await js("performance.getEntriesByType('navigation')[0].type") === 'navigate', 'first service worker install keeps the original page');
  await send('Fetch.disable');
  check(await js(`navigator.language`) === 'zh-CN' && await js(`document.documentElement.lang`) === 'zh-CN', 'Chinese UI for a zh-CN browser');
  check(await js(`document.querySelector('[data-i18n=share]').textContent`) === '分享链接', 'Chinese labels');
  check(await js(`document.getElementById('readiness-pct').textContent.includes('可转换') && !document.getElementById('readiness-pct').textContent.includes('可直编')`), 'Chinese readiness badge says 可转换 instead of 可直编');
  await shot('playground-1280-light-zh.png', 'light', 1280);
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 820, deviceScaleFactor: 1, mobile: false });
  await send('Emulation.setLocaleOverride', { locale: 'en-US' });
  await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 UnRattle-e2e', acceptLanguage: 'en-US' });
  await send('Page.navigate', { url });
  await until(`document.getElementById('status').classList.contains('ok')`, 'initial conversion');

  check(await js("document.getElementById('version').textContent") === 'v' + cliVersion, 'Playground version matches CLI');

  // 1. Load: default sample converts and shows Rust with lowered diff markers and output line numbers.
  check(await js(`document.getElementById('example').value`) === 'samples/structs_traits', 'loads the default example');
  check((await js(`document.getElementById('out').textContent`)).includes('UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml.'), 'shows generated Rust');
  check(await js(`document.querySelectorAll('#highlight .ln.changed').length >= 1 && document.querySelectorAll('#out .diff-note').length >= 1`), 'highlights lowered diff lines in source and output');
  check(await js(`!document.getElementById('out-gutter').hidden && document.querySelectorAll('#out-gutter .changed').length >= 1 && !document.getElementById('out').textContent.startsWith('1')`), 'shows separate output line-number gutter without polluting Rust text');
  check(await js(`document.documentElement.lang`) === 'en', 'English UI for an English browser');
  check(await js(`document.querySelector('#download').textContent`) === 'Download Cargo ZIP', 'English labels');
  check(await js(`!document.getElementById('readiness').hidden && document.getElementById('readiness-pct').textContent.includes('100%') && document.getElementById('readiness-reviews').textContent.includes('2') && document.getElementById('readiness-fill').style.width === '100%'`), 'shows readiness strip with 100% ready, progress bar, and review item count');
  await js(`document.getElementById('readiness-reviews').click()`);
  check(await js(`document.querySelectorAll('#problems li.review').length >= 1 && document.getElementById('problems').textContent.includes('dialect(Rust)') && !document.getElementById('readiness-collapse').hidden`), 'clicking review pill toggles automated rewrite items and shows collapse control');
  await js(`document.querySelector('#problems li.review').click()`);
  await until(`document.querySelector('#highlight .ln.jump-target') && document.querySelector('#problems li.selected')?.getAttribute('aria-current') === 'true'`, 'jump highlight on clicked review item');
  check(await js(`document.querySelector('#gutter .g-ln.jump-target')?.dataset.line === '1'`), 'clicking diagnostic item highlights target line in editor and gutter');
  await js(`document.getElementById('readiness-collapse').click()`);
  check(await js(`document.querySelectorAll('#problems li').length === 0 && document.getElementById('readiness-collapse').hidden`), 'clicking collapse button hides diagnostic list');
  await js(`(() => {
    window.__copiedMd = '';
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async (text) => { window.__copiedMd = text; } },
    });
  })()`);
  await js(`document.getElementById('copy-report').click()`);
  await until(`window.__copiedMd.includes('# UnRattle Migration Readiness')`, 'copy readiness Markdown report');
  check(await js(`window.__copiedMd.includes('100%') && window.__copiedMd.includes('## Automated rewrites')`), 'copied Markdown readiness report has metrics and grouped rewrites');

  // 2. Example switch, including a multi-file crate + file status filter strip + linked output jump.
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/modules'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').textContent.includes('4 source file(s) convertible')`, 'modules example');
  check(await js(`document.getElementById('file').options.length`) === 4, 'multi-file example lists 4 files');
  check((await js(`document.getElementById('out').textContent`)).includes('// ===== src/geometry/mod.rs ====='), 'shows every generated file');
  check(await js(`!document.getElementById('file-bar').hidden && document.querySelectorAll('#file-list .file-chip').length === 4`), 'shows multi-file status bar with 4 file chips');
  await js(`document.querySelector('#file-filters button[data-filter="clean"]').click()`);
  check(await js(`document.querySelectorAll('#file-list .file-chip.status-clean').length === 1 && document.querySelector('#file-list .file-chip').dataset.file === 'src/geometry/shapes.rs'`), 'Clean filter narrows multi-file list to untouched .rs file');
  await js(`document.querySelector('#file-list .file-chip').click()`);
  check(await js(`document.getElementById('file').value === 'src/geometry/shapes.rs' && document.getElementById('input').value.includes('impl Area for Square')`), 'clicking file chip switches source editor and file select');
  await js(`document.querySelector('#file-filters button[data-filter="all"]').click()`);
  await js(`document.getElementById('readiness-reviews').click()`);
  await until(`document.querySelector('#problems li[data-file="src/report.rt"]')`, 'modules review entry for src/report.rt');
  await js(`document.querySelector('#problems li[data-file="src/report.rt"]').click()`);
  await until(`document.getElementById('file').value === 'src/report.rt' && document.getElementById('generated').value === 'report.rs' && document.querySelector('#out .out-ln.out-jump-target')?.dataset.line === '1'`, 'clicking diagnostic syncs source and linked generated output file + line');
  check(await js(`document.querySelector('#out-gutter .g-ln.jump-target')?.dataset.line === '1'`), 'linked output gutter highlights matching target line');
  // Quick-stepper in #source-jump-bar navigates across multi-file diagnostics and syncs source+Rust panes.
  check(await js(`document.querySelector('#source-jump-bar .sjb-pos')?.textContent === '3/3'`), 'source jump bar displays 3/3 diagnostic stepper position');
  await js(`document.getElementById('sjb-prev').click()`);
  await until(`document.getElementById('file').value === 'src/main.rt' && document.getElementById('generated').value === 'main.rs' && document.querySelector('#source-jump-bar .sjb-pos')?.textContent === '2/3'`, 'stepper Prev jumps cleanly across files to src/main.rt and syncs output');
  await js(`document.getElementById('sjb-next').click()`);
  await until(`document.getElementById('file').value === 'src/report.rt' && document.querySelector('#source-jump-bar .sjb-pos')?.textContent === '3/3'`, 'stepper Next advances back to src/report.rt');
  await js(`document.getElementById('readiness-collapse').click()`);

  // 3. Mode switch: contract example is rejected in strict, still rejected in checked (non-equality), reported in audit.
  await js(`(() => { const s = document.getElementById('example'); s.value = 'rejected/contract'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').classList.contains('bad')`, 'contract rejection');
  // 4. Rejection highlight with line numbers.
  const badLines = await js(`[...document.querySelectorAll('#highlight .ln.bad')].map(e => +e.dataset.line)`);
  check(JSON.stringify(badLines) === '[3,5]', `highlights rejected lines 3 and 5 (got ${badLines})`);
  check(await js(`[...document.querySelectorAll('#gutter .bad')].map(e => e.textContent).join()`) === '3,5', 'gutter marks lines 3 and 5');
  check((await js(`document.getElementById('problems').textContent`)).includes('contract.rt:3') , 'problem list names file and line');
  check(await js(`document.getElementById('readiness-pct').textContent.includes('0%') && document.getElementById('readiness-blockers').textContent.includes('2') && document.getElementById('readiness-fill').style.width === '0%'`), 'blocked contract shows 0% ready, progress bar, and 2 blockers in readiness strip');
  await checkContrast(['#readiness-pct', '#readiness-blockers', '#readiness-reviews', '#export-report', '#problems .entry-jump'], 'readiness pills and diagnostic jump indicators');
  check(await js(`document.querySelectorAll('#problems li')[1].querySelector('button.entry-jump').getAttribute('aria-label').endsWith('contract.rt:5:5')`), 'source button announces exact diagnostic position');
  await js(`document.querySelectorAll('#problems li')[1].querySelector('button.entry-jump').click()`);
  await until(`document.querySelector('#highlight .ln.jump-target')?.dataset.line === '5'`, 'jump to blocked line 5');
  check(await js(`document.querySelector('#highlight .ln.jump-target .col-target')?.dataset.col === '5'`), 'clicking blocker highlights exact column token (col 5) in source editor');
  check(await js(`!document.getElementById('source-jump-bar').hidden && document.getElementById('source-jump-bar').textContent.includes('contract.rt:5:5') && document.getElementById('source-jump-bar').textContent.includes('assert!')`), 'active source jump bar shows file:line:col and actionable fix guidance');
  await checkContrast(['#source-jump-bar .sjb-loc', '#source-jump-bar .sjb-msg', '#source-jump-bar .sjb-fix', '#source-jump-bar .sjb-pos', '#sjb-prev', '#sjb-next'], 'active source jump bar and stepper');
  // Non-destructive Copy Source / Copy Report / Export .md keep blocked status intact.
  await js(`(() => {
    window.__copiedAction = '';
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async (text) => { window.__copiedAction = text; } },
    });
  })()`);
  await js(`document.getElementById('copy-source').click()`);
  await until(`window.__copiedAction.includes('only_seven') || window.__copiedAction.includes('ensures')`, 'copy source button copies Rattle source');
  check(await js(`document.getElementById('status').classList.contains('bad') && document.getElementById('status').textContent.includes('Blocked (2)')`), 'copying source preserves blocked status verdict');
  const exportedMd = path.join(download, 'contract-readiness.md');
  fs.rmSync(exportedMd, { force: true });
  await js(`document.getElementById('export-report').click()`);
  for (let t = 0; t < 50 && !fs.existsSync(exportedMd); t++) await sleep(100);
  check(fs.existsSync(exportedMd), 'one-click Export .md downloads contract-readiness.md');
  const exportedMdText = fs.readFileSync(exportedMd, 'utf8');
  check(exportedMdText.includes('# UnRattle Migration Readiness') && exportedMdText.includes('contract.rt:5:5') && exportedMdText.includes('## Blockers'), 'exported readiness Markdown contains exact file:line:col blockers');
  fs.rmSync(exportedMd, { force: true });
  check(await js(`document.getElementById('problems').querySelector('li.selected')?.dataset.line === '5' && document.querySelector('#problems li.selected .entry-snippet')?.textContent.includes('ensures')`), 'clicking blocker highlights line 5 with snippet preview');
  // Keyboard ArrowRight switches tabs seamlessly between Rust -> MIGRATION.md -> Cargo.toml.
  await js(`document.getElementById('tab-rust').focus()`);
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
  check(await js(`document.getElementById('tab-report').getAttribute('aria-pressed') === 'true'`), 'ArrowRight switches tab from Rust to MIGRATION.md');
  await js(`document.getElementById('tab-rust').click()`);
  // Dismissing active source jump bar clears jump highlight cleanly.
  await js(`document.getElementById('sjb-dismiss').click()`);
  check(await js(`document.getElementById('source-jump-bar').hidden && !document.querySelector('#highlight .col-target')`), 'dismissing source jump bar clears column highlight');
  // Clicking a quoted diagnostic (#[total]) must preserve selection across full re-renders (no quote breakout in data-key).
  await js(`document.querySelectorAll('#problems li')[0].click()`);
  await until(`document.querySelector('#highlight .ln.jump-target')?.dataset.line === '3'`, 'jump to quoted blocker line 3');
  await js(`document.getElementById('readiness-blockers').click(); document.getElementById('readiness-blockers').click();`);
  check(await js(`document.querySelectorAll('#problems li.selected').length === 1 && document.querySelector('#problems li.selected')?.dataset.line === '3' && document.querySelector('#problems li.selected')?.getAttribute('aria-current') === 'true'`), 'quoted diagnostic (#[total]) preserves selected and aria-current after re-render');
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
  // M2: At 390px, clicking diagnostic -> collapsing diagnostics -> switching to source -> clicking #sjb-back
  // must re-expand #problems and restore keyboard focus to #problems li.selected (never hidden #sjb-back or body).
  await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await sleep(60);
  await js(`document.querySelector('#problems li').click()`);
  await until(`document.querySelector('main').dataset.view === 'source' && !document.getElementById('source-jump-bar').hidden`, '390px diagnostic click switches to source with jump bar');
  check(await js(`document.documentElement.scrollWidth <= innerWidth`), '390px Playground source view with jump bar has no horizontal overflow');
  // Simulate user collapsing diagnostics while keeping selected problem, then returning via #sjb-back.
  await js(`(() => {
    document.getElementById('tab-rust').click();
    document.getElementById('readiness-collapse').click();
    document.getElementById('tab-source').click();
  })()`);
  await until(`document.querySelector('main').dataset.view === 'source' && document.querySelectorAll('#problems li').length === 0`, 'diagnostics collapsed before #sjb-back');
  await js(`document.getElementById('sjb-back').click()`);
  await until(`document.querySelector('main').dataset.view === 'rust' && document.querySelectorAll('#problems li.selected').length === 1`, 'mobile #sjb-back re-expands collapsed diagnostics');
  check(await js(`document.activeElement === document.querySelector('#problems li.selected')`), '390px #sjb-back restores focus to selected diagnostic item');
  // L2: Clicking Copy Report / Home Copy then switching language within 1.5s must not overwrite localized button label with stale language.
  await js(`(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async () => {} },
    });
    document.getElementById('copy-report').click();
  })()`);
  await until(`document.getElementById('copy-report').classList.contains('copied')`, 'Playground copy-report flashes copied');
  await js(`(() => {
    const langSel = document.getElementById('lang');
    langSel.value = 'en';
    langSel.dispatchEvent(new Event('change'));
  })()`);
  await sleep(1450);
  check(await js(`document.getElementById('copy-report').textContent === 'Copy report (.md)' && !document.getElementById('copy-report').classList.contains('copied')`), 'L2: Playground copy flash timer cleared on language switch (no stale zh-CN overwrite)');
  // Also verify Home [data-copy] timer clears cleanly on rapid language switch.
  await send('Page.navigate', { url: new URL('?lang=en', base).href });
  await until(`document.querySelector('[data-copy="try-cmd"]') && document.querySelectorAll('#lang option').length === 8 && document.documentElement.lang === 'en'`, 'home for L2 copy-switch check');
  await js(`(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async () => {} },
    });
    document.querySelector('[data-copy="try-cmd"]').click();
  })()`);
  await until(`document.querySelector('[data-copy="try-cmd"]').classList.contains('copied')`, 'Home copy button flashes copied');
  await js(`(() => {
    const langSel = document.getElementById('lang');
    langSel.value = 'zh-CN';
    langSel.dispatchEvent(new Event('change'));
  })()`);
  await sleep(1500);
  check(await js(`document.querySelector('[data-copy="try-cmd"]').textContent === '复制' && !document.querySelector('[data-copy="try-cmd"]').classList.contains('copied')`), 'L2: Home copy flash timer cleared on language switch (no stale en overwrite)');
  // Multi-viewport (1440 / 1024 / 390 / 320) × light/dark × en/zh-CN layout & palette guard on Home and Playground.
  for (const vpLang of ['en', 'zh-CN']) {
    await send('Page.navigate', { url: new URL('?lang=' + vpLang, base).href });
    await until(`document.querySelector('#hero-title') && document.documentElement.lang === '${vpLang}'`, 'home ' + vpLang);
    for (const [w, h] of [[1440, 900], [1024, 768], [390, 844], [320, 640]]) {
      for (const scheme of ['light', 'dark']) {
        await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }, { name: 'prefers-reduced-motion', value: 'reduce' }] });
        await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 500 });
        await sleep(60);
        const homeState = await js(`({ overflow: document.documentElement.scrollWidth - innerWidth, bg: getComputedStyle(document.body).backgroundColor })`);
        const expectedBg = scheme === 'light' ? 'rgb(255, 255, 255)' : 'rgb(11, 11, 14)';
        check(homeState.overflow <= 0 && homeState.bg === expectedBg, `home ${w}px ${scheme} ${vpLang} zero overflow and Apple/Obsidian palette (${homeState.bg})`);
      }
    }
    await send('Page.navigate', { url: url + '?lang=' + vpLang + '&example=rejected/contract' });
    await until(`document.getElementById('status').classList.contains('bad') && document.documentElement.lang === '${vpLang}'`, 'playground blocked ' + vpLang);
    for (const [w, h] of [[1440, 900], [1024, 768], [390, 844], [320, 640]]) {
      for (const scheme of ['light', 'dark']) {
        await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }, { name: 'prefers-reduced-motion', value: 'reduce' }] });
        await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 500 });
        await sleep(60);
        const pgState = await js(`({ overflow: document.documentElement.scrollWidth - innerWidth, bg: getComputedStyle(document.body).backgroundColor })`);
        const expectedBg = scheme === 'light' ? 'rgb(248, 250, 252)' : 'rgb(11, 11, 14)';
        check(pgState.overflow <= 0 && pgState.bg === expectedBg, `playground ${w}px ${scheme} ${vpLang} zero overflow and cool-gray/Obsidian palette (${pgState.bg})`);
      }
    }
  }
  await send('Emulation.setEmulatedMedia', { features: [] });
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 820, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: url + '?lang=en' });
  await until(`document.getElementById('status').classList.contains('ok')`, 'return to English Playground');

  const blockSource = '#![dialect(Rust)]\nfn main() { let _ = {\n  #![allow(unused)] 1 }; }';
  await js(`(() => { const input = document.getElementById('input'); input.value = ${JSON.stringify(blockSource)}; input.dispatchEvent(new Event('input')); })()`);
  const jumpButton = `document.querySelector('#problems li[data-code="UR5102"] button.entry-jump')`;
  await until(jumpButton, 'expression diagnostic provides a source button');
  for (const [key, code] of [['Enter', 13], [' ', 32]]) {
    await js(`document.getElementById('input').setSelectionRange(0, 0); ${jumpButton}.focus()`);
    for (const type of ['keyDown', 'keyUp']) {
      await send('Input.dispatchKeyEvent', { type, key, code: code === 13 ? 'Enter' : 'Space', windowsVirtualKeyCode: code, text: type === 'keyDown' ? (code === 13 ? '\r' : ' ') : '' });
    }
    await until(`document.querySelector('#highlight .jump-target .col-target')?.dataset.col === '3' && document.getElementById('input').selectionStart === ${blockSource.lastIndexOf('#')}`, 'keyboard jumps to block attribute with key code ' + code);
  }

  // Live editing: fixing the code clears the highlight.
  await js(`(() => { const a = document.getElementById('input'); a.value = '#![dialect(Rust)]\\nfn main() { println!("hi"); }\\n'; a.dispatchEvent(new Event('input')); })()`);
  await until(`document.getElementById('status').classList.contains('ok')`, 'edited code converts');
  check(await js(`document.querySelectorAll('#highlight .ln.bad').length`) === 0, 'editing to valid code clears highlights');

  // Attribute-injection guard: quotes and attribute bait in Rattle attributes must stay escaped inside data-key/HTML,
  // and one-click Copy fix copies the exact suggestion without triggering row navigation or XSS.
  await js(`(() => {
    window.__copiedFix = '';
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async (text) => { window.__copiedFix = text; } },
    });
  })()`);
  await js(`(() => { const a = document.getElementById('input'); a.value = '#![dialect(Rust)]\\n#[total( hidden onclick="alert(1)" data-x=\\'1\\' )]\\nfn main() {}\\n'; a.dispatchEvent(new Event('input')); })()`);
  await until(`document.getElementById('status').classList.contains('bad') && document.querySelectorAll('#problems li').length >= 1`, 'attribute bait rejected');
  check(await js(`(() => {
    const li = document.querySelector('#problems li');
    const fixBtn = li?.querySelector('.entry-fix-copy');
    return !!li && !!fixBtn && !li.hidden && !li.hasAttribute('hidden') && !li.hasAttribute('onclick') && !li.hasAttribute('data-x') && li.dataset.key.includes('hidden');
  })()`), 'attribute bait in diagnostics cannot inject hidden/onclick/data-x attributes onto li and renders Copy fix');
  await js(`document.querySelector('#problems li .entry-fix-copy').click()`);
  await until(`window.__copiedFix.includes('Remove') && window.__copiedFix.includes('#[total(')`, 'Copy fix copies exact remediation text');
  check(await js(`!document.querySelector('#problems li.selected')`), 'clicking Copy fix does not trigger row jump/selection');
  await js(`document.querySelector('#problems li').click()`);
  await until(`document.querySelector('#problems li.selected')?.getAttribute('aria-current') === 'true'`, 'select attribute-bait diagnostic');
  await js(`document.getElementById('readiness-blockers').click(); document.getElementById('readiness-blockers').click();`);
  check(await js(`document.querySelectorAll('#problems li.selected').length === 1 && document.querySelector('#problems li.selected')?.getAttribute('aria-current') === 'true'`), 'attribute-bait diagnostic keeps selected state across re-render');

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
  // The sample picker provides only src/. expected.txt is used below to check stdout.
  const bundled = path.join(download, 'word_frequency');
  fs.cpSync(path.join(fixture, 'src'), path.join(bundled, 'src'), { recursive: true });
  spawnSync(cli, ['convert', bundled, '--out', cliOut]);
  const diff = spawnSync('diff', ['-r', path.join(unpacked, 'word_frequency-rs'), cliOut], { encoding: 'utf8' });
  check(diff.status === 0, `zip contents equal the CLI's output directory ${diff.stdout}`);

  // Drop a file, then select a real folder via Chrome's native file input.
  const singleSrc = '#![dialect(Rust)]\nfn main(){println!("dropped");}\n';
  await js(`(() => {
    const transfer = new DataTransfer();
    transfer.items.add(new File([${JSON.stringify(singleSrc)}], 'single_parity.rt'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#out').textContent.includes('dropped')", 'single file drop');
  check(await js("document.querySelector('#file').value === 'single_parity.rt'"), 'drop converts local source');
  await js("document.getElementById('tab-manifest').click()");
  const singlePlaygroundToml = await js("document.querySelector('#out').textContent");
  const singleCliInput = path.join(download, 'single_parity.rt');
  const singleCliOut = path.join(download, 'single-parity-cli');
  fs.writeFileSync(singleCliInput, singleSrc, 'utf8');
  spawnSync(cli, ['convert', singleCliInput, '--out', singleCliOut]);
  const singleCliToml = fs.readFileSync(path.join(singleCliOut, 'Cargo.toml'), 'utf8');
  check(singlePlaygroundToml === singleCliToml && singleCliToml.includes('name = "single_parity"'), 'single-file Cargo.toml matches CLI byte-for-byte with unified package name');
  await js("document.getElementById('tab-rust').click()");

  // Drop a ZIP with a nested .rt subcrate and verify review item jumps to sub_lib/src/lib.rt.
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([
      ['nested_rt/BUILD.bazel', 'program_test(name = "nested_rt", deps = ["//library/std", "//tests/sub_lib"])\\n'],
      ['nested_rt/src/main.rt', '#![dialect(Rust)]\\nfn main() { let _ = sub_lib::v(); }\\n'],
      ['nested_rt/sub_lib/BUILD.bazel', 'rattle_library(name = "sub_lib", deps = ["//library/std"])\\n'],
      ['nested_rt/sub_lib/src/lib.rt', '#![dialect(Rust)]\\npub fn v() -> u8 { 1 }\\n'],
    ])], 'nested-rt.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#status.ok') && document.querySelector('#readiness-reviews')?.textContent.includes('3')", 'nested .rt subcrate ZIP converted');
  await js("document.getElementById('readiness-reviews').click()");
  await until("document.querySelector('#problems li[data-file=\"sub_lib/src/lib.rt\"]')", 'nested .rt review entry uses sub_lib/src/lib.rt');
  await js("document.querySelector('#problems li[data-file=\"sub_lib/src/lib.rt\"]').click()");
  await until("document.getElementById('file').value === 'sub_lib/src/lib.rt' && document.querySelector('#highlight .ln.jump-target')?.dataset.line === '1'", 'clicking nested .rt review jumps to sub_lib/src/lib.rt:1');
  check(true, 'nested .rt subcrate diagnostic jumps directly to sub_lib/src/lib.rt');

  // Drop a ZIP with circular #[path] modules and verify Playground blocks with circular diagnostic.
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([
      ['cyc/src/main.rs', 'mod a;\\nfn main() { let _ = a::X; }\\n'],
      ['cyc/src/a.rs', '#[path = "b.rs"]\\npub mod b;\\npub const X: u8 = 1;\\n'],
      ['cyc/src/b.rs', '#[path = "a.rs"]\\npub mod a;\\npub const Y: u8 = 2;\\n'],
    ])], 'cyclic.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#status.bad') && document.getElementById('problems').textContent.includes('circular module dependency')", 'circular #[path] blocked in Playground');
  check(true, 'Playground blocks circular #[path] modules with exact diagnostic');
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([
      ['demo2/src/main.rs', 'mod inline_box {\\n    #[path = r#"nested.in"#]\\n    pub mod table;\\n}\\nfn main() { println!("{}", inline_box::table::N); }\\n'],
      ['demo2/src/inline_box/nested.in', 'pub const N: u8 = 9;\\n'],
    ])], 'inline-path.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#status.ok') && document.querySelector('#out').textContent.includes('inline_box/nested.in')", 'ZIP with non-.rs #[path] inside inline mod converts cleanly');
  check(true, 'Playground discovers and converts non-.rs #[path] inside inline mod identically to CLI');
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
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
  let fulfillRaw = null;
  try {
    if (server) {
      await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
      const response = await fetch('http://127.0.0.1:' + server.address().port + '/main.rt');
      const body = Buffer.from(await response.arrayBuffer()).toString('base64');
      fulfillRaw = e => {
        const { method, params } = JSON.parse(e.data);
        if (method === 'Fetch.requestPaused' && params.request.url === raw) send('Fetch.fulfillRequest', {
          requestId: params.requestId, responseCode: 200, body,
          responseHeaders: [{ name: 'Access-Control-Allow-Origin', value: '*' }],
        });
      };
      ws.addEventListener('message', fulfillRaw);
      await send('Fetch.enable', { patterns: [{ urlPattern: raw }] });
    }
    await js("document.querySelector('#sample').click()");
    await until("document.querySelector('#status.ok') && document.querySelector('#input').value.includes('WordCount')", 'GitHub example');
    check(await js("document.querySelector('#input').value") === source && await js("document.querySelector('#out').textContent.includes('count_words')"), 'GitHub blob to raw to Rust');
    if (server) await send('Fetch.disable');
  } finally {
    if (fulfillRaw) ws.removeEventListener('message', fulfillRaw);
    server?.close();
  }
  check(requests.filter(r => r === raw).length === 1, 'exactly one explicit GitHub GET');

  // 5b. Switching examples / crates while conversion is pending preserves edits and never shows stale output;
  // switching examples via `change` cancels any in-flight GitHub import.
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/enums_match'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.getElementById('status').classList.contains('ok')`, 'enums_match loaded');
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = a.value + '\\n// E2E_DRAFT_MARKER\\n';
    a.dispatchEvent(new Event('input'));
    const s = document.getElementById('example');
    s.value = 'samples/generics';
    s.dispatchEvent(new Event('change'));
  })()`);
  await sleep(150);
  check(await js(`document.getElementById('example').value === 'samples/generics' && !document.getElementById('out').textContent.includes('E2E_DRAFT_MARKER')`), 'mid-edit example switch renders target example');
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/enums_match'; s.dispatchEvent(new Event('change')); })()`);
  await sleep(150);
  check(await js(`document.getElementById('input').value.includes('E2E_DRAFT_MARKER') && document.getElementById('out').textContent.includes('E2E_DRAFT_MARKER')`), 'switching back restores edited example and converts it');

  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([
      ['ws/crate_alpha/src/main.rt', '#![dialect(Rust)]\\nfn main() { println!("ALPHA_ORIG"); }\\n'],
      ['ws/crate_beta/src/main.rt', '#![dialect(Rust)]\\nfn main() { println!("BETA_ORIG"); }\\n'],
    ])], 'two-crates.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until(`!document.getElementById('crate').hidden && document.getElementById('crate').options.length === 2`, 'multi-crate ZIP loaded');
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("ALPHA_EDITED"); }\\n';
    a.dispatchEvent(new Event('input'));
    const c = document.getElementById('crate');
    c.value = '1';
    c.dispatchEvent(new Event('change'));
  })()`);
  await sleep(150);
  check(await js(`document.getElementById('out').textContent.includes('BETA_ORIG') && !document.getElementById('out').textContent.includes('ALPHA')`), 'switching crate mid-conversion shows target crate');
  await js(`(() => { const c = document.getElementById('crate'); c.value = '0'; c.dispatchEvent(new Event('change')); })()`);
  await sleep(150);
  check(await js(`document.getElementById('input').value.includes('ALPHA_EDITED') && document.getElementById('out').textContent.includes('ALPHA_EDITED') && !document.getElementById('out').textContent.includes('ALPHA_ORIG')`), 'switching back to edited crate recomputes output instead of serving stale cache');
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { let _x = unsafe { 1 }; }\\n';
    a.dispatchEvent(new Event('input'));
    const c = document.getElementById('crate');
    c.value = '1';
    c.dispatchEvent(new Event('change'));
  })()`);
  await sleep(150);
  await js(`(() => { const c = document.getElementById('crate'); c.value = '0'; c.dispatchEvent(new Event('change')); })()`);
  await sleep(150);
  check(await js(`document.getElementById('status').classList.contains('bad') && document.getElementById('status').textContent.includes('1/2 crates') && document.getElementById('crate').options[0].textContent.startsWith('✗')`), 'switching back to crate edited with unsafe blocker shows blocked status and updated badge');

  // Cancel an in-flight GitHub import when switching examples via `change`.
  let stalledId = null;
  const holdRaw = (e) => {
    const { method, params } = JSON.parse(e.data);
    if (method === 'Fetch.requestPaused' && params.request.url === raw) stalledId = params.requestId;
  };
  ws.addEventListener('message', holdRaw);
  await send('Fetch.enable', { patterns: [{ urlPattern: raw }] });
  try {
    await js(`document.querySelector('#sample').click()`);
    for (let t = 0; t < 40 && !stalledId; t++) await sleep(50);
    check(!!stalledId && await js(`!document.getElementById('progress').hidden`), 'in-flight GitHub import shows progress');
    await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/modules'; s.dispatchEvent(new Event('change')); })()`);
    await until(`document.getElementById('progress').hidden && document.getElementById('example').value === 'samples/modules' && document.getElementById('out').textContent.includes('geometry/mod.rs')`, 'example change cancels in-flight import');
    await send('Fetch.fulfillRequest', {
      requestId: stalledId, responseCode: 200,
      body: Buffer.from('#![dialect(Rust)]\nfn main() { println!("STALE_IMPORT"); }\n').toString('base64'),
      responseHeaders: [{ name: 'Access-Control-Allow-Origin', value: '*' }],
    });
    await sleep(250);
    check(await js(`document.getElementById('example').value === 'samples/modules' && document.getElementById('out').textContent.includes('geometry/mod.rs') && !document.getElementById('out').textContent.includes('STALE_IMPORT')`), 'stale cancelled import cannot overwrite switched example');
  } finally {
    await send('Fetch.disable');
    ws.removeEventListener('message', holdRaw);
  }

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
  const reportDownloadLabels = {
    en: 'Download report ZIP',
    'zh-CN': '下载报告 ZIP',
    'zh-TW': '下載報告 ZIP',
    ja: 'レポート ZIP をダウンロード',
    ko: '리포트 ZIP 다운로드',
    es: 'Descargar ZIP del informe',
    de: 'Berichts-ZIP herunterladen',
    fr: 'Télécharger le ZIP du rapport',
  };
  const cargoDownloadLabels = {
    en: 'Download Cargo ZIP',
    'zh-CN': '下载 Cargo ZIP',
    'zh-TW': '下載 Cargo ZIP',
    ja: 'Cargo ZIP をダウンロード',
    ko: 'Cargo ZIP 다운로드',
    es: 'Descargar ZIP de Cargo',
    de: 'Cargo-ZIP herunterladen',
    fr: 'Télécharger le ZIP Cargo',
  };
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
    if (lang === 'en') {
      await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
      await js("document.querySelector('[data-scene=\"0\"]').click()");
      await until("document.querySelector('.locked .row.shed') && document.querySelector('.liberated .row.fresh.on')", 'home stage complete');
      await checkContrast([
        '.locked .row.shed i', '.locked .row.shed s', '.liberated .row.fresh.on i',
        '.scenes button[aria-pressed=false] span',
      ], 'home stage');
    }
    await capture('home');
    if (lang === 'zh-CN' || lang === 'zh-TW') {
      check(await js("new URL(document.querySelector('#run-example').href).hostname === 'unrattle.pages.dev'"), lang + ' uses the mainland-China Playground entry');
      // The local CI server cannot follow the public pages.dev host. Continue the
      // functional check on the same staged artifact after validating the public URL.
      await send('Page.navigate', { url: new URL('playground/?lang=' + lang + '&example=word_frequency', base).href });
    } else {
      await js("document.querySelector('.primary').click()");
    }
    await until(`document.querySelector('#status.ok') && document.documentElement.lang === '${lang}'`, lang + ' playground');
    check(await js("document.querySelector('#example').value === 'upstream/word_frequency' && document.querySelector('#out').textContent.includes('count_words')"), lang + ' runs the bundled example');
    check(await js("document.querySelector('#download').textContent") === cargoDownloadLabels[lang], lang + ' convertible download button says Cargo ZIP');
    const status = await js("document.querySelector('#status').textContent");
    check(status.includes(marker) && status.match(/\d+/g)?.join() === '1,0,0,0', lang + ' counts ' + status);
    await capture('playground');
    await js("document.querySelector('#example').value='rejected/contract'; document.querySelector('#example').dispatchEvent(new Event('change'))");
    check(await js("!!document.querySelector('#status.bad') && document.querySelector('#out').textContent.includes('MIGRATION.md')"), lang + ' rejection');
    check(await js("document.querySelector('#download').textContent") === reportDownloadLabels[lang], lang + ' blocked download button says report ZIP');
    if (lang === 'en') {
      const reportZip = path.join(download, 'contract-migration-report.zip');
      const wrongZip = path.join(download, 'contract-rs.zip');
      fs.rmSync(reportZip, { force: true });
      fs.rmSync(wrongZip, { force: true });
      await js("document.querySelector('#download').click()");
      for (let t = 0; t < 50 && !fs.existsSync(reportZip); t++) await sleep(100);
      check(fs.existsSync(reportZip) && !fs.existsSync(wrongZip), 'en blocked state downloads contract-migration-report.zip (not contract-rs.zip)');
      const reportUnpacked = path.join(download, 'contract-report-unpacked');
      fs.rmSync(reportUnpacked, { recursive: true, force: true });
      check(spawnSync('unzip', ['-q', reportZip, '-d', reportUnpacked]).status === 0, 'unpack blocked report ZIP');
      check(JSON.stringify(fs.readdirSync(path.join(reportUnpacked, 'contract-migration-report')).sort()) === '["MIGRATION.md"]', 'blocked report ZIP contains only contract-migration-report/MIGRATION.md');

      // Audit mode on a convertible example also downloads <name>-migration-report.zip.
      await js("document.querySelector('#example').value='upstream/word_frequency'; document.querySelector('#example').dispatchEvent(new Event('change'))");
      await js("document.querySelector('[value=audit]').click()");
      check(await js("document.querySelector('#download').textContent") === reportDownloadLabels[lang], 'en audit download button says report ZIP');
      const auditZip = path.join(download, 'word_frequency-migration-report.zip');
      const auditWrongZip = path.join(download, 'word_frequency-rs.zip');
      fs.rmSync(auditZip, { force: true });
      fs.rmSync(auditWrongZip, { force: true });
      await js("document.querySelector('#download').click()");
      for (let t = 0; t < 50 && !fs.existsSync(auditZip); t++) await sleep(100);
      check(fs.existsSync(auditZip) && !fs.existsSync(auditWrongZip), 'en audit mode downloads word_frequency-migration-report.zip');
      const auditUnpacked = path.join(download, 'wf-audit-report-unpacked');
      fs.rmSync(auditUnpacked, { recursive: true, force: true });
      check(spawnSync('unzip', ['-q', auditZip, '-d', auditUnpacked]).status === 0, 'unpack audit report ZIP');
      check(JSON.stringify(fs.readdirSync(path.join(auditUnpacked, 'word_frequency-migration-report')).sort()) === '["MIGRATION.md"]', 'audit report ZIP contains only word_frequency-migration-report/MIGRATION.md');
      await js("document.querySelector('[value=strict]').click()");
    }
    if (lang !== 'en') {
      const localized = () => js(`!(/source file|blocked|requiring review|project issue|Nothing would|No Rust|Audit report|Converted\\./i.test(
        ['status','problems','out'].map(id => document.getElementById(id).textContent).join(' ')))`);
      check(!status.includes('source file') && await localized(), lang + ' localized rejection');
      await js("document.querySelector('[value=audit]').click()");
      check(await localized() && await js("document.querySelector('#status').textContent.includes('AnTT')"), lang + ' localized audit');
      check(await js("document.querySelector('#download').textContent") === reportDownloadLabels[lang], lang + ' audit download button says report ZIP');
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
    await send('Fetch.enable', { patterns: [{ urlPattern: '*/unrattle_wasm_bg.*wasm' }] });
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
  await js('window.__beforeReload = true');
  await send('Page.reload');
  await until('!window.__beforeReload && document.querySelector("#out").textContent.includes("count_words")', 'offline WASM reload');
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
  // Verify that the cached prebuilt recovery ZIP is byte-identical to Playground's live ZIP
  // and matches CLI output with outer word_frequency-rs/ directory.
  const fallback = await js(`fetch('pkg/word_frequency-rs.zip').then(r => r.arrayBuffer())
    .then(bytes => btoa(String.fromCharCode(...new Uint8Array(bytes))))`);
  const fallbackBytes = Buffer.from(fallback, 'base64');
  check(fallbackBytes.equals(fs.readFileSync(offlineZip)), 'prebuilt pkg/word_frequency-rs.zip is byte-identical to Playground live ZIP');
  const fallbackPath = path.join(download, 'fallback.zip');
  fs.writeFileSync(fallbackPath, fallbackBytes);
  const fallbackDir = path.join(download, 'fallback');
  check(spawnSync('unzip', ['-q', fallbackPath, '-d', fallbackDir]).status === 0, 'unpack cached recovery ZIP');
  const fallbackRoot = path.join(fallbackDir, 'word_frequency-rs');
  check(spawnSync('diff', ['-r', fallbackRoot, cliOut]).status === 0, 'prebuilt recovery ZIP contents match CLI output byte-for-byte');
  const fallbackRun = spawnSync('cargo', ['run', '--offline', '--quiet'], { cwd: fallbackRoot, encoding: 'utf8' });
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
  await js('window.__beforeReload = true');
  await send('Page.reload');
  await until("!window.__beforeReload && document.querySelector('#status.ok')", 'reload after skip');
  check(await js("document.querySelector('#update-banner').hidden === true"), 'skipped version stays hidden across reload');
  await send('Fetch.disable');
  ws.removeEventListener('message', onReleaseIntercept);

  // Built-in example edits stay in this tab (sessionStorage): kept across example
  // switches and reloads, flagged with a restrained indicator, reset in one click,
  // and kept separate from explicit example links.
  await send('Page.navigate', { url: url + '?lang=en&example=samples/structs_traits' });
  await until("document.querySelector('#status.ok') && document.querySelector('#example').value === 'samples/structs_traits' && document.getElementById('example-reset').hidden", 'built-in draft example');
  await js(`(() => { const a = document.getElementById('input'); a.value += '\\n// BUILTIN_LOCAL_DRAFT\\n'; a.dispatchEvent(new Event('input')); })()`);
  await until("document.querySelector('#example option[value=\\\"samples/structs_traits\\\"]')?.textContent.endsWith(' •') && !document.getElementById('example-reset').hidden && document.getElementById('draft-banner').hidden", 'built-in modified indicator without banner noise');
  check(await js("(() => { const b = document.getElementById('example-reset'); return b.textContent === 'Reset' && b.title.includes('this tab') && document.documentElement.scrollWidth <= innerWidth; })()"), 'built-in reset button is localized and causes no overflow');
  await js("(() => { const s = document.getElementById('example'); s.value = 'upstream/word_frequency'; s.dispatchEvent(new Event('change')); })()");
  await until("document.querySelector('#example').value === 'upstream/word_frequency' && document.getElementById('example-reset').hidden && !document.getElementById('input').value.includes('BUILTIN_LOCAL_DRAFT')", 'switch away from built-in draft');
  await js("(() => { const s = document.getElementById('example'); s.value = 'samples/structs_traits'; s.dispatchEvent(new Event('change')); })()");
  await until("document.querySelector('#example').value === 'samples/structs_traits' && document.getElementById('input').value.includes('BUILTIN_LOCAL_DRAFT') && !document.getElementById('example-reset').hidden", 'switch back restores built-in draft');
  check(await js("(sessionStorage.getItem('unrattle-tab-draft') || '').includes('BUILTIN_LOCAL_DRAFT') && !Object.keys(localStorage).some((k) => (localStorage.getItem(k) || '').includes('BUILTIN_LOCAL_DRAFT'))"), 'built-in draft lives in sessionStorage only');
  await js('window.__beforeReload = true');
  await send('Page.reload');
  await until("!window.__beforeReload && document.querySelector('#status.ok') && document.getElementById('input').value.includes('BUILTIN_LOCAL_DRAFT') && !document.getElementById('example-reset').hidden", 'built-in draft survives reload');
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/modules'; s.dispatchEvent(new Event('change')); })()`);
  await until("document.querySelector('#example').value === 'samples/modules' && document.querySelector('#status.ok')", 'switch to second built-in example');
  await js(`(() => { const a = document.getElementById('input'); a.value += '\\n// SECOND_BUILTIN_DRAFT\\n'; a.dispatchEvent(new Event('input')); })()`);
  await until("document.querySelector('#example option[value=\\\"samples/modules\\\"]')?.textContent.endsWith(' •')", 'second built-in draft flagged');
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/structs_traits'; s.dispatchEvent(new Event('change')); })()`);
  await until("document.getElementById('input').value.includes('BUILTIN_LOCAL_DRAFT')", 'first built-in draft still present');
  await js("document.getElementById('example-reset').click()");
  await until("document.querySelector('#status.ok') && !document.getElementById('input').value.includes('BUILTIN_LOCAL_DRAFT') && document.getElementById('example-reset').hidden && !document.querySelector('#example option[value=\\\"samples/structs_traits\\\"]').textContent.includes('•')", 'one-click reset restores pristine built-in source');
  check(await js("document.querySelector('#example option[value=\\\"samples/modules\\\"]').textContent.endsWith(' •') && (sessionStorage.getItem('unrattle-tab-draft') || '').includes('SECOND_BUILTIN_DRAFT')"), 'reset leaves other built-in drafts intact');
  await js(`(() => { const s = document.getElementById('example'); s.value = 'samples/modules'; s.dispatchEvent(new Event('change')); })()`);
  await until("document.getElementById('input').value.includes('SECOND_BUILTIN_DRAFT')", 'second built-in draft restored');
  await js("document.getElementById('example-reset').click()");
  await until("document.querySelector('#status.ok') && !document.getElementById('input').value.includes('SECOND_BUILTIN_DRAFT') && !sessionStorage.getItem('unrattle-tab-draft')", 'resetting last built-in draft clears tab snapshot');
  await js(`(() => { const a = document.getElementById('input'); a.value += '\\n// NOT_ON_CLEAN_NAV\\n'; a.dispatchEvent(new Event('input')); })()`);
  await send('Page.navigate', { url: url + '?lang=en&example=samples/modules' });
  await until("document.querySelector('#status.ok') && document.querySelector('#example').value === 'samples/modules' && !document.getElementById('input').value.includes('NOT_ON_CLEAN_NAV') && document.getElementById('example-reset').hidden && document.getElementById('draft-banner').hidden", 'clean ?example= navigation starts from pristine source');

  await send('Page.navigate', { url: url + '?lang=en' });
  await until("document.querySelector('#status.ok') && document.getElementById('input').value.includes('NOT_ON_CLEAN_NAV') && !document.getElementById('draft-banner').hidden", 'plain return recovers the draft from before the explicit link');
  await js("document.getElementById('draft-reset').click()");

  // Two tabs in the same browser profile editing the same example isolate drafts across reloads.
  await send('Page.navigate', { url: url + '?lang=en' });
  await until("document.querySelector('#status.ok') && document.querySelector('#example').value === 'samples/structs_traits'", 'tab1 structs_traits');
  const portLine = fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').trim().split(/\r?\n/)[0];
  const createdTab = await send('Target.createTarget', { url: url + '?lang=en' });
  const tabTargets = await (await fetch(`http://127.0.0.1:${portLine}/json/list`)).json();
  const tab2Target = tabTargets.find((t) => t.id === createdTab.result.targetId);
  check(!!tab2Target?.webSocketDebuggerUrl, 'opened second tab in same profile');
  const ws2 = await new Promise((resolve, reject) => {
    const s = new WebSocket(tab2Target.webSocketDebuggerUrl);
    s.addEventListener('open', () => resolve(s));
    s.addEventListener('error', reject);
  });
  let id2 = 0;
  const pend2 = new Map();
  const send2 = (method, params = {}) => new Promise((resolve, reject) => {
    pend2.set(++id2, { resolve, reject });
    ws2.send(JSON.stringify({ id: id2, method, params }));
  });
  ws2.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (pend2.has(m.id)) { pend2.get(m.id).resolve(m); pend2.delete(m.id); }
  });
  const js2 = async (expr) => {
    const r = await send2('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    if (r.error) throw new Error(r.error.message);
    if (r.result.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description);
    return r.result.result.value;
  };
  const until2 = async (expr, what) => {
    for (let i = 0; i < 150; i++) {
      try { if (await js2(expr)) return; } catch {}
      await sleep(100);
    }
    throw new Error('timed out waiting for ' + what);
  };
  try {
    await send2('Runtime.enable');
    await send2('Page.enable');
    await until2("document.querySelector('#status.ok') && document.querySelector('#example').value === 'samples/structs_traits'", 'tab2 structs_traits');
    await js(`(() => { const a = document.getElementById('input'); a.value += '\\n// TAB1_ISOLATED_EDIT\\n'; a.dispatchEvent(new Event('input')); })()`);
    await js2(`(() => { const a = document.getElementById('input'); a.value += '\\n// TAB2_ISOLATED_EDIT\\n'; a.dispatchEvent(new Event('input')); })()`);
    await sleep(150);
    await js('window.__beforeReload = true');
    await send('Page.reload');
    await until("!window.__beforeReload && document.querySelector('#status.ok') && document.getElementById('input').value.includes('TAB1_ISOLATED_EDIT')", 'tab1 draft restored on reload');
    check(await js("!document.getElementById('input').value.includes('TAB2_ISOLATED_EDIT') && !document.getElementById('draft-banner').hidden"), 'tab1 reload keeps own draft with notice');
    await js2('window.__beforeReload = true');
    await send2('Page.reload');
    await until2("!window.__beforeReload && document.querySelector('#status.ok') && document.getElementById('input').value.includes('TAB2_ISOLATED_EDIT')", 'tab2 draft restored on reload');
    check(await js2("!document.getElementById('input').value.includes('TAB1_ISOLATED_EDIT') && !document.getElementById('draft-banner').hidden"), 'tab2 reload keeps own draft with notice');
    await js("document.getElementById('draft-reset').click()");
    await until("document.querySelector('#status.ok') && !document.getElementById('input').value.includes('TAB1_ISOLATED_EDIT') && document.getElementById('draft-banner').hidden", 'draft reset restores original');
  } finally {
    ws2.close();
    await send('Target.closeTarget', { targetId: createdTab.result.targetId }).catch(() => {});
  }

  // Korean UI + Chinese/space ZIP import -> download preserves Unicode filenames & content.
  await send('Page.navigate', { url: url + '?lang=ko' });
  await until("document.querySelector('#status.ok') && document.documentElement.lang === 'ko'", 'ko playground');
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const bytes = zip([['中文 项目/src/你好 世界.rt', '#![dialect(Rust)]\\nfn main() { println!("你好 世界"); }\\n']]);
    const transfer = new DataTransfer();
    transfer.items.add(new File([bytes], '中文 项目.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#status.ok') && document.getElementById('out').textContent.includes('你好 世界')", 'ko unicode zip converted');
  const unicodeDl = path.join(download, '中文 项目-rs.zip');
  fs.rmSync(unicodeDl, { force: true });
  await js("document.getElementById('download').click()");
  for (let i = 0; i < 60 && !fs.existsSync(unicodeDl); i++) await sleep(100);
  check(fs.existsSync(unicodeDl), 'downloads Unicode + space named ZIP');
  const unicodeUnpacked = path.join(download, 'unicode-unpacked');
  fs.rmSync(unicodeUnpacked, { recursive: true, force: true });
  check(spawnSync('unzip', ['-q', unicodeDl, '-d', unicodeUnpacked]).status === 0, 'unzips Unicode + space ZIP cleanly');
  const unicodeProject = path.join(unicodeUnpacked, '中文 项目-rs');
  check(fs.readFileSync(path.join(unicodeProject, 'src/你好 世界.rs'), 'utf8').includes('println!("你好 世界")'), 'Unicode + space source file preserved');
  const unicodeRun = spawnSync('cargo', ['run', '--offline', '--quiet'], { cwd: unicodeProject, encoding: 'utf8' });
  check(unicodeRun.status === 0 && unicodeRun.stdout.trim() === '你好 世界', 'offline cargo run works for Unicode + space project');

  // Local #[path = "./parts/table.in"] non-.rs target ZIP converts cleanly in Playground,
  // and project-level issues (e.g. missing entry) appear in #problems and open MIGRATION.md on click.
  await send('Page.navigate', { url: url + '?lang=en' });
  await until("document.querySelector('#status.ok') && document.documentElement.lang === 'en'", 'en playground for path/problem checks');
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const bytes = zip([
      ['table_proj/src/main.rs', '#[path = "./parts/table.in"]\\nmod table;\\nfn main() { println!("{}", table::N); }\\n'],
      ['table_proj/src/parts/table.in', 'pub const N: u32 = 42;\\n'],
    ]);
    const transfer = new DataTransfer();
    transfer.items.add(new File([bytes], 'table_proj.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#status.ok') && document.getElementById('out').textContent.includes('pub const N: u32 = 42')", 'non-.rs #[path] ZIP converts in Playground');
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const bytes = zip([
      ['no_entry/a.rt', '#![dialect(Rust)]\\npub fn a() {}\\n'],
      ['no_entry/b.rt', '#![dialect(Rust)]\\npub fn b() {}\\n'],
    ]);
    const transfer = new DataTransfer();
    transfer.items.add(new File([bytes], 'no_entry.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until("document.querySelector('#status.bad') && document.querySelector('#problems li')", 'missing-entry project issue shown in #problems');
  check(await js("document.getElementById('status').textContent.includes('Blocked (1)') && document.getElementById('out-gutter').hidden"), 'missing-entry reports Blocked (1) and hides Rust line gutter');
  await js("document.querySelector('#problems li').click()");
  await until("document.getElementById('tab-report').getAttribute('aria-pressed') === 'true' && document.getElementById('out').textContent.includes('conventional main/lib entry')", 'clicking non-file problem opens MIGRATION.md');

  // Exercise the picker and the mobile source/Rust panes with real conversions.
  await send('Emulation.setDeviceMetricsOverride', { width: 320, height: 640, deviceScaleFactor: 1, mobile: true });
  const pick = expression => js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(${expression});
    const picker = document.getElementById('single');
    picker.files = transfer.files;
    picker.dispatchEvent(new Event('change'));
  })()`);
  await js("document.querySelector('input[value=checked]').click()");
  await pick(`new File([zip([
    ['src/main.rt', '#![dialect(Rust)]\\nmod 数学;\\nfn main() -> u8 { 0 }\\n'],
    ['src/数学.rt', 'pub fn x() {}\\n'],
  ])], 'paths.zip')`);
  await until("document.querySelector('#status.ok') && document.querySelector('#file').value === 'src/main.rt'", 'path insertion project');
  await js("document.querySelector('#readiness-reviews').click(); document.querySelector('#problems li[data-line=\"3\"]').click()");
  const highlighted = (src, out) => `document.querySelector('#problems li.selected')?.dataset.line === '${src}' &&
    document.querySelector('#highlight .jump-target')?.dataset.line === '${src}' &&
    document.querySelector('#gutter .jump-target')?.dataset.line === '${src}' &&
    document.querySelector('#generated').value === 'main.rs' &&
    document.querySelector('#out .out-jump-target')?.dataset.line === '${out}' &&
    document.querySelector('#out .out-jump-target').textContent.includes('ExitCode') &&
    document.querySelector('#out-gutter .jump-target')?.dataset.line === '${out}'`;
  await until("document.querySelector('main').dataset.view === 'source' && document.querySelector('#highlight .jump-target')?.dataset.line === '3'", 'mobile diagnostic opens source');
  await js("document.querySelector('#tab-rust').click()");
  await until(highlighted(3, 5), 'mobile Rust pane restores mapped output and gutter highlights');
  await js(`(() => {
    const input = document.querySelector('#input');
    input.value = '// edited\\n' + input.value;
    input.dispatchEvent(new Event('input'));
  })()`);
  await until(highlighted(4, 6), 'editing before the diagnostic remaps source and output highlights');
  await js("document.querySelector('#tab-rust').click()");
  check(await js(highlighted(4, 6)), 'repainting Rust retains both highlights');

  await pick(`new File(['#![dialect(Rust)]\\nfn main() { /* 中文😀xxxxx */ unsafe { std::ptr::read(&5); } /* ' +
    'x'.repeat(1015) + ' */ }\\n'], 'long' + 'z'.repeat(160) + '.rt')`);
  await until("document.querySelector('#problems li[data-line=\"2\"]')", 'long Unicode diagnostic');
  check(await js(`(() => {
    const panel = document.querySelector('#problems');
    return panel.clientWidth > 0 && panel.scrollWidth === panel.clientWidth && document.documentElement.scrollWidth <= innerWidth;
  })()`), 'long diagnostic wraps at 320px');
  await js("document.querySelector('#problems li[data-line=\"2\"]').click()");
  await until("document.querySelector('#input').selectionStart === 46 && document.querySelector('#input').value.slice(46, 52) === 'unsafe'", 'Unicode scalar column maps to UTF-16 offset 46');

  const same = suffix => pick(`new File(['#![dialect(Rust)]\\nfn main() {}\\n// ${suffix}\\n'], 'same.rt')`);
  await same('original');
  await until("document.querySelector('#input').value.includes('// original')", 'first same.rt import');
  await js(`(() => {
    const input = document.querySelector('#input');
    input.value += '// unsaved\\n';
    input.dispatchEvent(new Event('input'));
    window.confirm = message => { window.promptText = message; return false; };
  })()`);
  await same('replacement');
  await until("window.promptText?.includes('same.rt') && document.querySelector('#cancel').hidden", 'same-name import asks before replacing');
  const kept = "document.querySelector('#input').value.includes('// unsaved') && !document.querySelector('#input').value.includes('// replacement')";
  check(await js(kept), 'cancelling a replacement keeps unsaved edits');
  for (const [file, message] of [
    ["new File(['\\n'.repeat(67), new Uint8Array([255])], 'bad.rt')", 'bad.rt:68 has invalid UTF-8. Re-save'],
    ["new File([zip([['src/main.rt', 'a'], ['src/main.rt', 'b']])], 'dup.zip')", 'src/main.rt occurs more than once. Remove or rename'],
    ["new File([zip([['src/main.rt', 'a'], ['src/Main.rt', 'b']])], 'case.zip')", 'src/Main.rt collides with src/main.rt'],
    ["new File([zip([['../escape.rt', 'fn main() {}']])], 'trav.zip')", '../escape.rt uses an unsafe path'],
    ["new File([zip([['C:\\\\evil.rt', 'fn main() {}']])], 'drive.zip')", 'C:\\evil.rt uses an unsafe path'],
    ["new File([zip([['d/'.repeat(257) + 'main.rt', 'fn main() {}']])], 'deep.zip')", 'exceeds the maximum folder nesting depth (256 levels)'],
    ["new File([zip([])], 'empty.zip')", 'empty.zip is empty'],
    ["new File([zip([['README.md', '# hi'], ['logo.png', 'PNG']])], 'nosrc.zip')", 'No .rt or .rs source files found in nosrc.zip (2 non-source'],
    ["new File([new Uint8Array(16779383)], 'huge.zip')", 'huge.zip exceeds the ZIP limit (16 MiB). Remove files or split'],
    ["new File([new TextEncoder().encode('not a valid zip')], 'broken.zip')", 'Could not read broken.zip: the ZIP archive is corrupted, unsafe, or unsupported.'],
  ]) {
    await pick(file);
    await until(`document.querySelector('#status.bad')?.textContent.includes(${JSON.stringify(message)})`, message);
    check(await js(kept), 'failed import preserves the current editor');
  }

  // Item 184 i18n guard: corrupted/invalid/boundary ZIP errors stay strictly localized across all 8 languages.
  check(await js(`(async () => {
    const { TEXT } = await import(window.__urModule('messages'));
    const langs = Object.keys(TEXT);
    const keys = ['badZip', 'unsafePath', 'pathDepth', 'caseCollision', 'zipBomb', 'emptyZip', 'noSourceFiles', 'importCancelled', 'importSummary', 'importSummarySkipped', 'importRootStripped', 'prevDiagnostic', 'nextDiagnostic', 'githubTreeTooLarge', 'readingTree', 'readingTreeBytes', 'readingTreeProgress'];
    return langs.length === 8 && langs.every((l) => keys.every((k) => typeof TEXT[l][k] === 'string' && TEXT[l][k].length > 0) && (l === 'en' || !TEXT[l].badZip.includes('Unsafe, oversized')));
  })()`), 'all 8 languages define localized import boundary & stepper messages');
  for (const [lang, expected] of [
    ['zh-CN', '无法读取 broken.zip：ZIP 压缩包已损坏'],
    ['ja', 'broken.zip を読み込めませんでした。ZIP アーカイブが破損'],
    ['en', 'Could not read broken.zip: the ZIP archive is corrupted, unsafe, or unsupported.'],
  ]) {
    await js(`(() => { const s = document.getElementById('lang'); s.value = ${JSON.stringify(lang)}; s.dispatchEvent(new Event('change')); })()`);
    await until(`document.documentElement.lang === ${JSON.stringify(lang)}`, `switch to ${lang} for corrupted ZIP check`);
    await pick("new File([new TextEncoder().encode('not a valid zip')], 'broken.zip')");
    await until(`document.querySelector('#status.bad')?.textContent.includes(${JSON.stringify(expected)})`, `${lang} corrupted ZIP localized error`);
    if (lang !== 'en') {
      check(await js(`(() => {
        const msg = document.querySelector('#status.bad')?.textContent || '';
        return !msg.includes('Unsafe, oversized') && !msg.includes('unsupported ZIP') && !msg.includes(' · ');
      })()`), `${lang} corrupted ZIP error leaks zero trailing English text`);
    }
  }
  await send('Page.reload');
  await until("!document.querySelector('#draft-banner')?.hidden && " + kept, 'draft restored after cancelled and failed imports');
  await same('replacement');
  await until("document.querySelector('#input').value.includes('// replacement')", 'confirmed replacement succeeds');

  // Windows-backslash ZIP with skipped non-source files + __MACOSX strips wrapper folder and shows #import-banner.
  await js(`window.confirm = () => true;`);
  await pick(`new File([zip([
    ['win_app\\\\src\\\\main.rt', '#![dialect(Rust)]\\nmod util;\\nfn main() { println!("{}", util::v()); }\\n'],
    ['win_app\\\\src\\\\util.rt', 'pub fn v() -> u8 { 7 }\\n'],
    ['win_app\\\\README.md', '# notes\\n'],
    ['__MACOSX/win_app/src/._main.rt', 'appledouble'],
  ])], 'win_app.zip')`);
  await until("document.querySelector('#status.ok') && !document.getElementById('import-banner').hidden && document.getElementById('import-banner-message').textContent.includes('win_app.zip') && document.getElementById('file').value === 'src/main.rt'", 'Windows-backslash ZIP converts and shows import summary banner');
  check(await js(`(() => {
    const text = document.getElementById('import-banner-message').textContent;
    return text.includes('2') && text.includes('win_app.zip') && text.includes('win_app/') && document.getElementById('file').value === 'src/main.rt' && document.documentElement.scrollWidth <= innerWidth;
  })()`), 'import summary banner reports imported/skipped counts and stripped wrapper without 320px overflow');
  await js("document.getElementById('import-banner-dismiss').click()");
  check(await js("document.getElementById('import-banner').hidden"), 'dismissing import banner hides it cleanly');

  // Imported project draft slot: switching #example mid-conversion keeps unsaved imported edits,
  // persists across reload, confirms before overwriting on re-import, and offers a switch-back entry.
  await pick(`new File(['#![dialect(Rust)]\\nfn main() { println!("imported"); }\\n'], 'main.rt')`);
  await until("document.querySelector('#input').value.includes('imported') && document.querySelector('#example').value === ''", 'main.rt imported for D1 check');
  await js(`(() => {
    const input = document.querySelector('#input');
    input.value += '// D1_IMPORTED_DRAFT_MARKER\\n';
    input.dispatchEvent(new Event('input'));
    const ex = document.querySelector('#example');
    ex.value = 'upstream/word_frequency';
    ex.dispatchEvent(new Event('change'));
  })()`);
  await until("document.querySelector('#example').value === 'upstream/word_frequency' && document.querySelector('#out').textContent.includes('count_words')", 'switched from edited import to word_frequency');
  check(await js(`(() => {
    const opt = document.querySelector('#example option[value=""]');
    const raw = sessionStorage.getItem('unrattle-tab-draft') || '';
    return !!opt && opt.textContent.includes('Imported draft') && opt.textContent.includes('main.rt')
      && raw.includes('D1_IMPORTED_DRAFT_MARKER') && !document.querySelector('#out').textContent.includes('D1_IMPORTED_DRAFT_MARKER');
  })()`), 'switching example preserves imported draft in sessionStorage and dropdown without output bleed');
  await js(`window.confirm = message => { window.__d1Prompt = message; return false; };`);
  await pick(`new File(['#![dialect(Rust)]\\nfn main() { println!("overwrite"); }\\n'], 'main.rt')`);
  await until("window.__d1Prompt?.includes('main.rt') && document.querySelector('#cancel').hidden", 're-importing same-name file from example asks before overwriting dirty imported draft');
  await send('Page.reload');
  await until("!document.querySelector('#draft-banner').hidden && document.querySelector('#example').value === 'upstream/word_frequency' && !!document.querySelector('#example option[value=\"\"]')", 'reload preserves imported draft entry while on built-in example');
  await js(`(() => { const ex = document.querySelector('#example'); ex.value = ''; ex.dispatchEvent(new Event('change')); })()`);
  await until("document.querySelector('#example').value === '' && document.querySelector('#input').value.includes('D1_IMPORTED_DRAFT_MARKER') && document.querySelector('#out').textContent.includes('D1_IMPORTED_DRAFT_MARKER')", 'switching back restores imported draft after reload');
  await js("document.getElementById('draft-reset').click()");
  await until("document.querySelector('#status.ok') && !document.querySelector('#example option[value=\"\"]')", 'draft reset clears saved imported draft entry');

  // Prototype-key hardening (`Object.hasOwn`): URL hash with `c: "toString"` or
  // synthetic file chip with prototype key must fall back safely without leaking Object.prototype.
  const protoPayload = Buffer.from(JSON.stringify({
    v: 1, m: 'strict', d: false, n: 'proto', b: null,
    f: { 'main.rt': '#![dialect(Rust)]\nfn main() { println!("proto_safe"); }\n' },
    c: 'toString',
  })).toString('base64url');
  await js(`location.hash = '#code=${protoPayload}'`);
  await until("document.querySelector('#input').value.includes('proto_safe') && !document.querySelector('#input').value.includes('[native code]')", 'URL hash with prototype current key falls back safely to own file');
  check(await js(`(() => {
    const chip = document.createElement('button');
    chip.type = 'button';
    chip.dataset.file = 'constructor';
    document.getElementById('file-list').appendChild(chip);
    chip.click();
    chip.remove();
    return document.getElementById('input').value.includes('proto_safe')
      && !document.getElementById('input').value.includes('[native code]');
  })()`), 'prototype-key file chip click is ignored by Object.hasOwn guard');
  await js("history.replaceState(null, '', location.pathname + location.search)");

  // Multi-crate sessionStorage draft with prototype `current` ("toString") and non-string
  // file entry must sanitize on reload and switch crates without throwing or leaking native code.
  await js(`(() => {
    const draft = {
      v: 1,
      example: null,
      mode: 'strict',
      directory: true,
      name: 'crate_a',
      build: null,
      files: { 'src/main.rt': '#![dialect(Rust)]\\nfn main() { println!("crate_a_ok"); }\\n' },
      current: 'src/main.rt',
      drafts: [],
      crates: [
        {
          id: 'crate_a',
          name: 'crate_a',
          directory: true,
          build: null,
          files: { 'src/main.rt': '#![dialect(Rust)]\\nfn main() { println!("crate_a_ok"); }\\n' },
          current: 'src/main.rt',
        },
        {
          id: 'crate_b',
          name: 'crate_b',
          directory: true,
          build: null,
          files: {
            'src/main.rt': '#![dialect(Rust)]\\nfn main() { println!("crate_b_safe"); }\\n',
            'src/bad.rt': 12345,
          },
          current: 'toString',
        },
      ],
      crateIndex: 0,
      importedDirty: true,
    };
    sessionStorage.setItem('unrattle-tab-draft', JSON.stringify(draft));
  })()`);
  await send('Page.reload');
  await until("!document.querySelector('#crate').hidden && document.querySelector('#input').value.includes('crate_a_ok')", 'multi-crate tab draft restored on reload');
  await js(`(() => {
    const sel = document.querySelector('#crate');
    sel.value = '1';
    sel.dispatchEvent(new Event('change'));
  })()`);
  await until("document.querySelector('#input').value.includes('crate_b_safe') && document.querySelector('#out').textContent.includes('crate_b_safe')", 'switching to crate with prototype current falls back safely');
  check(await js(`(() => {
    const val = document.querySelector('#input').value;
    const opts = [...document.querySelectorAll('#file option')].map(o => o.value);
    return val.includes('crate_b_safe') && !val.includes('[native code]') && !opts.includes('src/bad.rt');
  })()`), 'multi-crate draft sanitizes prototype current and non-string file values');
  await js("document.getElementById('draft-reset').click()");
  await until("document.querySelector('#status.ok') && document.querySelector('#crate').hidden", 'draft reset clears multi-crate prototype test state');

  // 11. Draft > 256 KiB cap: non-destructive preservation of prior valid storage, ZIP download, and clean recovery.
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("SMALL_VALID_SAVED_DRAFT"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`(sessionStorage.getItem('unrattle-tab-draft') || '').includes('SMALL_VALID_SAVED_DRAFT') && document.getElementById('draft-banner').hidden`, 'small draft persisted before 256 KiB test');
  await js(`(() => {
    const a = document.getElementById('input');
    const pad = '// ' + 'a'.repeat(270 * 1024) + '\\n';
    a.value = '#![dialect(Rust)]\\n' + pad + 'fn main() { println!("OVER_256K_MARKER"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`!document.getElementById('draft-banner').hidden && document.getElementById('draft-banner').classList.contains('warn') && !document.getElementById('draft-save').hidden && document.getElementById('draft-message').textContent.includes('256 KiB')`, 'over-256 KiB cap shows non-destructive localized notice');
  await until(`document.getElementById('out').textContent.includes('OVER_256K_MARKER') && document.querySelector('#status.ok')`, 'over-256 KiB draft converts cleanly in memory');
  check(await js(`(sessionStorage.getItem('unrattle-tab-draft') || '').includes('SMALL_VALID_SAVED_DRAFT')`), 'over-256 KiB edit preserves prior valid sessionStorage without wiping or corrupting it');
  check(await js(`(() => { const ev = new Event('beforeunload', { cancelable: true }); window.dispatchEvent(ev); return ev.defaultPrevented; })()`), 'over-256 KiB draft arms beforeunload');
  await js("document.getElementById('draft-dismiss').click()");
  check(await js("document.getElementById('draft-banner').hidden"), 'dismiss hides 256 KiB warning');
  // Shrink back under 256 KiB -> recovers auto-save and resets dismissed state.
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("RECOVERED_UNDER_256K"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`(sessionStorage.getItem('unrattle-tab-draft') || '').includes('RECOVERED_UNDER_256K') && document.getElementById('draft-banner').hidden`, 'shrinking draft under 256 KiB restores auto-save');
  check(await js(`(() => { const ev = new Event('beforeunload', { cancelable: true }); window.dispatchEvent(ev); return !ev.defaultPrevented; })()`), 'beforeunload disarms after shrinking under 256 KiB');
  // Exceed 256 KiB a second time -> banner re-appears because dismiss flag cleared on recovery.
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\n// ' + 'b'.repeat(270 * 1024) + '\\nfn main() {}\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`!document.getElementById('draft-banner').hidden && document.getElementById('draft-message').textContent.includes('256 KiB')`, 're-exceeding 256 KiB after recovery re-displays warning');
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("BEFORE_QUOTA_VALID"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`(sessionStorage.getItem('unrattle-tab-draft') || '').includes('BEFORE_QUOTA_VALID') && document.getElementById('draft-banner').hidden`, 'valid draft saved prior to mid-session QuotaExceededError');

  // 12. Mid-session QuotaExceededError: non-destructive preservation of prior storage + clean recovery.
  await js(`(() => {
    window.__origSetItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function() {
      throw new DOMException('QuotaExceededError', 'QuotaExceededError');
    };
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("DURING_QUOTA_EDIT"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`!document.getElementById('draft-banner').hidden && document.getElementById('draft-banner').classList.contains('warn') && document.getElementById('out').textContent.includes('DURING_QUOTA_EDIT')`, 'mid-session QuotaExceededError shows warning while keeping edits convertible');
  check(await js(`(sessionStorage.getItem('unrattle-tab-draft') || '').includes('BEFORE_QUOTA_VALID')`), 'QuotaExceededError does not wipe or corrupt prior valid sessionStorage');
  await js(`(() => {
    Storage.prototype.setItem = window.__origSetItem;
    delete window.__origSetItem;
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("AFTER_QUOTA_RECOVERED"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`(sessionStorage.getItem('unrattle-tab-draft') || '').includes('AFTER_QUOTA_RECOVERED') && document.getElementById('out').textContent.includes('AFTER_QUOTA_RECOVERED') && document.getElementById('draft-banner').hidden`, 'auto-save recovers cleanly once QuotaExceededError clears');

  // 13. GitHub API 403 / 429 rate-limit recovery: preserves active draft and supports immediate retry without reload.
  const ghRateLimitTree = 'https://api.github.com/repos/acme/ratelimit/git/trees/main%3Asub?recursive=1';
  const ghRateLimitRaw = 'https://raw.githubusercontent.com/acme/ratelimit/main/sub/src/main.rt';
  const ghRawBody = '#![dialect(Rust)]\nfn main() { println!("GH_RETRY_SUCCEEDED"); }\n';
  let ghStep = 0;
  const onGhRateLimit = (e) => {
    const { method, params } = JSON.parse(e.data);
    if (method !== 'Fetch.requestPaused') return;
    if (params.request.url === ghRateLimitTree) {
      ghStep++;
      if (ghStep === 1) {
        const resetEpoch = String(Math.floor(Date.now() / 1000) + 300);
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 403,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Access-Control-Expose-Headers', value: 'X-RateLimit-Remaining, X-RateLimit-Reset, Retry-After' },
            { name: 'Content-Type', value: 'application/json' },
            { name: 'X-RateLimit-Remaining', value: '0' },
            { name: 'X-RateLimit-Reset', value: resetEpoch },
          ],
          body: Buffer.from('{"message":"API rate limit exceeded"}').toString('base64'),
        });
      } else if (ghStep === 2) {
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 429,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Access-Control-Expose-Headers', value: 'X-RateLimit-Remaining, X-RateLimit-Reset, Retry-After' },
            { name: 'Retry-After', value: '45' },
          ],
          body: Buffer.from('Too Many Requests').toString('base64'),
        });
      } else {
        const treeJson = JSON.stringify({
          truncated: false,
          tree: [{ path: 'src/main.rt', mode: '100644', type: 'blob', size: Buffer.byteLength(ghRawBody) }],
        });
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 200,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Content-Type', value: 'application/json' },
          ],
          body: Buffer.from(treeJson).toString('base64'),
        });
      }
    } else if (params.request.url === ghRateLimitRaw) {
      send('Fetch.fulfillRequest', {
        requestId: params.requestId,
        responseCode: 200,
        responseHeaders: [{ name: 'Access-Control-Allow-Origin', value: '*' }],
        body: Buffer.from(ghRawBody).toString('base64'),
      });
    }
  };
  ws.addEventListener('message', onGhRateLimit);
  await send('Fetch.enable', { patterns: [{ urlPattern: ghRateLimitTree }, { urlPattern: ghRateLimitRaw }] });
  await js(`(() => {
    document.getElementById('import-tools').open = true;
    document.getElementById('url').value = 'https://github.com/acme/ratelimit/tree/main/sub';
    document.getElementById('imports').requestSubmit();
  })()`);
  await until(`document.querySelector('#status.bad')?.textContent.includes('HTTP 403') && document.querySelector('#status.bad')?.textContent.includes('min') && document.getElementById('progress').hidden`, 'GitHub 403 rate limit surfaces wait hint and actionable workaround');
  check(await js(`document.getElementById('input').value.includes('AFTER_QUOTA_RECOVERED') && document.querySelector('#status.bad').textContent.includes('GITHUB_TOKEN')`), 'GitHub 403 preserves active draft intact');
  // Second attempt returns HTTP 429 with Retry-After: 45s.
  await js("document.getElementById('imports').requestSubmit()");
  await until(`document.querySelector('#status.bad')?.textContent.includes('HTTP 429') && document.querySelector('#status.bad')?.textContent.includes('45s') && document.getElementById('progress').hidden`, 'GitHub 429 Retry-After surfaces exact wait hint');
  check(await js(`document.getElementById('input').value.includes('AFTER_QUOTA_RECOVERED')`), 'GitHub 429 preserves active draft intact');
  // Immediate retry succeeds without reloading the page.
  await js("document.getElementById('imports').requestSubmit()");
  await until(`document.querySelector('#status.ok') && document.getElementById('out').textContent.includes('GH_RETRY_SUCCEEDED')`, 'immediate GitHub retry after 403/429 succeeds without reload');
  await send('Fetch.disable');
  ws.removeEventListener('message', onGhRateLimit);

  // 14. Oversized GitHub repository tree (with Content-Length, without Content-Length, and truncated: true)
  // gives actionable 8 MiB + /tree/<ref>/<subdir> + CLI guidance while preserving draft/URL and allowing subdir import.
  const ghHugeTree = 'https://api.github.com/repos/acme/huge/git/trees/HEAD?recursive=1';
  const ghSubTree = 'https://api.github.com/repos/acme/huge/git/trees/main%3Apkg%2Fsub?recursive=1';
  const ghSubRaw = 'https://raw.githubusercontent.com/acme/huge/main/pkg/sub/src/main.rt';
  const ghSubBody = '#![dialect(Rust)]\nfn main() { println!("SUBDIR_IMPORT_OK"); }\n';
  await js(`(() => {
    const a = document.getElementById('input');
    a.value = '#![dialect(Rust)]\\nfn main() { println!("OVERSIZED_TREE_DRAFT_KEEP"); }\\n';
    a.dispatchEvent(new Event('input'));
  })()`);
  await until(`document.getElementById('out').textContent.includes('OVERSIZED_TREE_DRAFT_KEEP')`, 'draft ready before oversized tree check');
  let hugeStep = 0;
  const onGhHuge = (e) => {
    const { method, params } = JSON.parse(e.data);
    if (method !== 'Fetch.requestPaused') return;
    if (params.request.url === ghHugeTree) {
      hugeStep++;
      if (hugeStep === 1) {
        // Case 1: Content-Length > 8 MiB — rejected immediately from headers without downloading body.
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 200,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Content-Type', value: 'application/json' },
            { name: 'Content-Length', value: String(19 * 1024 * 1024 + 54321) },
          ],
          body: '',
        });
      } else if (hugeStep === 2) {
        // Case 2: No Content-Length header, streamed body > 8 MiB.
        const hugePayload = Buffer.alloc(8 * 1024 * 1024 + 64, 0x20);
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 200,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Content-Type', value: 'application/json' },
          ],
          body: hugePayload.toString('base64'),
        });
      } else if (hugeStep === 3) {
        // Case 3: Content-Encoding: gzip with compressed Content-Length (~2.5 MiB < 8 MiB), decompressed > 8 MiB.
        // CDP Fetch.fulfillRequest delivers the decoded body stream directly while exposing response headers.
        const uncompressed = Buffer.alloc(8 * 1024 * 1024 + 4096, 0x20);
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 200,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Access-Control-Expose-Headers', value: 'Content-Encoding, Content-Length' },
            { name: 'Content-Type', value: 'application/json' },
            { name: 'Content-Encoding', value: 'gzip' },
            { name: 'Content-Length', value: String(Math.round(2.5 * 1024 * 1024)) },
          ],
          body: uncompressed.toString('base64'),
        });
      } else {
        // Case 4: GitHub Git Trees API truncated: true.
        send('Fetch.fulfillRequest', {
          requestId: params.requestId,
          responseCode: 200,
          responseHeaders: [
            { name: 'Access-Control-Allow-Origin', value: '*' },
            { name: 'Content-Type', value: 'application/json' },
          ],
          body: Buffer.from(JSON.stringify({ truncated: true, tree: [] })).toString('base64'),
        });
      }
    } else if (params.request.url === ghSubTree) {
      const treeJson = JSON.stringify({
        truncated: false,
        tree: [{ path: 'src/main.rt', mode: '100644', type: 'blob', size: Buffer.byteLength(ghSubBody) }],
      });
      send('Fetch.fulfillRequest', {
        requestId: params.requestId,
        responseCode: 200,
        responseHeaders: [
          { name: 'Access-Control-Allow-Origin', value: '*' },
          { name: 'Content-Type', value: 'application/json' },
          { name: 'Content-Length', value: String(Buffer.byteLength(treeJson)) },
        ],
        body: Buffer.from(treeJson).toString('base64'),
      });
    } else if (params.request.url === ghSubRaw) {
      send('Fetch.fulfillRequest', {
        requestId: params.requestId,
        responseCode: 200,
        responseHeaders: [{ name: 'Access-Control-Allow-Origin', value: '*' }],
        body: Buffer.from(ghSubBody).toString('base64'),
      });
    }
  };
  ws.addEventListener('message', onGhHuge);
  await send('Fetch.enable', { patterns: [{ urlPattern: ghHugeTree }, { urlPattern: ghSubTree }, { urlPattern: ghSubRaw }] });

  // Attempt 1: Content-Length > 8 MiB.
  await js(`(() => {
    document.getElementById('import-tools').open = true;
    document.getElementById('url').value = 'https://github.com/acme/huge';
    document.getElementById('imports').requestSubmit();
  })()`);
  await until(`document.querySelector('#status.bad')?.textContent.includes('8 MiB') && document.getElementById('progress').hidden`, 'oversized tree with Content-Length shows 8 MiB guidance');
  check(await js(`(() => {
    const s = document.querySelector('#status.bad')?.textContent || '';
    return s.includes('8 MiB') && !s.includes('1 MiB') && s.includes('/tree/<ref>/<subdir>')
      && s.includes('unrattle convert https://github.com/acme/huge')
      && document.getElementById('url').value === 'https://github.com/acme/huge'
      && document.getElementById('input').value.includes('OVERSIZED_TREE_DRAFT_KEEP')
      && document.getElementById('progress-text').hidden;
  })()`), 'oversized tree (Content-Length) shows CLI + subdir guidance and preserves URL and draft');

  // Attempt 2: Streamed body > 8 MiB without Content-Length (in-place retry).
  await js("document.getElementById('imports').requestSubmit()");
  await until(`document.querySelector('#status.bad')?.textContent.includes('8 MiB') && document.getElementById('progress').hidden`, 'oversized tree without Content-Length shows 8 MiB guidance');
  check(await js(`(() => {
    const s = document.querySelector('#status.bad')?.textContent || '';
    return s.includes('8 MiB') && !s.includes('1 MiB') && s.includes('/tree/<ref>/<subdir>')
      && s.includes('unrattle convert https://github.com/acme/huge')
      && document.getElementById('url').value === 'https://github.com/acme/huge'
      && document.getElementById('input').value.includes('OVERSIZED_TREE_DRAFT_KEEP');
  })()`), 'oversized tree (no Content-Length) shows CLI + subdir guidance and preserves URL and draft');

  // Attempt 3: Content-Encoding: gzip with compressed Content-Length (~2.5 MiB) and > 8 MiB decompressed body.
  // Re-chunk the CDP-fulfilled response into 1 MiB chunks while preserving the exact browser Response headers
  // so progress updates exercise every step past 2.5 MiB up to 8.0 MiB.
  await js(`(() => {
    const bar = document.getElementById('progress');
    const label = document.getElementById('progress-text');
    const log = window.__gzipTreeLog = { hadDeterminate: false, hadSlash: false, labels: [] };
    const record = (records) => {
      if (!bar.hidden && bar.hasAttribute('value')) log.hadDeterminate = true;
      for (const r of records) {
        if (r.type === 'attributes' && r.attributeName === 'value' && (r.oldValue !== null || bar.hasAttribute('value'))) {
          log.hadDeterminate = true;
        }
        if (r.type === 'attributes' && r.attributeName === 'aria-valuetext') {
          for (const v of [r.oldValue, bar.getAttribute('aria-valuetext')]) {
            if (!v) continue;
            if (v.includes('/')) log.hadSlash = true;
            log.labels.push(v);
          }
        }
        if (r.type === 'childList') {
          for (const node of r.addedNodes) {
            const txt = node.textContent || '';
            if (!txt) continue;
            if (txt.includes('/')) log.hadSlash = true;
            log.labels.push(txt);
          }
        }
      }
    };
    window.__gzipObs = new MutationObserver(record);
    window.__gzipObs.observe(bar, { attributes: true, attributeOldValue: true, attributeFilter: ['value', 'max', 'aria-valuetext', 'hidden'] });
    if (label) window.__gzipObs.observe(label, { childList: true, characterData: true, subtree: true });
    const origFetch = window.fetch;
    window.__restoreGzipFetch = () => { window.fetch = origFetch; };
    window.fetch = async (...args) => {
      const res = await origFetch(...args);
      if (String(args[0]) !== ${JSON.stringify(ghHugeTree)}) return res;
      window.fetch = origFetch;
      const full = new Uint8Array(await res.arrayBuffer());
      const chunkSize = 1024 * 1024;
      let offset = 0;
      const stream = new ReadableStream({
        pull(ctrl) {
          if (offset >= full.length) { ctrl.close(); return; }
          const end = Math.min(offset + chunkSize, full.length);
          ctrl.enqueue(full.subarray(offset, end));
          offset = end;
        },
      }, { highWaterMark: 0 });
      return new Response(stream, { status: res.status, headers: res.headers });
    };
    document.getElementById('imports').requestSubmit();
  })()`);
  await until(`document.querySelector('#status.bad')?.textContent.includes('8 MiB') && document.getElementById('progress').hidden`, 'gzip oversized tree shows 8 MiB guidance');
  check(await js(`(() => {
    window.__gzipObs?.disconnect();
    window.__restoreGzipFetch?.();
    const log = window.__gzipTreeLog;
    const s = document.querySelector('#status.bad')?.textContent || '';
    return !log.hadDeterminate && !log.hadSlash
      && log.labels.includes('1.0 MiB') && log.labels.includes('8.0 MiB')
      && s.includes('8 MiB') && !s.includes('1 MiB') && s.includes('/tree/<ref>/<subdir>')
      && s.includes('unrattle convert https://github.com/acme/huge')
      && document.getElementById('url').value === 'https://github.com/acme/huge'
      && document.getElementById('input').value.includes('OVERSIZED_TREE_DRAFT_KEEP');
  })()`), 'gzip oversized tree uses indeterminate progress + decompressed bytes (never compressed Content-Length denominator)');

  // Attempt 4: truncated: true in zh-CN verifies localized copy and accurate 8 MiB limit.
  await js(`(() => { const s = document.getElementById('lang'); s.value = 'zh-CN'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.documentElement.lang === 'zh-CN'`, 'switch to zh-CN for truncated tree check');
  await js("document.getElementById('imports').requestSubmit()");
  await until(`document.querySelector('#status.bad')?.textContent.includes('8 MiB') && document.getElementById('progress').hidden`, 'truncated tree shows localized zh-CN 8 MiB guidance');
  check(await js(`(() => {
    const s = document.querySelector('#status.bad')?.textContent || '';
    return s.includes('8 MiB') && !s.includes('1 MiB') && s.includes('/tree/<ref>/<子目录>')
      && s.includes('unrattle convert https://github.com/acme/huge')
      && document.getElementById('url').value === 'https://github.com/acme/huge'
      && document.getElementById('input').value.includes('OVERSIZED_TREE_DRAFT_KEEP');
  })()`), 'truncated tree shows zh-CN CLI + subdir guidance and preserves URL and draft');
  await js(`(() => { const s = document.getElementById('lang'); s.value = 'en'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.documentElement.lang === 'en'`, 'switch back to en after truncated tree check');

  // Attempt 4: Narrowing URL to /tree/<ref>/<subdir> succeeds immediately in place.
  await js(`(() => {
    document.getElementById('url').value = 'https://github.com/acme/huge/tree/main/pkg/sub';
    document.getElementById('imports').requestSubmit();
  })()`);
  await until(`document.querySelector('#status.ok') && document.getElementById('out').textContent.includes('SUBDIR_IMPORT_OK') && document.getElementById('progress').hidden`, 'narrowed /tree/<ref>/<subdir> link imports cleanly');
  await send('Fetch.disable');
  ws.removeEventListener('message', onGhHuge);

  // Run 10: Multi-module readiness summary (compatible + degraded runtime-only + multi-category
  // blockers), rule codes, category filter chips, 8-language completeness, and 320/390/1024/1440
  // light/dark zero-overflow & >=4.5:1 contrast.
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([
      ['mix/BUILD.bazel', 'program_test(name = "mix", debug_assertions = False, deps = ["//library/std"])\\n'],
      ['mix/specs/safety.antt', 'theorem safety : True\\n'],
      ['mix/src/main.rt', '#![dialect(Rust)]\\nmod clean;\\nmod audited;\\nmod missing_helper;\\nfn main() { let _ = clean::ready(); let _ = audited::compute(7); }\\n'],
      ['mix/src/clean.rs', 'pub fn ready() -> u32 { 42 }\\n'],
      ['mix/src/audited.rt', '#[total]\\n#[no_mangle]\\npub fn compute(x: u8) -> u8\\n    ensures { result ≡ specs.ok x }\\n{\\n    let raw = unsafe { x };\\n    ghost { let _ = raw; }\\n    raw\\n}\\n'],
    ])], 'multi-mixed.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until(`document.querySelector('#status.bad') && !document.getElementById('problem-filters').hidden && document.querySelectorAll('#problem-filters .cat-chip').length >= 5`, 'multi-module mixed ZIP renders category filter bar');
  check(await js(`!document.getElementById('readiness-compatible').hidden && document.getElementById('readiness-compatible').textContent.includes('1')`), 'multi-module mixed project displays clean compatible file pill');
  check(await js(`document.querySelectorAll('#problems li .entry-code').length >= 6 && document.querySelector('#problems li[data-code="UR3002"]') && document.querySelector('#problems li[data-code="UR2001"]') && document.querySelector('#problems li[data-code="UR4001"]')`), 'diagnostic items display stable URxxxx rule codes and categories');
  await js(`document.querySelector('#problem-filters .cat-chip[data-cat="unsafe"]').click()`);
  await until(`document.querySelectorAll('#problems li').length === 2 && [...document.querySelectorAll('#problems li')].every(li => li.dataset.category === 'unsafe')`, 'category chip filters diagnostics to unsafe items (UR3001 + UR3002)');
  await js(`document.querySelector('#problems li[data-code="UR3002"]').click()`);
  await until(`!document.getElementById('source-jump-bar').hidden && document.querySelector('#source-jump-bar .sjb-code')?.textContent === 'UR3002' && document.querySelector('#source-jump-bar .sjb-pos')?.textContent === '1/2'`, 'clicking filtered UR3002 shows code badge and filtered 1/2 stepper in source jump bar');
  await checkContrast(['#readiness-compatible', '#problem-filters .cat-chip', '#problems .entry-code', '#problems .entry-cat', '#source-jump-bar .sjb-code'], 'Run 10 readiness & category filter chips');
  await js(`document.querySelector('#problem-filters .cat-chip[data-cat="all"]').click()`);
  await until(`document.querySelectorAll('#problems li').length >= 7`, 'clicking All restores full blocker list');

  // Verify all 8 languages localize category chips and compatible/blocker labels cleanly.
  const expectedLangCompat = {
    en: 'clean', 'zh-CN': '兼容', 'zh-TW': '相容', ja: '正常',
    ko: '호환', es: 'Limpios', de: 'Bereit', fr: 'Prêts',
  };
  for (const [langCode, compatWord] of Object.entries(expectedLangCompat)) {
    await js(`(() => { const s = document.getElementById('lang'); s.value = ${JSON.stringify(langCode)}; s.dispatchEvent(new Event('change')); })()`);
    await until(`document.documentElement.lang === ${JSON.stringify(langCode)}`, `switch to ${langCode}`);
    check(await js(`document.getElementById('readiness-compatible').textContent.includes(${JSON.stringify(compatWord)}) && document.querySelectorAll('#problem-filters .cat-chip').length >= 5`), `${langCode} renders localized compatible pill (${compatWord}) and category filter chips`);
  }
  await js(`(() => { const s = document.getElementById('lang'); s.value = 'en'; s.dispatchEvent(new Event('change')); })()`);
  await until(`document.documentElement.lang === 'en'`, 'return to en after 8-language check');

  // Verify 320 / 390 / 1024 / 1440px x light/dark zero horizontal overflow with category filters open.
  for (const [w, h] of [[1440, 900], [1024, 768], [390, 844], [320, 640]]) {
    for (const scheme of ['light', 'dark']) {
      await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }, { name: 'prefers-reduced-motion', value: 'reduce' }] });
      await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 500 });
      await sleep(50);
      check(await js(`document.documentElement.scrollWidth <= innerWidth`), `multi-module readiness + category filters zero overflow at ${w}px ${scheme}`);
    }
  }
  await send('Emulation.setEmulatedMedia', { features: [] });
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 820, deviceScaleFactor: 1, mobile: false });

  // Drop a multi-module --checked crate and verify honest degraded runtime-only pill (UR2102).
  await js(`(() => { const r = document.querySelector('input[name=mode][value=checked]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
  await js(`(async () => {
    const { zip } = await import(window.__urModule('zip'));
    const transfer = new DataTransfer();
    transfer.items.add(new File([zip([
      ['chk/src/main.rt', '#![dialect(Rust)]\\nmod clean;\\n#[inline]\\nfn only_seven(x: u8) -> u8\\n    requires { x ≡ 7 }\\n    ensures { result ≡ 7 }\\n{ x }\\nfn main() -> u8 { u8::from(only_seven(7) != clean::SEVEN) }\\n'],
      ['chk/src/clean.rs', 'pub const SEVEN: u8 = 7;\\n'],
    ])], 'checked-multi.zip'));
    document.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, cancelable: true }));
  })()`);
  await until(`document.querySelector('#status.ok') && !document.getElementById('readiness-degraded').hidden && document.getElementById('readiness-degraded').textContent.includes('2')`, 'checked multi-module ZIP shows 2 degraded runtime-only checks pill');
  await js(`document.getElementById('readiness-degraded').click()`);
  await until(`document.querySelectorAll('#problems li[data-code="UR2102"]').length === 2 && document.querySelector('#problems li .entry-tag.degraded')?.textContent === 'runtime-only'`, 'clicking degraded pill filters directly to UR2102 runtime-only contract items');
  await checkContrast(['#readiness-degraded', '#problems li .entry-tag.degraded'], 'degraded runtime-only pill and badge');
  await js(`document.getElementById('readiness-reviews').click()`);
  await until(`document.querySelectorAll('#problems li.review').length > 2 && document.querySelector('#problems li[data-code="UR1001"]') && document.getElementById('readiness-degraded').getAttribute('aria-pressed') === 'false' && document.getElementById('readiness-reviews').getAttribute('aria-pressed') === 'true'`, 'clicking reviews pill after degraded filter widens to all reviews instead of collapsing');
  check(true, 'clicking reviews pill while filtered to degraded widens to all reviews');
  await js(`(() => { const r = document.querySelector('input[name=mode][value=strict]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);

  check(errors.length === 0, 'no page or console errors after import and jump checks');

  // Restricted browser storage: disabled localStorage/sessionStorage (SecurityError) and full quota (QuotaExceededError).
  const restrictedCases = [
    {
      name: 'storage disabled (SecurityError)',
      script: `
        Object.defineProperty(window, 'localStorage', {
          configurable: true,
          get() { throw new DOMException('Access is denied for this document.', 'SecurityError'); }
        });
        Object.defineProperty(window, 'sessionStorage', {
          configurable: true,
          get() { throw new DOMException('Access is denied for this document.', 'SecurityError'); }
        });
      `,
    },
    {
      name: 'storage quota full (QuotaExceededError)',
      script: `
        Storage.prototype.setItem = function() {
          throw new DOMException('QuotaExceededError', 'QuotaExceededError');
        };
      `,
    },
  ];
  for (const rc of restrictedCases) {
    const rProfile = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-e2e-storage-prof-'));
    const rDl = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-e2e-storage-dl-'));
    let rBrowser;
    try {
      rBrowser = await launchChrome(chrome, rProfile, rDl);
      const rCspViolations = await attachCspGuard(rBrowser);
      await rBrowser.send('Page.addScriptToEvaluateOnNewDocument', { source: rc.script });
      await rBrowser.send('Page.navigate', { url: url + '?lang=en' });
      await rBrowser.until("document.querySelector('#status.ok') && document.getElementById('version').textContent === 'v" + cliVersion + "'", rc.name + ' load');
      await rBrowser.js(`(() => { const a = document.getElementById('input'); a.value = '#![dialect(Rust)]\\nfn main() { println!("storage_ok"); }\\n'; a.dispatchEvent(new Event('input')); })()`);
      await rBrowser.until("document.getElementById('out').textContent.includes('storage_ok') && !document.getElementById('draft-banner').hidden && !document.getElementById('draft-save').hidden", rc.name + ' warning banner');
      check(await rBrowser.js("(() => { const ev = new Event('beforeunload', { cancelable: true }); window.dispatchEvent(ev); return ev.defaultPrevented; })()"), rc.name + ' arms beforeunload');
      await rBrowser.js("document.getElementById('download').click()");
      const rZip = path.join(rDl, 'structs_traits-rs.zip');
      for (let i = 0; i < 60 && !fs.existsSync(rZip); i++) await sleep(100);
      check(fs.existsSync(rZip), rc.name + ' downloads Cargo ZIP');
      check(rBrowser.errors.length === 0, rc.name + ' has zero console/page errors');
      check(rCspViolations.length === 0, `${rc.name} has zero CSP violations (${rCspViolations.join('; ')})`);
    } finally {
      await rBrowser?.close();
      for (const dir of [rProfile, rDl]) {
        try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); } catch {}
      }
    }
  }

  check(cspViolations.length === 0, `no Content-Security-Policy violations (${cspViolations.join('; ')})`);
  const foreign = requests.filter((r) => !r.startsWith(origin + '/') && !(before && r.startsWith(new URL(before).origin + '/')) && !r.startsWith('data:') && !r.startsWith('blob:') && r !== 'about:blank' && r !== raw && r !== releaseApi && r !== ghRateLimitTree && r !== ghRateLimitRaw && r !== ghHugeTree && r !== ghSubTree && r !== ghSubRaw);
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
  await browser?.close();
  for (const dir of [download, profile]) {
    try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); } catch {}
  }
}
