// Unit tests for site/playground/update.js (SemVer, prerelease filtering, rate-limit, offline, skip, disable).
import assert from 'node:assert/strict';
import {
  parseStableVersion,
  compareSemVer,
  isNewerVersion,
  parseReleasePayload,
  loadUpdatePrefs,
  saveUpdatePrefs,
  shouldAutoCheck,
  shouldShowReleaseBanner,
  fetchLatestStable,
  CHECK_INTERVAL_MS,
  SW_RECHECK_INTERVAL_MS,
} from '../update.js';

assert.equal(CHECK_INTERVAL_MS, 6 * 60 * 60 * 1000);
assert.equal(SW_RECHECK_INTERVAL_MS, 5 * 60 * 1000);

function memoryStorage() {
  const map = new Map();
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
  };
}

// 1. SemVer strict stable parsing & comparison
assert.deepEqual(parseStableVersion('v0.6.4'), [0, 6, 4]);
assert.deepEqual(parseStableVersion('1.2.3'), [1, 2, 3]);
assert.equal(parseStableVersion('v0.7.0-rc.1'), null);
assert.equal(parseStableVersion('0.7.0-beta.2'), null);
assert.equal(parseStableVersion('0.7.0+meta'), null);
assert.equal(parseStableVersion('v01.0.0'), null);
assert.equal(compareSemVer([0, 6, 4], [0, 6, 3]), 1);
assert.equal(compareSemVer([0, 6, 4], [0, 6, 4]), 0);
assert.equal(compareSemVer([0, 6, 3], [0, 6, 4]), -1);
assert.equal(isNewerVersion('0.6.4', '0.6.3'), true);
assert.equal(isNewerVersion('0.6.4', '0.6.4'), false);
assert.equal(isNewerVersion('0.6.2', '0.6.4'), false);
assert.equal(isNewerVersion('0.7.0-rc.1', '0.6.4'), false);

// 2. Payload filtering: stable vs prerelease vs draft vs untrusted URL
assert.deepEqual(
  parseReleasePayload({
    tag_name: 'v0.6.4',
    prerelease: false,
    draft: false,
    html_url: 'https://github.com/wnzai/unrattle/releases/tag/v0.6.4',
  }),
  { version: '0.6.4', url: 'https://github.com/wnzai/unrattle/releases/tag/v0.6.4' },
);
assert.equal(parseReleasePayload({ tag_name: 'v0.7.0', prerelease: true, draft: false }), null);
assert.equal(parseReleasePayload({ tag_name: 'v0.7.0', prerelease: false, draft: true }), null);
assert.equal(parseReleasePayload({ tag_name: 'v0.7.0-rc.1', prerelease: false, draft: false }), null);
assert.deepEqual(
  parseReleasePayload({
    tag_name: 'v0.6.5',
    prerelease: false,
    draft: false,
    html_url: 'https://evil.example/steal',
  }),
  { version: '0.6.5', url: 'https://github.com/wnzai/unrattle/releases/tag/v0.6.5' },
);

// 3. Preferences persistence, skip, disable, and 24h rate limiting
const storage = memoryStorage();
let prefs = loadUpdatePrefs(storage);
assert.equal(prefs.autoCheck, true);
assert.equal(shouldAutoCheck(prefs, 1000), true);
prefs = { ...prefs, lastChecked: 10_000, latestVersion: '0.6.5', skippedVersion: '0.6.5' };
saveUpdatePrefs(prefs, storage);
const reloaded = loadUpdatePrefs(storage);
assert.equal(reloaded.skippedVersion, '0.6.5');
assert.equal(shouldAutoCheck(reloaded, 10_000 + CHECK_INTERVAL_MS - 1), false);
assert.equal(shouldAutoCheck(reloaded, 10_000 + CHECK_INTERVAL_MS), true);
assert.equal(shouldShowReleaseBanner('0.6.4', '0.6.5', reloaded, false), false);
assert.equal(shouldShowReleaseBanner('0.6.4', '0.6.6', reloaded, false), true);
assert.equal(shouldShowReleaseBanner('0.6.4', '0.6.6', reloaded, true), false);
assert.equal(shouldAutoCheck({ ...reloaded, autoCheck: false }, 10_000 + CHECK_INTERVAL_MS * 2), false);

// 3b. Restricted storage: throwing localStorage getter (SecurityError) and full quota (QuotaExceededError)
const origDesc = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
try {
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    get() {
      throw new DOMException('Access is denied for this document.', 'SecurityError');
    },
  });
  assert.equal(loadUpdatePrefs().autoCheck, true);
  assert.equal(saveUpdatePrefs({ autoCheck: false }), false);
} finally {
  if (origDesc) Object.defineProperty(globalThis, 'localStorage', origDesc);
  else delete globalThis.localStorage;
}
const quotaStorage = {
  getItem: () => null,
  setItem: () => {
    throw new DOMException('QuotaExceededError', 'QuotaExceededError');
  },
};
assert.equal(loadUpdatePrefs(quotaStorage).autoCheck, true);
assert.equal(saveUpdatePrefs({ autoCheck: false }, quotaStorage), false);

// 4. Network handling: offline, rate-limit (429 / 403), timeout, prerelease, ok
assert.deepEqual(await fetchLatestStable({ online: false }), { kind: 'offline' });
assert.deepEqual(
  await fetchLatestStable({
    online: true,
    fetchImpl: async () => ({ status: 429, headers: new Headers() }),
  }),
  { kind: 'rate_limit' },
);
assert.deepEqual(
  await fetchLatestStable({
    online: true,
    fetchImpl: async () => ({ status: 403, headers: new Headers({ 'x-ratelimit-remaining': '0' }) }),
  }),
  { kind: 'rate_limit' },
);
assert.deepEqual(
  await fetchLatestStable({
    online: true,
    timeoutMs: 25,
    fetchImpl: (_url, opts) => new Promise((_, reject) => {
      opts.signal.addEventListener('abort', () => {
        const err = new Error('aborted');
        err.name = 'AbortError';
        reject(err);
      });
    }),
  }),
  { kind: 'timeout' },
);
assert.deepEqual(
  await fetchLatestStable({
    online: true,
    fetchImpl: async () => ({
      status: 200,
      headers: new Headers(),
      json: async () => ({ tag_name: 'v0.7.0-rc.1', prerelease: true, draft: false }),
    }),
  }),
  { kind: 'no_stable' },
);
assert.deepEqual(
  await fetchLatestStable({
    online: true,
    fetchImpl: async () => ({
      status: 200,
      headers: new Headers(),
      json: async () => ({
        tag_name: 'v0.6.5',
        prerelease: false,
        draft: false,
        html_url: 'https://github.com/wnzai/unrattle/releases/tag/v0.6.5',
      }),
    }),
  }),
  { kind: 'ok', version: '0.6.5', url: 'https://github.com/wnzai/unrattle/releases/tag/v0.6.5' },
);

console.log('ok - update.js unit tests passed');
