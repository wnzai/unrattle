// Non-intrusive stable release & Service Worker update helper for UnRattle Playground.
// Privacy & offline guarantees:
// - Never uploads user code, filenames, or telemetry.
// - Automatic same-origin release checks run at most once per 6 hours, with a short timeout,
//   skip prereleases/drafts, silently ignore offline/rate-limit errors, and can be disabled
//   or skipped per version in localStorage.
// - Long-lived open tabs re-check the Service Worker when returning to focus or coming online
//   (rate-limited) so newly deployed WASM bundles surface promptly.
// - Never reloads or interrupts edits silently; users explicitly click Refresh after
//   verified draft persistence.

export const RELEASE_API_URL = 'https://api.github.com/repos/wnzai/unrattle/releases/latest';
export const RELEASES_PAGE_URL = 'https://github.com/wnzai/unrattle/releases';
export const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;
export const SW_RECHECK_INTERVAL_MS = 5 * 60 * 1000;
const PREFS_KEY = 'unrattle-update-prefs';
const AUTO_TIMEOUT_MS = 4000;
const MANUAL_TIMEOUT_MS = 6000;

export function parseStableVersion(raw) {
  if (typeof raw !== 'string') return null;
  const s = raw.trim().replace(/^v/, '');
  const m = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(s);
  if (!m) return null;
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

export function compareSemVer(a, b) {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] > b[i] ? 1 : -1;
  }
  return 0;
}

export function isNewerVersion(latestRaw, currentRaw) {
  const latest = parseStableVersion(latestRaw);
  const current = parseStableVersion(currentRaw);
  if (!latest || !current) return false;
  return compareSemVer(latest, current) > 0;
}

export function isSafeReleaseUrl(url) {
  return typeof url === 'string' && /^https:\/\/github\.com\/wnzai\/unrattle\/releases\/[^\s<>"']*$/.test(url);
}

function resolveStorage(storage) {
  if (storage !== undefined) return storage;
  try {
    return globalThis.localStorage;
  } catch {
    return null;
  }
}

export function loadUpdatePrefs(storage) {
  const defaults = {
    autoCheck: true,
    skippedVersion: '',
    skippedSw: '',
    lastChecked: 0,
    latestVersion: '',
    latestUrl: '',
  };
  try {
    const store = resolveStorage(storage);
    const raw = store?.getItem(PREFS_KEY);
    if (!raw || raw.length > 8192) return defaults;
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object') return defaults;
    return {
      autoCheck: parsed.autoCheck !== false,
      skippedVersion: typeof parsed.skippedVersion === 'string' && parseStableVersion(parsed.skippedVersion)
        ? parsed.skippedVersion.replace(/^v/, '') : '',
      skippedSw: typeof parsed.skippedSw === 'string' ? parsed.skippedSw : '',
      lastChecked: Number.isFinite(parsed.lastChecked) && parsed.lastChecked > 0 ? parsed.lastChecked : 0,
      latestVersion: typeof parsed.latestVersion === 'string' && parseStableVersion(parsed.latestVersion)
        ? parsed.latestVersion.replace(/^v/, '') : '',
      latestUrl: isSafeReleaseUrl(parsed.latestUrl) ? parsed.latestUrl : '',
    };
  } catch {
    return defaults;
  }
}

export function saveUpdatePrefs(prefs, storage) {
  try {
    const store = resolveStorage(storage);
    if (!store) return false;
    store.setItem(PREFS_KEY, JSON.stringify(prefs));
    return true;
  } catch {
    return false;
  }
}

export function parseReleasePayload(data) {
  if (!data || typeof data !== 'object') return null;
  if (data.draft === true || data.prerelease === true) return null;
  const parsed = parseStableVersion(data.tag_name);
  if (!parsed) return null;
  const version = parsed.join('.');
  const url = isSafeReleaseUrl(data.html_url)
    ? data.html_url
    : `${RELEASES_PAGE_URL}/tag/v${version}`;
  return { version, url };
}

export async function fetchLatestStable({
  timeoutMs = AUTO_TIMEOUT_MS,
  fetchImpl = globalThis.fetch,
  online = globalThis.navigator?.onLine !== false,
  apiUrl = RELEASE_API_URL,
} = {}) {
  if (!online) return { kind: 'offline' };
  if (typeof fetchImpl !== 'function') return { kind: 'error' };
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const resp = await fetchImpl(apiUrl, {
      credentials: 'omit',
      redirect: 'error',
      referrerPolicy: 'no-referrer',
      headers: { Accept: 'application/vnd.github+json' },
      signal: controller.signal,
    });
    if (resp.status === 429 || (resp.status === 403 && resp.headers?.get('x-ratelimit-remaining') === '0')) {
      return { kind: 'rate_limit' };
    }
    if (resp.status === 403) return { kind: 'rate_limit' };
    if (resp.status === 404) return { kind: 'no_stable' };
    if (resp.status !== 200) return { kind: 'error', status: resp.status };
    const data = await resp.json();
    const info = parseReleasePayload(data);
    if (!info) return { kind: 'no_stable' };
    return { kind: 'ok', version: info.version, url: info.url };
  } catch (err) {
    if (err?.name === 'AbortError') return { kind: 'timeout' };
    if (globalThis.navigator?.onLine === false) return { kind: 'offline' };
    return { kind: 'error' };
  } finally {
    clearTimeout(timer);
  }
}

