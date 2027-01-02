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

export function languageMenu(apply, onStorageChange = () => {}) {
  const select = document.getElementById('lang');
  select.replaceChildren();
  for (const [code, name] of Object.entries(languages)) {
    const option = new Option(name, code);
    option.lang = code;
    select.append(option);
  }
  const query = resolve(new URL(location.href).searchParams.get('lang'));
  let stored, pendingLanguage;
  try { stored = resolve(localStorage.getItem('unrattle-lang')); } catch { onStorageChange(false); }
  function flushLanguage() {
    try {
      if (pendingLanguage) {
        localStorage.setItem('unrattle-lang', pendingLanguage);
        pendingLanguage = null;
      } else {
        // A read can also fail before any preference has been selected.
        localStorage.getItem('unrattle-lang');
      }
      return true;
    } catch { return false; }
  }
  window.addEventListener('storage', event => {
    // Never replay a failed selection over a newer choice from another tab.
    if (event.key === 'unrattle-lang' || event.key === null) pendingLanguage = null;
  });
  function set(code, remember) {
    select.value = document.documentElement.lang = code;
    select.setAttribute('aria-label', languages[code]);
    if (remember) {
      pendingLanguage = code;
      onStorageChange(flushLanguage());
    }
    apply(code);
  }
  // A throttled history write must not undo a selection on immediate reload.
  const pendingKey = 'unrattle-pending-lang';
  let pending;
  try {
    const saved = JSON.parse(sessionStorage.getItem(pendingKey));
    sessionStorage.removeItem(pendingKey);
    if (saved?.path === location.pathname + location.search
        && performance.getEntriesByType('navigation')[0]?.type === 'reload') {
      pending = resolve(saved.code);
    }
  } catch {}
  let timer, nextWrite = 0, retry = 150;
  function syncUrl() {
    const url = new URL(location.href);
    url.searchParams.set('lang', select.value);
    if (url.href !== location.href && performance.now() >= nextWrite) {
      nextWrite = performance.now() + retry;
      try { history.replaceState(null, '', url); } catch {}
      retry = url.href === location.href ? 150 : Math.min(retry * 2, 2000);
    }
    if (url.href === location.href) {
      try { sessionStorage.removeItem(pendingKey); } catch {}
      return;
    }
    try {
      sessionStorage.setItem(pendingKey, JSON.stringify({
        path: location.pathname + location.search, code: select.value,
      }));
    } catch {}
    timer = setTimeout(syncUrl, Math.max(1, nextWrite - performance.now()));
  }
  select.onchange = () => {
    set(select.value, true);
    clearTimeout(timer);
    syncUrl();
  };
  // Replaying a tab's URL during an update must not undo another tab's choice.
  const reload = performance.getEntriesByType('navigation')[0]?.type === 'reload';
  set(pending || query || stored || resolve(navigator.language) || 'en', !!query && !reload);
  if (pending) syncUrl();
  return flushLanguage;
}

// Buttons have independent feedback, but only the latest action owns the live region.
export function localizedFeedback(status) {
  let epoch = 0;
  let sequence = 0;
  const latest = new WeakMap();
  const timers = new Map();

  function clear(button) {
    clearTimeout(timers.get(button));
    timers.delete(button);
    button.classList.remove('copied', 'copy-error');
  }
  function begin(button) {
    const request = ++sequence;
    const language = epoch;
    latest.set(button, request);
    clear(button);
    status.textContent = '';
    return (message, ok = true) => {
      if (language !== epoch || latest.get(button) !== request || !button.isConnected) return;
      if (request === sequence) status.textContent = message;
      button.classList.add(ok ? 'copied' : 'copy-error');
      timers.set(button, setTimeout(() => clear(button), 1300));
    };
  }
  return {
    reset() {
      epoch++;
      status.textContent = '';
      for (const button of timers.keys()) clear(button);
    },
    announce(message) {
      sequence++;
      status.textContent = message;
    },
    begin,
    async copy(button, text, success, failure) {
      const finish = begin(button);
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        finish(failure, false);
        return;
      }
      finish(success);
    },
  };
}
