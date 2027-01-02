import fs from 'node:fs';
import { FIRST, TEXT } from '../messages.js';

const expected = {
  en: 'Local changes', 'zh-CN': '此内置示例', 'zh-TW': '此內建範例', ja: '組み込み例',
  ko: '기본 제공 예제', es: 'cambios locales', de: 'Lokale Änderungen', fr: 'modifications locales',
};
for (const [locale, marker] of Object.entries(expected)) {
  if (!TEXT[locale]?.jumpToSource?.trim()) throw new Error(`Missing source jump label: ${locale}`);
  for (const key of ['excludedCount', 'symlink', 'githubSymlink']) {
    if (!TEXT[locale]?.[key]?.includes('{0}')) throw new Error(`Missing diagnostic label ${key}: ${locale}`);
  }
  if (!TEXT[locale]?.draftModified?.includes(marker)) throw new Error(`draftModified locale mismatch: ${locale}`);
  const omit = TEXT[locale]?.folderMayOmit;
  if (!omit?.includes('250') || !omit.includes('ZIP') || !omit.includes('CLI')) throw new Error(`Missing folderMayOmit warning: ${locale}`);
  if (locale !== 'en' && omit === TEXT.en.folderMayOmit) throw new Error(`Untranslated folderMayOmit: ${locale}`);
}
console.log('messages: draftModified translations verified');

// boot.js shows the module-load failure before messages.js can load, so it
// carries its own copy of FIRST.failed / FIRST.retry; keep them identical.
const boot = fs.readFileSync(new URL('../boot.js', import.meta.url), 'utf8');
for (const [locale, { failed, retry }] of Object.entries(FIRST)) {
  const key = /^[a-z]+$/.test(locale) ? locale : `'${locale}'`;
  if (!boot.includes(`${key}: [${JSON.stringify(failed).replace(/^"|"$/g, "'")}, '${retry}']`)) throw new Error(`boot.js failure text out of sync: ${locale}`);
}
console.log('messages: boot.js failure text matches FIRST in all locales');

// Translated pages replace blocker text by code. A rejected code without an
// entry falls back to the generic "manual migration" line in every locale.
const playground = fs.readFileSync(new URL('../playground.js', import.meta.url), 'utf8');
const table = playground.match(/const CODE_MESSAGES = \{([\s\S]*?)\n\};/)?.[1];
if (!table) throw new Error('CODE_MESSAGES table not found in playground.js');
const codeMessages = Object.fromEntries([...table.matchAll(/(UR\d{4}): '(\w+)'/g)].map(([, code, key]) => [code, key]));
const rustDir = new URL('../../../src/', import.meta.url);
const rejected = new Set();
for (const name of fs.readdirSync(rustDir).filter(file => file.endsWith('.rs'))) {
  const lines = fs.readFileSync(new URL(name, rustDir), 'utf8').split('\n');
  // Test modules only assert on codes; they do not emit them.
  const end = lines.findIndex(line => /^#\[cfg\(test\)\]/.test(line));
  const body = end === -1 ? lines : lines.slice(0, end);
  body.forEach((line, i) => {
    for (const [, code] of line.matchAll(/"(UR\d{4})"/g)) {
      const before = body.slice(Math.max(0, i - 8), i + 1).join('\n');
      if (/Disposition::Rejected|\bRejected\b|"rejected"/.test(before)) rejected.add(code);
    }
  });
}
if (rejected.size < 10) throw new Error(`Found only ${rejected.size} rejected codes; the scan is broken`);
const unmapped = [...rejected].filter(code => !codeMessages[code]).sort();
if (unmapped.length) throw new Error(`Rejected codes without a localized message: ${unmapped.join(', ')}`);
for (const [code, key] of Object.entries(codeMessages)) {
  // English shows the converter's own message, so only translations need text.
  for (const locale of Object.keys(expected).filter(locale => locale !== 'en')) {
    if (!TEXT[locale]?.[key]?.trim()) throw new Error(`${code} message ${key} missing: ${locale}`);
    if (TEXT.en[key] === TEXT[locale][key]) throw new Error(`${code} message ${key} untranslated: ${locale}`);
  }
}
console.log(`messages: ${rejected.size} rejected codes map to localized text in ${Object.keys(expected).length - 1} translated locales`);
