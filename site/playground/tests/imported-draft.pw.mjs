// Cross-engine Playwright regression test for Playground imported-project draft preservation (D1).
// Usage:
//   NODE_PATH=<path-to-playwright-node_modules> node site/playground/tests/imported-draft.pw.mjs <playground-url>
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';

const require = createRequire(import.meta.url);
const { chromium, webkit, firefox } = require('playwright');

const baseUrl = process.argv[2];
if (!baseUrl) {
  throw new Error('Usage: node site/playground/tests/imported-draft.pw.mjs <playground-url>');
}

const DRAFT_LABELS = {
  en: 'Imported draft (main.rt)',
  'zh-CN': '已导入草稿（main.rt）',
  'zh-TW': '已匯入草稿（main.rt）',
  ja: '読み込み済み下書き（main.rt）',
  ko: '가져온 초안 (main.rt)',
  es: 'Borrador importado (main.rt)',
  de: 'Importierter Entwurf (main.rt)',
  fr: 'Brouillon importé (main.rt)',
};

function makeUrl(lang = 'en') {
  const u = new URL(baseUrl);
  u.searchParams.set('lang', lang);
  return u.href;
}

async function runEngine(name, browserType) {
  const browser = await browserType.launch();
  try {
    const context = await browser.newContext({ viewport: { width: 1280, height: 820 } });
    const page = await context.newPage();
    const pageErrors = [];
    const consoleErrors = [];
    const cspViolations = [];
    page.on('pageerror', (err) => pageErrors.push(err.message));
    page.on('console', (msg) => {
      if (msg.type() === 'error') consoleErrors.push(msg.text());
    });
    await page.addInitScript(() => {
      window.__cspViolations = [];
      window.addEventListener('securitypolicyviolation', (ev) => {
        window.__cspViolations.push(`${ev.effectiveDirective || ev.violatedDirective} ${ev.blockedURI || 'inline'}`);
      }, true);
    });

    // 1. Open Playground, import local main.rt, edit, switch #example mid-conversion.
    await page.goto(makeUrl('en'), { waitUntil: 'domcontentloaded' });
    await page.waitForSelector('#status.ok', { timeout: 30000 });
    const version = (await page.locator('#version').textContent())?.trim() || '';

    const dialogs = [];
    let dialogAction = 'dismiss';
    page.on('dialog', async (dialog) => {
      dialogs.push(dialog.message());
      if (dialogAction === 'accept') await dialog.accept();
      else await dialog.dismiss();
    });

    await page.setInputFiles('#single', {
      name: 'main.rt',
      mimeType: 'text/plain',
      buffer: Buffer.from('#![dialect(Rust)]\nfn main() { println!("from_import"); }\n'),
    });
    await page.waitForFunction(() => document.querySelector('#example').value === '' && document.querySelector('#input').value.includes('from_import'));

    // Edit and immediately switch #example in the same frame (while conversion rAF is queued).
    await page.evaluate(() => {
      const input = document.querySelector('#input');
      input.value = '#![dialect(Rust)]\nfn main() { println!("from_import"); }\n// D1_CRITICAL_IMPORTED_DRAFT\n';
      input.dispatchEvent(new Event('input'));
      const ex = document.querySelector('#example');
      ex.value = 'upstream/word_frequency';
      ex.dispatchEvent(new Event('change'));
    });

    await page.waitForFunction(() =>
      document.querySelector('#example').value === 'upstream/word_frequency'
      && document.querySelector('#out').textContent.includes('count_words'),
    );
    assert.equal(dialogs.length, 0, `${name}: switching to built-in example should not lose draft or show unexpected dialog`);

    const afterSwitch = await page.evaluate(() => ({
      optionText: document.querySelector('#example option[value=""]')?.textContent || '',
      outText: document.querySelector('#out').textContent || '',
      tabDraft: sessionStorage.getItem('unrattle-tab-draft') || '',
    }));
    assert.equal(afterSwitch.optionText, DRAFT_LABELS.en, `${name}: dropdown switch-back label`);
    assert.ok(!afterSwitch.outText.includes('D1_CRITICAL_IMPORTED_DRAFT'), `${name}: no cross-bleed into word_frequency output`);
    assert.ok(afterSwitch.tabDraft.includes('D1_CRITICAL_IMPORTED_DRAFT'), `${name}: sessionStorage preserves imported draft`);

    // 2. Switch back via #example dropdown -> edited main.rt restored & converted.
    await page.selectOption('#example', '');
    await page.waitForFunction(() =>
      document.querySelector('#example').value === ''
      && document.querySelector('#input').value.includes('D1_CRITICAL_IMPORTED_DRAFT')
      && document.querySelector('#out').textContent.includes('D1_CRITICAL_IMPORTED_DRAFT'),
    );

    // 3. Switch to another example and reload -> draft banner + imported draft switch-back survive reload.
    await page.selectOption('#example', 'samples/enums_match');
    await page.waitForFunction(() => document.querySelector('#example').value === 'samples/enums_match' && document.querySelector('#status.ok'));
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction((expected) =>
      document.querySelector('#status.ok')
      && !document.querySelector('#draft-banner').hidden
      && document.querySelector('#example').value === 'samples/enums_match'
      && document.querySelector('#example option[value=""]')?.textContent === expected,
      DRAFT_LABELS.en,
    );
    await page.selectOption('#example', '');
    await page.waitForFunction(() =>
      document.querySelector('#example').value === ''
      && document.querySelector('#input').value.includes('D1_CRITICAL_IMPORTED_DRAFT')
      && document.querySelector('#out').textContent.includes('D1_CRITICAL_IMPORTED_DRAFT'),
    );

    // 4. Sub-path C4: while on a built-in example with a dirty imported draft, re-importing same-name main.rt prompts.
    await page.selectOption('#example', 'upstream/word_frequency');
    await page.waitForFunction(() => document.querySelector('#example').value === 'upstream/word_frequency');
    dialogAction = 'dismiss';
    await page.setInputFiles('#single', {
      name: 'main.rt',
      mimeType: 'text/plain',
      buffer: Buffer.from('#![dialect(Rust)]\nfn main() { println!("new_import"); }\n'),
    });
    await page.waitForFunction(() => document.querySelector('#cancel').hidden && document.querySelector('#status.ok'));
    assert.equal(dialogs.length, 1, `${name}: re-importing same-name file while dirty imported draft exists prompts`);
    assert.ok(dialogs[0].includes('main.rt'), `${name}: prompt names main.rt`);
    assert.equal(await page.locator('#example').inputValue(), 'upstream/word_frequency', `${name}: cancelling stays on current example`);
    await page.selectOption('#example', '');
    await page.waitForFunction(() => document.querySelector('#input').value.includes('D1_CRITICAL_IMPORTED_DRAFT'));

    // Confirming replacement overwrites the imported draft cleanly.
    await page.selectOption('#example', 'upstream/word_frequency');
    await page.waitForFunction(() => document.querySelector('#example').value === 'upstream/word_frequency');
    dialogAction = 'accept';
    await page.setInputFiles('#single', {
      name: 'main.rt',
      mimeType: 'text/plain',
      buffer: Buffer.from('#![dialect(Rust)]\nfn main() { println!("confirmed_replacement"); }\n'),
    });
    await page.waitForFunction(() =>
      document.querySelector('#example').value === ''
      && document.querySelector('#input').value.includes('confirmed_replacement'),
    );
    assert.equal(dialogs.length, 2, `${name}: second re-import also prompted before replacing`);

    // 5. Multi-crate ZIP draft preserved across example switch.
    await page.evaluate(async () => {
      // Resolve zip.js from the loaded module graph (plain or content-hashed).
      const zipUrl = performance.getEntriesByType('resource').map((e) => e.name.split(/[?#]/)[0])
        .find((u) => /\/zip(?:\.[0-9a-f]{12})?\.js$/.test(u)) ?? new URL('./zip.js', location.href).href;
      const { zip } = await import(zipUrl);
      const bytes = zip([
        ['ws/crate_alpha/src/main.rt', '#![dialect(Rust)]\nfn main() { println!("ALPHA_0"); }\n'],
        ['ws/crate_beta/src/main.rt', '#![dialect(Rust)]\nfn main() { println!("BETA_0"); }\n'],
      ]);
      const transfer = new DataTransfer();
      transfer.items.add(new File([bytes], 'two-crates.zip'));
      const picker = document.querySelector('#single');
      picker.files = transfer.files;
      picker.dispatchEvent(new Event('change'));
    });
    await page.waitForFunction(() => !document.querySelector('#crate').hidden && document.querySelector('#crate').options.length === 2);
    await page.evaluate(() => {
      const input = document.querySelector('#input');
      input.value = '#![dialect(Rust)]\nfn main() { println!("ALPHA_EDITED_D1"); }\n';
      input.dispatchEvent(new Event('input'));
    });
    await page.selectOption('#crate', '1');
    await page.waitForFunction(() => document.querySelector('#input').value.includes('BETA_0'));
    await page.evaluate(() => {
      const input = document.querySelector('#input');
      input.value = '#![dialect(Rust)]\nfn main() { println!("BETA_EDITED_D1"); }\n';
      input.dispatchEvent(new Event('input'));
    });
    await page.selectOption('#example', 'samples/generics');
    await page.waitForFunction(() => document.querySelector('#example').value === 'samples/generics' && document.querySelector('#crate').hidden);
    await page.selectOption('#example', '');
    await page.waitForFunction(() =>
      !document.querySelector('#crate').hidden
      && document.querySelector('#crate').value === '1'
      && document.querySelector('#input').value.includes('BETA_EDITED_D1'),
    );
    await page.selectOption('#crate', '0');
    await page.waitForFunction(() =>
      document.querySelector('#input').value.includes('ALPHA_EDITED_D1')
      && document.querySelector('#out').textContent.includes('ALPHA_EDITED_D1'),
    );

    // 6. All 8 languages + 320px narrow mobile overflow check.
    await page.setViewportSize({ width: 320, height: 640 });
    await page.setInputFiles('#single', {
      name: 'main.rt',
      mimeType: 'text/plain',
      buffer: Buffer.from('#![dialect(Rust)]\nfn main() { println!("i18n_check"); }\n'),
    });
    await page.waitForFunction(() => document.querySelector('#input').value.includes('i18n_check'));
    await page.evaluate(() => {
      const input = document.querySelector('#input');
      input.value += '// i18n_dirty\n';
      input.dispatchEvent(new Event('input'));
    });
    await page.selectOption('#example', 'upstream/word_frequency');
    await page.waitForFunction(() => document.querySelector('#example').value === 'upstream/word_frequency');
    for (const [lang, expectedLabel] of Object.entries(DRAFT_LABELS)) {
      await page.selectOption('#lang', lang);
      await page.waitForFunction((l) => document.documentElement.lang === l, lang);
      const check = await page.evaluate(() => ({
        optionText: document.querySelector('#example option[value=""]')?.textContent || '',
        overflow: document.documentElement.scrollWidth - window.innerWidth,
      }));
      assert.equal(check.optionText, expectedLabel, `${name} [${lang}]: localized draft option label`);
      assert.ok(check.overflow <= 0, `${name} [${lang}]: 320px horizontal overflow=${check.overflow}`);
    }

    cspViolations.push(...(await page.evaluate(() => window.__cspViolations || [])));
    assert.deepEqual(pageErrors, [], `${name}: page errors`);
    assert.deepEqual(consoleErrors, [], `${name}: console errors`);
    assert.deepEqual(cspViolations, [], `${name}: CSP violations`);
    console.log(`ok - ${name} (${version || 'unknown'}) passed all D1 + 8-lang + 320px checks`);
    await context.close();
  } finally {
    await browser.close();
  }
}

for (const [name, browserType] of [
  ['chromium', chromium],
  ['webkit', webkit],
  ['firefox', firefox],
]) {
  await runEngine(name, browserType);
}
console.log('# all 3 engines (chromium, webkit, firefox) passed');
