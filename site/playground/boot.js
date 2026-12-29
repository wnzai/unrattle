// Classic script loaded before the Playground module. If the network drops
// while the module graph (playground.js and its imports) is downloading, no
// Playground code runs and the page would sit half-built with no message.
// Catch that load failure, show the localized failure notice, and turn
// "Retry conversion" into a reload: tab drafts live in sessionStorage, which a
// reload keeps. Strings must match FIRST.failed / FIRST.retry in messages.js
// (checked by tests/messages-sanity.mjs).
(() => {
  const TEXT = {
    en: ['The converter couldn’t start or finish. Retry here to keep your edits, or download the ready-made sample ZIP.', 'Retry conversion'],
    'zh-CN': ['转换未完成。可在这里重试并保留编辑，或下载已经转换好的示例 ZIP。', '重试转换'],
    'zh-TW': ['轉換未完成。可在這裡重試並保留編輯，或下載已轉換的範例 ZIP。', '重試轉換'],
    ja: ['変換できませんでした。編集内容を保持したまま再試行するか、変換済みのサンプル ZIP をダウンロードできます。', '変換を再試行'],
    ko: ['변환을 완료하지 못했습니다. 편집 내용을 유지한 채 다시 시도하거나 변환된 예제 ZIP을 다운로드할 수 있습니다.', '변환 다시 시도'],
    es: ['La conversión no se completó. Reintenta aquí para conservar tus cambios o descarga el ZIP del ejemplo ya convertido.', 'Reintentar la conversión'],
    de: ['Die Konvertierung konnte nicht abgeschlossen werden. Versuche es hier erneut, um deine Änderungen zu behalten, oder lade das fertige Beispiel-ZIP herunter.', 'Konvertierung erneut versuchen'],
    fr: ['La conversion a échoué. Réessayez ici pour conserver vos modifications ou téléchargez le ZIP de l’exemple déjà converti.', 'Relancer la conversion'],
  };
  const pick = (tag) => {
    if (!tag) return null;
    if (/^zh(-|$)/i.test(tag)) return /-(Hant|TW|HK|MO)\b/i.test(tag) ? 'zh-TW' : 'zh-CN';
    const code = tag.split('-')[0].toLowerCase();
    return Object.prototype.hasOwnProperty.call(TEXT, code) ? code : null;
  };
  let stored = null;
  try { stored = localStorage.getItem('unrattle-lang'); } catch {}
  const lang = () => pick(new URL(location.href).searchParams.get('lang')) || pick(stored) || pick(navigator.language) || 'en';
  addEventListener('error', (event) => {
    const script = event.target;
    if (!(script instanceof HTMLScriptElement) || script.type !== 'module' || window.__unrattleBooted) return;
    const [message, retry] = TEXT[lang()];
    const status = document.getElementById('status');
    const recovery = document.getElementById('recovery');
    const button = document.getElementById('retry');
    if (!status || !recovery || !button) return;
    status.className = 'status bad';
    status.textContent = message;
    button.textContent = retry;
    button.onclick = () => location.reload();
    recovery.hidden = false;
  }, true);
})();