export function shouldAutoCheck(prefs, now = Date.now(), intervalMs = CHECK_INTERVAL_MS) {
  if (!prefs.autoCheck) return false;
  if (!prefs.lastChecked) return true;
  return now - prefs.lastChecked >= intervalMs;
}

export function shouldShowReleaseBanner(currentVersion, latestVersion, prefs, dismissed = false) {
  if (dismissed) return false;
  if (!latestVersion || !isNewerVersion(latestVersion, currentVersion)) return false;
  if (prefs.skippedVersion && prefs.skippedVersion === latestVersion.replace(/^v/, '')) return false;
  return true;
}

export function initPlaygroundUpdates({
  android,
  getVersion,
  getText,
  onStorageChange,
  returnFocus,
  onBeforeReload,
  onSaveSource,
  elements,
}) {
  const {
    banner,
    message,
    refreshBtn,
    saveBtn,
    link,
    skipBtn,
    autoCheckbox,
    dismissBtn,
    checkBtn,
    statusEl,
  } = elements;

  if (android) {
    banner.hidden = true;
    statusEl.textContent = '';
    checkBtn.onclick = () => {
      if (typeof android.openReleases === 'function') {
        android.openReleases();
      }
    };
    return {
      refreshLabels() {
        checkBtn.textContent = getText().androidReleases;
      },
      onWasmReady() {},
    };
  }

  let prefs = loadUpdatePrefs();
  // Merge only the changed fields. A slow version check in another tab
  // must not undo a newer opt-out or skipped release.
  let unsaved = {};
  function flushPrefs() {
    if (!Object.keys(unsaved).length) return true;
    prefs = { ...loadUpdatePrefs(), ...unsaved };
    if (!saveUpdatePrefs(prefs)) return false;
    unsaved = {};
    return true;
  }
  function patchPrefs(change) {
    unsaved = { ...unsaved, ...change };
    onStorageChange(flushPrefs());
  }
  window.addEventListener('storage', event => {
    if (event.key !== PREFS_KEY && event.key !== null) return;
    prefs = { ...loadUpdatePrefs(), ...unsaved };
    renderBanner();
  });
  let swReg = null;
  let swWaiting = null;
  let dismissed = false;
  let reloading = false;
  let saveRequired = false;
  let checkInFlight = false;
  let lastSwCheck = 0;
  let currentVersion = '';

  const fmt = (tpl, args) => tpl.replace(/\{(\d)\}/g, (_, i) => args[i] ?? '');

  function swKey(worker) {
    return worker?.scriptURL || 'sw-waiting';
  }

  function renderBanner() {
    const t = getText();
    autoCheckbox.checked = prefs.autoCheck;
    const hasNewRelease = currentVersion && shouldShowReleaseBanner(currentVersion, prefs.latestVersion, prefs, dismissed);
    const hasSwUpdate = !!swWaiting && !dismissed && prefs.skippedSw !== swKey(swWaiting);

    if (!hasSwUpdate && !hasNewRelease) {
      returnFocus(banner);
      banner.hidden = true;
      return;
    }

    if (hasSwUpdate && saveRequired) {
      message.textContent = t.updateSaveRequired;
    } else if (hasSwUpdate && hasNewRelease) {
      message.textContent = fmt(t.updateSwAndVersion, [prefs.latestVersion]);
    } else if (hasSwUpdate) {
      message.textContent = t.updateSwReady;
    } else {
      message.textContent = fmt(t.updateAvailable, [prefs.latestVersion, currentVersion]);
    }

    refreshBtn.hidden = !hasSwUpdate;
    saveBtn.hidden = !hasSwUpdate || !saveRequired;
    if (hasNewRelease) {
      link.href = prefs.latestUrl || `${RELEASES_PAGE_URL}/tag/v${prefs.latestVersion}`;
      link.hidden = false;
    } else {
      link.href = RELEASES_PAGE_URL;
      link.hidden = false;
    }
    banner.hidden = false;
  }

  function setStatus(text, isError = false) {
    statusEl.textContent = text;
    statusEl.className = isError ? 'update-status bad' : 'update-status';
  }

  function attachRegistration(reg) {
    if (swReg === reg) return;
    swReg = reg;
    if (reg.waiting && navigator.serviceWorker.controller) {
      swWaiting = reg.waiting;
      renderBanner();
    }
    reg.addEventListener('updatefound', () => {
      const installing = reg.installing;
      if (!installing) return;
      installing.addEventListener('statechange', () => {
        if (installing.state === 'installed' && navigator.serviceWorker.controller) {
          swWaiting = reg.waiting || installing;
          dismissed = false;
          renderBanner();
        }
      });
    });
  }

  async function probeSwUpdate(force = false) {
    if (!swReg || navigator.onLine === false) return;
    const now = Date.now();
    if (!force && now - lastSwCheck < SW_RECHECK_INTERVAL_MS) return;
    lastSwCheck = now;
    try { await swReg.update(); } catch {}
    if (swReg.waiting && navigator.serviceWorker.controller) {
      swWaiting = swReg.waiting;
      dismissed = false;
      renderBanner();
    }
  }

  async function registerShell() {
    const reg = await navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' });
    attachRegistration(reg);
    // register() resolves before the atomic precache has succeeded or failed.
    const worker = reg.installing || reg.active;
    while (worker && !['activated', 'redundant'].includes(worker.state) && !reg.waiting) {
      await new Promise(resolve => worker.addEventListener('statechange', resolve, { once: true }));
    }
  }

  let installation;
  let repairInFlight;
  async function repairOfflineShell() {
    if (!installation || navigator.serviceWorker.controller) return;
    repairInFlight ??= (async () => {
      await installation;
      if (!navigator.serviceWorker.controller && !swReg?.active) {
        installation = registerShell().catch(() => {});
        await installation;
      }
    })().finally(() => { repairInFlight = null; });
    // Keep the shared repair alive even if a caller stops waiting.
    // An unavailable shell must not block a usable converter indefinitely.
    let timer;
    await Promise.race([repairInFlight, new Promise(resolve => { timer = setTimeout(resolve, 2000); })]);
    clearTimeout(timer);
  }

  if ('serviceWorker' in navigator) {
    installation = registerShell().catch(() => {});
    window.addEventListener('online', repairOfflineShell);
    const onResume = () => {
      if (document.visibilityState === 'hidden' || navigator.onLine === false || !prefs.autoCheck) return;
      probeSwUpdate(false);
      if (currentVersion && shouldAutoCheck(prefs)) runCheck(false);
    };
    document.addEventListener('visibilitychange', onResume);
    window.addEventListener('online', onResume);
  }

  async function runCheck(manual) {
    if (checkInFlight) return;
    currentVersion = getVersion() || currentVersion;
    if (!currentVersion) return;
    const t = getText();
    if (!manual && !shouldAutoCheck(prefs)) {
      renderBanner();
      return;
    }

    checkInFlight = true;
    if (manual) {
      checkBtn.disabled = true;
      setStatus(t.updateChecking);
    }

    try {
      if (manual) {
        await probeSwUpdate(true);
      }

      const res = await fetchLatestStable({
        timeoutMs: manual ? MANUAL_TIMEOUT_MS : AUTO_TIMEOUT_MS,
        apiUrl: manual ? RELEASE_API_URL : './repository.json',
      });

      const now = Date.now();
      if (res.kind === 'ok') {
        patchPrefs({ lastChecked: now, latestVersion: res.version, latestUrl: res.url });
        if (isNewerVersion(res.version, currentVersion) && !manual) {
          await probeSwUpdate(true);
        }
        if (manual) {
          dismissed = false;
          if (isNewerVersion(res.version, currentVersion)) {
            if (prefs.skippedVersion === res.version) {
              patchPrefs({ skippedVersion: '' });
            }
            setStatus(fmt(t.updateAvailable, [res.version, currentVersion]));
          } else if (swWaiting) {
            setStatus(t.updateSwReady);
          } else {
            setStatus(fmt(t.updateUpToDate, [currentVersion]));
          }
        }
      } else {
        if (!manual) {
          patchPrefs({ lastChecked: now });
        } else if (res.kind === 'no_stable') {
          setStatus(fmt(t.updateUpToDate, [currentVersion]));
        } else if (res.kind === 'offline') {
          setStatus(t.updateOffline, true);
        } else if (res.kind === 'rate_limit') {
          setStatus(t.updateRateLimit, true);
        } else {
          setStatus(t.updateError, true);
        }
      }
      renderBanner();
    } finally {
      checkInFlight = false;
      if (manual) checkBtn.disabled = false;
    }
  }

  saveBtn.onclick = onSaveSource;
  refreshBtn.onclick = () => {
    if (!swWaiting || reloading) return;
    try {
      saveRequired = onBeforeReload() !== true;
    } catch {
      saveRequired = true;
    }
    if (saveRequired) {
      renderBanner();
      return;
    }
    reloading = true;
    document.body.inert = true;
    // The first install also claims this page. Reload only on an explicit refresh.
    const reload = () => {
      clearTimeout(timeout);
      navigator.serviceWorker.removeEventListener('controllerchange', reload);
      location.reload();
    };
    // Another tab may already have activated this worker.
    if (swWaiting.state === 'activated') {
      location.reload();
      return;
    }
    const timeout = setTimeout(reload, 1500);
    navigator.serviceWorker.addEventListener('controllerchange', reload, { once: true });
    if (swWaiting.state === 'installed') swWaiting.postMessage({ type: 'SKIP_WAITING' });
  };

  skipBtn.onclick = () => {
    patchPrefs({
      skippedVersion: prefs.latestVersion || prefs.skippedVersion,
      skippedSw: swWaiting ? swKey(swWaiting) : prefs.skippedSw,
    });
    returnFocus(banner, true);
    banner.hidden = true;
    setStatus(getText().updateSkipped);
  };

  dismissBtn.onclick = () => {
    dismissed = true;
    returnFocus(banner, true);
    banner.hidden = true;
  };

  autoCheckbox.onchange = () => {
    patchPrefs({ autoCheck: autoCheckbox.checked });
    if (!prefs.autoCheck) {
      setStatus(getText().updateAutoOff);
    } else {
      setStatus('');
    }
  };

  checkBtn.onclick = () => {
    runCheck(true);
  };

  return {
    refreshLabels() {
      const t = getText();
      checkBtn.textContent = t.checkUpdates;
      refreshBtn.textContent = t.updateRefresh;
      saveBtn.textContent = t.updateSaveSource;
      link.textContent = t.updateNotes;
      skipBtn.textContent = t.updateSkip;
      dismissBtn.setAttribute('aria-label', t.updateDismiss);
      renderBanner();
    },
    flushPrefs,
    onDraftSaved() {
      if (!saveRequired) return;
      saveRequired = false;
      renderBanner();
    },
    repairOfflineShell,
    onWasmReady(version) {
      currentVersion = version;
      renderBanner();
      if (prefs.autoCheck) {
        runCheck(false);
      }
    },
  };
}
