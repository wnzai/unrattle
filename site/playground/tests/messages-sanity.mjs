import fs from 'node:fs';
import { FIRST, TEXT } from '../messages.js';
import { PLAYGROUND, SRC, checkPlaygroundImport, loadCodeMessages, scanRejectedCodes, unmappedCodes } from './rejected-codes.mjs';

const expected = {
  en: 'Local changes', 'zh-CN': '此内置示例', 'zh-TW': '此內建範例', ja: '組み込み例',
  ko: '기본 제공 예제', es: 'cambios locales', de: 'Lokale Änderungen', fr: 'modifications locales',
};
for (const [locale, marker] of Object.entries(expected)) {
  if (!TEXT[locale]?.jumpToSource?.trim()) throw new Error(`Missing source jump label: ${locale}`);
  for (const key of ['excludedCount', 'symlink', 'githubSymlink', 'diskSymlink', 'diskLimit', 'badZip', 'noSourceFiles', 'zipBomb']) {
    if (!TEXT[locale]?.[key]?.includes('{0}')) throw new Error(`Missing diagnostic label ${key}: ${locale}`);
  }
  if (!TEXT[locale]?.draftModified?.includes(marker)) throw new Error(`draftModified locale mismatch: ${locale}`);
  const storage = TEXT[locale]?.storageLimited;
  if (!storage?.includes('ZIP') || (locale !== 'en' && storage === TEXT.en.storageLimited)) {
    throw new Error(`Missing localized storage guidance: ${locale}`);
  }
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
// rejected-codes.mjs follows the Rust module tree and skips only items that
// cannot compile outside tests.
// The engine evaluates CODE_MESSAGES, so commented-out entries do not count.
const codeMessages = await loadCodeMessages();
checkPlaygroundImport(fs.readFileSync(PLAYGROUND, 'utf8'));
const { rejected } = scanRejectedCodes(SRC);
if (rejected.size < 34) throw new Error(`Found only ${rejected.size} rejected codes; the scan is broken`);
const unmapped = unmappedCodes(rejected, codeMessages);
if (unmapped.length) throw new Error(`Rejected codes without a localized message: ${unmapped.join(', ')}`);
for (const [code, key] of Object.entries(codeMessages)) {
  // English shows the converter's own message, so only translations need text.
  for (const locale of Object.keys(expected).filter(locale => locale !== 'en')) {
    if (!TEXT[locale]?.[key]?.trim()) throw new Error(`${code} message ${key} missing: ${locale}`);
    if (TEXT.en[key] === TEXT[locale][key]) throw new Error(`${code} message ${key} untranslated: ${locale}`);
  }
}
console.log(`messages: ${rejected.size} rejected codes map to localized text in ${Object.keys(expected).length - 1} translated locales`);

// Fix suggestions: every template the converter can produce needs an entry
// for every translated locale. A string is a translation; null is an
// explicit fallback to the English text. Translations keep each {n}
// placeholder and every `code span` unchanged, and each template must match
// only its own instances so the page never picks the wrong translation.
const { SUGGESTIONS, localizeSuggestion } = await import('../messages.js');
const { scanSuggestionTemplates } = await import('./suggestion-templates.mjs');
const suggestionFor = (table, text, locale) => localizeSuggestion(text, locale, table);
const templates = [...new Set(scanSuggestionTemplates().map(site => site.template))];
if (templates.length < 70) throw new Error(`Found only ${templates.length} suggestion templates; the scan is broken`);
const spans = text => (text.match(/`[^`]*`/g) ?? []).sort().join('\n');
const holes = text => (text.match(/\{\d+\}/g) ?? []).sort().join();
for (const template of templates) {
  const row = SUGGESTIONS[template];
  if (!row) throw new Error(`Suggestion without a SUGGESTIONS entry: ${template}`);
  for (const locale of Object.keys(expected).filter(locale => locale !== 'en')) {
    if (!Object.hasOwn(row, locale)) throw new Error(`Suggestion missing ${locale} (use null to keep English): ${template}`);
    const text = row[locale];
    if (text === null) continue;
    if (typeof text !== 'string' || !text.trim()) throw new Error(`Empty ${locale} suggestion: ${template}`);
    if (text === template) throw new Error(`Untranslated ${locale} suggestion (use null to keep English): ${template}`);
    if (holes(text) !== holes(template)) throw new Error(`${locale} suggestion changes placeholders: ${template}`);
    if (spans(text) !== spans(template)) throw new Error(`${locale} suggestion changes code spans: ${template}`);
  }
  // Fill placeholders with text that could look like template text.
  const sample = template.replace(/\{(\d+)\}/g, (_, n) => `x${n} with \`y\``);
  for (const locale of Object.keys(expected)) {
    const shown = suggestionFor(SUGGESTIONS, sample, locale);
    const want = locale === 'en' || SUGGESTIONS[template][locale] === null ? sample
      : SUGGESTIONS[template][locale].replace(/\{(\d+)\}/g, (_, n) => `x${n} with \`y\``);
    if (shown !== want) throw new Error(`${locale} shows the wrong suggestion for: ${template}\n  got ${shown}`);
  }
}
const stale = Object.keys(SUGGESTIONS).filter(key => !templates.includes(key));
if (stale.length) throw new Error(`SUGGESTIONS entries the converter no longer emits:\n  ${stale.join('\n  ')}`);
const unknown = 'A suggestion the table does not know.';
if (suggestionFor(SUGGESTIONS, unknown, 'es') !== unknown) throw new Error('Unknown suggestions must stay in English');
if (suggestionFor({ [templates[0]]: {} }, templates[0].replace(/\{\d+\}/g, 'x'), 'fr') !== templates[0].replace(/\{\d+\}/g, 'x')) throw new Error('A missing locale must fall back to English');
console.log(`messages: ${templates.length} fix suggestions localized or explicitly English in ${Object.keys(expected).length - 1} translated locales`);
