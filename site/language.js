const languages = {
  en: 'English', 'zh-CN': '简体中文', 'zh-TW': '繁體中文', ja: '日本語',
  ko: '한국어', es: 'Español', de: 'Deutsch', fr: 'Français',
};

function resolve(tag) {
  if (!tag) return;
  if (/^zh(-|$)/i.test(tag)) return /-(Hant|TW|HK|MO)\b/i.test(tag) ? 'zh-TW' : 'zh-CN';
  const code = tag.split('-')[0].toLowerCase();
  if (Object.prototype.hasOwnProperty.call(languages, code)) return code;
}

export function languageMenu(apply) {
  const select = document.getElementById('lang');
  select.replaceChildren();
  for (const [code, name] of Object.entries(languages)) {
    const option = new Option(name, code);
    option.lang = code;
    select.append(option);
  }
  const query = resolve(new URL(location.href).searchParams.get('lang'));
  let stored;
  try { stored = resolve(localStorage.getItem('unrattle-lang')); } catch {}
  function set(code, remember) {
    select.value = document.documentElement.lang = code;
    select.setAttribute('aria-label', languages[code]);
    if (remember) {
      try { localStorage.setItem('unrattle-lang', code); } catch {}
    }
    apply(code);
  }
  select.onchange = () => {
    const url = new URL(location.href);
    url.searchParams.set('lang', select.value);
    history.replaceState(null, '', url);
    set(select.value, true);
  };
  set(query || stored || resolve(navigator.language) || 'en', !!query);
}
