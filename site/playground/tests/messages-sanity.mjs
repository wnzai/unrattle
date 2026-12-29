import { TEXT } from '../messages.js';

const expected = {
  en: 'Local changes', 'zh-CN': '此内置示例', 'zh-TW': '此內建範例', ja: '組み込み例',
  ko: '기본 제공 예제', es: 'cambios locales', de: 'Lokale Änderungen', fr: 'modifications locales',
};
for (const [locale, marker] of Object.entries(expected)) {
  if (!TEXT[locale]?.draftModified?.includes(marker)) throw new Error(`draftModified locale mismatch: ${locale}`);
}
console.log('messages: draftModified translations verified');
