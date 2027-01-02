// UnRattle Playground. Everything runs here, in the browser: the converter is
// the same Rust code as the CLI, compiled to WebAssembly (pkg/). No request
// leaves this origin except an explicit GitHub import. Local files stay here.
import { displayPath, withSkippedFiles, github, local, dropped, safePath, sample } from './import.js';
import { ImportError } from './archive.js';
import { EXAMPLES } from './examples.js';
import { zip } from './zip.js';

import { languageMenu } from '../language.js';
import { CODE_MESSAGES, FIRST, TEXT, localizeSuggestion } from './messages.js';
import { initPlaygroundUpdates } from './update.js';

const groups = { 'UnRattle samples': 'samples', 'Upstream first_programs': 'upstream', 'Rejected on purpose': 'reject' };
const format = (message, counts) => message.replace(/\{(\d)\}/g, (_, i) => counts[i]);
// The shared report emits exclusion annotations outside its located diagnostics.
const excludedLine = /^ {4}[^\n]+: (?:outside the selected source root|not referenced as a Rust module)\. \[excluded\]$/;
let excludedCount = 0;
let sourcePaths = new Map();

const $ = (id) => document.getElementById(id);
const state = {
  lang: 'en',
  example: null, files: {}, current: '', directory: true, build: null, name: 'playground',
  crates: null, crateIndex: 0, crateResults: null, batchSummary: '',
  mode: 'strict', tab: 'rust', result: null, problemView: 'blockers', problemCategory: 'all', selectedProblem: null,
  fileFilter: 'all', importSummary: null,
};
let problemSuggestions = new Map();
const t = () => TEXT[state.lang];
const first = () => FIRST[state.lang];
let wasm;
const WASM_SLOW_MS = 8_000;
const WASM_TIMEOUT_MS = 20_000;
let wasmAttempt = 0;
let engineStatus = 'loading';
let engineController;
let updater = null;
let pendingConvert = 0;
let cancelActiveImport = () => {};
const exampleDrafts = new Map();
let importedDraft = null;
let importBannerDismissed = false;
const PENDING_RELOAD_KEY = 'unrattle-pending-reload';
const TAB_DRAFT_KEY = 'unrattle-tab-draft';
const PARKED_DRAFT_KEY = 'unrattle-parked-draft';
const RELOAD_KEY = 'unrattle-tab-reload';
const DRAFT_STORAGE_LIMIT = 256 * 1024;
let tabDraftDirty = false;
let tabDraftUnsaved = false;
let draftBannerMode = null;
let draftUnsavedDismissed = false;
let reloadingForUpdate = false;

function isExampleModified(id, draft) {
  const base = EXAMPLES.find((ex) => ex.id === id);
  if (!base || !draft?.files) return false;
  return Object.keys(draft.files).length !== Object.keys(base.files).length
    || Object.entries(draft.files).some(([path, text]) => base.files[path] !== text);
}

function exampleLabel(ex) {
  return exampleDrafts.has(ex.id) ? `${ex.name} •` : ex.name;
}

function refreshExampleLabels() {
  for (const opt of $('example')?.options ?? []) {
    const ex = opt.value && EXAMPLES.find((e) => e.id === opt.value);
    if (ex) opt.textContent = exampleLabel(ex);
  }
  renderExampleReset();
}

// Restrained per-example indicator: a `•` in the picker plus a compact Reset
// button that only appears while the current built-in example has edits.
function renderExampleReset() {
  const btn = $('example-reset');
  if (!btn) return;
  btn.hidden = !(state.example && exampleDrafts.has(state.example));
  const hint = t().draftModified || TEXT.en.draftModified;
  btn.title = hint;
  btn.setAttribute('aria-label', `${t().draftReset || TEXT.en.draftReset}: ${hint}`);
}

function safeArchiveRoot(name) {
  const cleaned = String(name ?? '')
    .replace(/[/\\:*?"<>|\x00-\x1f\x7f\u00ad\u061c\u06dd\u070f\u0890\u0891\u180e\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff\ufff9-\ufffb]/gu, '_')
    .trim()
    .replace(/^[. ]+|[. ]+$/g, '');
  if (!cleaned || /^_+$/.test(cleaned) || /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(cleaned)) {
    return 'migrated-rattle';
  }
  return cleaned;
}

function isReloadNavigation() {
  try {
    const marker = sessionStorage.getItem(RELOAD_KEY);
    sessionStorage.removeItem(RELOAD_KEY);
    // Chromium classifies recovery through its offline error document as
    // "navigate", but replaces that document at the same URL. A fresh
    // visit pushes a new entry even when it discards forward history.
    const activation = window.navigation?.activation;
    if (marker === location.href && activation?.navigationType === 'replace'
        && activation.from?.url === marker) return true;
  } catch {}
  try {
    const entry = performance.getEntriesByType?.('navigation')?.[0];
    if (entry?.type) return entry.type === 'reload';
  } catch {}
  return false;
}

function renderImportBanner() {
  const banner = $('import-banner');
  const msg = $('import-banner-message');
  if (!banner || !msg) return;
  const info = state.importSummary;
  if (importBannerDismissed || !info || state.example !== null) {
    banner.hidden = true;
    msg.textContent = '';
    return;
  }
  const parts = [
    info.skippedCount > 0
      ? format(t().importSummarySkipped || TEXT.en.importSummarySkipped, [info.importedCount, displayPath(info.source), info.skippedCount])
      : format(t().importSummary || TEXT.en.importSummary, [info.importedCount, displayPath(info.source)]),
  ];
  if (info.strippedRoot) {
    parts.push(format(t().importRootStripped || TEXT.en.importRootStripped, [displayPath(info.strippedRoot)]));
  }
  if (info.skippedCount > 0 && info.skippedSample?.length) {
    const extra = info.skippedCount > info.skippedSample.length ? ', …' : '';
    parts.push(`[${info.skippedSample.map(displayPath).join(', ')}${extra}]`);
  }
  msg.textContent = parts.join(' · ');
  if ($('import-banner-dismiss')) $('import-banner-dismiss').setAttribute('aria-label', t().updateDismiss || 'Dismiss');
  banner.hidden = false;
}

function renderDraftBanner() {
  const banner = $('draft-banner');
  if (!banner) return;
  const isWarn = draftBannerMode === 'cap' || draftBannerMode === 'quota';
  banner.classList.toggle('warn', isWarn);
  if (draftBannerMode === 'restored') {
    if ($('draft-message')) $('draft-message').textContent = t().draftRestored;
    if ($('draft-reset')) $('draft-reset').hidden = false;
    if ($('draft-save')) $('draft-save').hidden = true;
    banner.hidden = false;
  } else if (isWarn && !draftUnsavedDismissed) {
    const key = draftBannerMode === 'cap' ? 'draftCapExceeded' : 'draftUnsaved';
    if ($('draft-message')) $('draft-message').textContent = t()[key] || TEXT.en[key];
    if ($('draft-reset')) $('draft-reset').hidden = true;
    if ($('draft-save')) $('draft-save').hidden = false;
    banner.hidden = false;
  } else {
    banner.hidden = true;
  }
}

// Explicit links start clean, including on reload. Keep the previous
// snapshot in this tab for a later visit without an example or share.
function parkTabDraft() {
  try {
    const raw = sessionStorage.getItem(TAB_DRAFT_KEY);
    if (raw) {
      sessionStorage.setItem(PARKED_DRAFT_KEY, raw);
      sessionStorage.removeItem(TAB_DRAFT_KEY);
    }
  } catch {}
  resetDraftFlags();
}

function clearTabDraft() {
  resetDraftFlags();
  try {
    sessionStorage.removeItem(TAB_DRAFT_KEY);
    sessionStorage.removeItem(PARKED_DRAFT_KEY);
  } catch {}
}

function resetDraftFlags() {
  tabDraftDirty = false;
  tabDraftUnsaved = false;
  draftBannerMode = null;
  draftUnsavedDismissed = false;
  renderDraftBanner();
}

function markDraftUnsaved(reason) {
  if (draftBannerMode !== reason) draftUnsavedDismissed = false;
  tabDraftUnsaved = true;
  draftBannerMode = reason;
  renderDraftBanner();
}

function saveTabDraft() {
  if (android || !tabDraftDirty) return false;
  try {
    if (!Object.keys(state.files).every(safePath)) return false;
    const otherDrafts = [];
    for (const [id, draft] of exampleDrafts.entries()) {
      if (id === state.example) continue;
      if (Object.keys(draft.files).every(safePath)) otherDrafts.push([id, draft]);
    }
    const base = {
      v: 1,
      example: state.example,
      mode: state.mode,
      directory: state.directory,
      name: state.name,
      build: state.build,
      files: state.files,
      current: state.current,
      drafts: otherDrafts,
      crates: state.crates?.length > 1 ? state.crates : null,
      crateIndex: state.crates?.length > 1 ? state.crateIndex : 0,
    };
    if (state.example === null && importedDraft) {
      base.importedDirty = !!importedDraft.dirty;
    }
    if (mayOmitDeepFiles()) base.mayOmitDeep = true;
    const validImported = state.example !== null && importedDraft
      && Object.keys(importedDraft.files).every(safePath)
      && (!importedDraft.crates || importedDraft.crates.every((c) => Object.keys(c.files).every(safePath)));
    if (validImported && importedDraft.dirty) {
      base.imported = importedDraft;
    }
    let payload = JSON.stringify(base);
    if (payload.length > DRAFT_STORAGE_LIMIT) {
      // Non-destructive: preserve any previous valid sessionStorage snapshot intact.
      markDraftUnsaved('cap');
      return false;
    }
    if (validImported && !importedDraft.dirty) {
      const withImported = JSON.stringify({ ...base, imported: importedDraft });
      if (withImported.length <= DRAFT_STORAGE_LIMIT) payload = withImported;
    }
    sessionStorage.setItem(TAB_DRAFT_KEY, payload);
    if (sessionStorage.getItem(TAB_DRAFT_KEY) === payload) {
      tabDraftUnsaved = false;
      draftUnsavedDismissed = false;
      if (draftBannerMode === 'cap' || draftBannerMode === 'quota') {
        draftBannerMode = null;
        renderDraftBanner();
      }
      return true;
    }
  } catch {}
  // Non-destructive: never wipe or corrupt previous valid sessionStorage on quota/security error.
  markDraftUnsaved('quota');
  return false;
}

function parseCrates(rawCrates) {
  if (!Array.isArray(rawCrates) || rawCrates.length <= 1) return null;
  const out = [];
  for (const c of rawCrates) {
    if (!c || typeof c.id !== 'string' || typeof c.name !== 'string' || !c.files || typeof c.files !== 'object') {
      return null;
    }
    const files = Object.fromEntries(
      Object.entries(c.files).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'),
    );
    const names = Object.keys(files);
    if (!names.length || !names.every(safePath)) return null;
    out.push({
      id: c.id,
      name: c.name,
      directory: c.directory !== false,
      build: typeof c.build === 'string' ? c.build : null,
      files,
      current: Object.hasOwn(files, c.current) ? c.current : names[0],
    });
  }
  return out;
}

function loadTabDraft(plainVisit) {
  try {
    const raw = sessionStorage.getItem(TAB_DRAFT_KEY)
      || (plainVisit && sessionStorage.getItem(PARKED_DRAFT_KEY));
    if (!raw) return null;
    const data = JSON.parse(raw);
    if (!data || data.v !== 1 || !data.files || typeof data.files !== 'object') return null;
    const files = Object.fromEntries(Object.entries(data.files).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'));
    if (!Object.keys(files).length || !Object.keys(files).every(safePath)) return null;
    const drafts = [];
    if (Array.isArray(data.drafts)) {
      for (const item of data.drafts) {
        if (!Array.isArray(item) || typeof item[0] !== 'string' || !item[1] || !item[1].files || typeof item[1].files !== 'object') continue;
        const df = Object.fromEntries(Object.entries(item[1].files).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'));
        if (!Object.keys(df).length || !Object.keys(df).every(safePath)) continue;
        const dc = Object.hasOwn(df, item[1].current) ? item[1].current : Object.keys(df)[0];
        drafts.push([item[0], { files: df, current: dc }]);
      }
    }
    const crates = parseCrates(data.crates);
    const crateIndex = crates && Number.isInteger(data.crateIndex) && data.crateIndex >= 0 && data.crateIndex < crates.length ? data.crateIndex : 0;
    return {
      example: typeof data.example === 'string' ? data.example : null,
      mode: ['strict', 'checked', 'audit'].includes(data.mode) ? data.mode : 'strict',
      directory: !!data.directory,
      name: typeof data.name === 'string' && safePath(data.name) && !data.name.includes('/') ? data.name : 'playground',
      build: typeof data.build === 'string' ? data.build : null,
      files,
      current: Object.hasOwn(files, data.current) ? data.current : Object.keys(files)[0],
      drafts,
      crates,
      crateIndex,
      imported: parseImportedProject(data.imported),
      mayOmitDeep: data.mayOmitDeep === true,
      importedDirty: data.importedDirty !== false,
    };
  } catch {
    return null;
  }
}

function cloneCrates(crates) {
  return crates?.length > 1
    ? crates.map((c) => ({ ...c, files: { ...c.files } }))
    : null;
}

function snapshotImportedProject(src = state, dirty = importedDraft?.dirty ?? false) {
  return {
    files: { ...src.files },
    current: src.current,
    directory: !!src.directory,
    build: src.build ?? null,
    name: src.name,
    crates: cloneCrates(src.crates),
    crateIndex: src.crates?.length > 1 ? src.crateIndex : 0,
    mayOmitDeep: src.mayOmitDeep === true,
    dirty: !!dirty,
  };
}

function parseImportedProject(data) {
  if (!data || typeof data !== 'object' || !data.files || typeof data.files !== 'object') return null;
  const files = Object.fromEntries(
    Object.entries(data.files).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'),
  );
  if (!Object.keys(files).length || !Object.keys(files).every(safePath)) return null;
  const crates = parseCrates(data.crates);
  const crateIndex = crates && Number.isInteger(data.crateIndex) && data.crateIndex >= 0 && data.crateIndex < crates.length
    ? data.crateIndex
    : 0;
  return {
    files,
    current: Object.hasOwn(files, data.current) ? data.current : Object.keys(files)[0],
    directory: !!data.directory,
    build: typeof data.build === 'string' ? data.build : null,
    name: typeof data.name === 'string' && safePath(data.name) && !data.name.includes('/') ? data.name : 'playground',
    crates,
    crateIndex,
    mayOmitDeep: data.mayOmitDeep === true,
    dirty: !!data.dirty,
  };
}

function importedProjectLabel(proj) {
  const raw = (!proj.directory && proj.current)
    ? proj.current
    : (proj.name && proj.name !== 'playground' && proj.name !== 'project'
      ? proj.name
      : (proj.current || t().custom));
  const chars = [...String(raw)];
  return displayPath(chars.length > 20 ? chars.slice(0, 19).join('') + '…' : raw);
}

function importedOptionLabel() {
  const proj = state.example === null ? state : importedDraft;
  if (!proj) return t().custom;
  const label = importedProjectLabel(proj);
  return importedDraft?.dirty
    ? format(t().customDraft, [label])
    : format(t().customProject, [label]);
}

function refreshImportedOptionLabel() {
  const opt = $('example')?.options?.[0];
  if (opt && opt.value === '') opt.textContent = importedOptionLabel();
}

function saveImportedDraft(markDirty = false) {
  if (state.example !== null) return;
  const nextDirty = markDirty || !!importedDraft?.dirty;
  const dirtyChanged = !importedDraft || importedDraft.dirty !== nextDirty;
  importedDraft = snapshotImportedProject(state, nextDirty);
  if (dirtyChanged) refreshImportedOptionLabel();
}

function cancelPendingConvert() {
  if (!pendingConvert) return;
  cancelAnimationFrame(pendingConvert);
  pendingConvert = 0;
}

function saveExampleDraft() {
  if (!state.example) return;
  const draft = { files: { ...state.files }, current: state.current };
  const was = exampleDrafts.has(state.example);
  if (isExampleModified(state.example, draft)) exampleDrafts.set(state.example, draft);
  else exampleDrafts.delete(state.example);
  if (was !== exampleDrafts.has(state.example)) refreshExampleLabels();
}

function syncModeLabels() {
  document.querySelectorAll('.modes label').forEach((label) => {
    const input = label.querySelector('input[name=mode]');
    label.classList.toggle('active', !!input?.checked);
  });
}

function renderEngineStatus() {
  const failed = engineStatus === 'failed' || engineStatus === 'wasmTimeout';
  $('status').className = failed ? 'status bad' : 'status';
  let message = t()[engineStatus];
  if (engineStatus === 'failed') message = first().failed;
  if (failed && android) message = t().androidFailed;
  $('status').textContent = message;
  $('recovery').hidden = !failed && engineStatus !== 'wasmSlow';
}

function conversionError(reason = 'failed') {
  engineStatus = reason;
  wasm = undefined;
  state.result = null;
  $('download-feedback').hidden = true;
  $('excluded-report').hidden = true;
  renderEngineStatus();
  $('copy').disabled = $('download').disabled = true;
  $('out').textContent = '';
  if ($('out-gutter')) { $('out-gutter').textContent = ''; $('out-gutter').hidden = true; }
  if ($('readiness')) $('readiness').hidden = true;
  if ($('problem-filters')) { $('problem-filters').hidden = true; $('problem-filters').replaceChildren(); }
  $('problems').replaceChildren();
  $('generated').hidden = true;
}

async function loadConverter() {
  engineController?.abort();
  const controller = new AbortController();
  engineController = controller;
  const asset = new URL('./pkg/unrattle_wasm_bg.wasm', import.meta.url);
  const glue = new URL('./pkg/unrattle_wasm.js', import.meta.url);
  if (wasmAttempt) {
    asset.searchParams.set('retry', wasmAttempt);
    glue.searchParams.set('retry', wasmAttempt);
  }
  wasmAttempt++;
  engineStatus = 'loading';
  renderEngineStatus();
  const slow = setTimeout(() => {
    if (engineController !== controller) return;
    engineStatus = 'wasmSlow';
    renderEngineStatus();
  }, WASM_SLOW_MS);
  let deadline;
  try {
    // A host may answer a missing file with 404 or with a 200 HTML page, and
    // an older deploy could let the HTTP cache keep that 200 for a year. Such
    // a response is never handed to the engine. A cached-looking 200 HTML is
    // fetched once more past the HTTP cache (which replaces the bad entry), and
    // the glue's plain URL is refreshed the same way so the next ordinary load
    // works. Any other failure surfaces at once; Retry uses ?retry=N, which
    // the Service Worker sends to the network.
    // Anything not labelled application/wasm (or a generic octet-stream) is a
    // stand-in such as an HTML or text/plain page, and a redirect is never the
    // real module. Same rule as the Service Worker's WASM_TYPES.
    const type = (response) => (response.headers.get('Content-Type') || '').split(';')[0].trim().toLowerCase();
    const html = (response) => !['application/wasm', 'application/octet-stream'].includes(type(response));
    const usable = (response) => response.ok && !response.redirected && !html(response);
    const refresh = (url) => {
      const plain = new URL(url);
      plain.search = '';
      return fetch(plain, { cache: 'reload' }).catch(() => {});
    };
    const load = async () => {
      let engine;
      try {
        engine = await import(glue.href);
      } catch (cause) {
        await refresh(glue);
        throw cause;
      }
      if (wasmAttempt > 1) refresh(glue);
      let response = await fetch(asset, { signal: controller.signal });
      if (response.ok && (html(response) || response.redirected)) response = await fetch(asset, { signal: controller.signal, cache: 'reload' });
      if (!usable(response)) {
        throw new Error(`WASM unavailable: HTTP ${response.status} ${response.headers.get('Content-Type') || 'no type'}`);
      }
      await engine.default({ module_or_path: response });
      return engine;
    };
    const engine = await Promise.race([
      load(),
      new Promise((_, reject) => {
        deadline = setTimeout(() => reject(new Error('wasmTimeout')), WASM_TIMEOUT_MS);
      }),
    ]);
    if (engineController !== controller) return;
    if (wasmAttempt > 1) await updater?.repairOfflineShell?.();
    if (engineController !== controller) return;
    const ver = engine.version();
    wasm = engine;
    $('version').textContent = `v${ver}`;
    if (state.crates) fillCrates();
    convert();
    if (wasm) updater?.onWasmReady(ver);
  } catch (cause) {
    if (engineController === controller) {
      conversionError(cause.message === 'wasmTimeout' ? 'wasmTimeout' : 'failed');
    }
  } finally {
    clearTimeout(slow);
    clearTimeout(deadline);
    controller.abort();
  }
}

// ---------- highlighting ----------
const KEYWORDS = new Set('as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while requires ensures ghost'.split(' '));
const escape = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
function colSpanInLine(line, colPin) {
  if (!Number.isInteger(colPin) || colPin < 1 || !line.length) return null;
  let col = 1;
  let idx = 0;
  while (idx < line.length && col < colPin) {
    idx += line.codePointAt(idx) > 0xffff ? 2 : 1;
    col++;
  }
  if (idx >= line.length) return null;
  const rest = line.slice(idx);
  let end = idx + (line.codePointAt(idx) > 0xffff ? 2 : 1);
  const attr = /^#!?\[[^\]]*\]/.exec(rest);
  if (attr) {
    end = idx + Math.min(attr[0].length, 40);
  } else {
    const pin = /^&pin\b/.exec(rest);
    if (pin) end = idx + pin[0].length;
    else {
      const word = /^[A-Za-z0-9_\u0080-\uffff]+/.exec(rest);
      if (word) end = idx + word[0].length;
    }
  }
  return [idx, end];
}
function highlightLine(line, colPin = null) {
  const span = colSpanInLine(line, colPin);
  let pos = 0;
  return line.replace(/(\/\/.*$)|(\/\*.*?\*\/)|("(?:[^"\\]|\\.)*"?)|(#!?\[[^\]]*\]?)|([A-Za-z_][A-Za-z0-9_]*)|([^A-Za-z_"#/]+|.)/g,
    (m, lc, bc, st, at, id) => {
      const start = pos;
      const end = pos + m.length;
      pos = end;
      const cls = (lc || bc) ? 'cm' : st ? 'st' : at ? 'at' : (id && KEYWORDS.has(id)) ? 'kw' : '';
      const wrap = (text, pinned) => {
        const inner = cls ? `<span class="${cls}">${escape(text)}</span>` : escape(text);
        return pinned ? `<span class="col-target" data-col="${colPin}">${inner}</span>` : inner;
      };
      if (!span || end <= span[0] || start >= span[1]) return wrap(m, false);
      let out = '';
      if (start < span[0]) out += wrap(m.slice(0, span[0] - start), false);
      const midStart = Math.max(start, span[0]) - start;
      const midEnd = Math.min(end, span[1]) - start;
      out += wrap(m.slice(midStart, midEnd), true);
      if (end > span[1]) out += wrap(m.slice(span[1] - start), false);
      return out;
    });
}
function categoryLabel(cat) {
  const key = 'cat_' + cat;
  return t()[key] || TEXT.en[key] || cat;
}
function isDegradedEntry(entry) {
  return entry?.label === 'lowered' && entry?.code === 'UR2102';
}
function diagnosticSequenceFor(sel) {
  const entries = state.result?.entries ?? [];
  if (!sel) return [];
  const isBlocker = sel.label === 'rejected';
  const list = entries.filter((e) => (isBlocker ? e.label === 'rejected' : (e.label === 'lowered' || e.label === 'retained')));
  if (state.problemCategory && state.problemCategory !== 'all') {
    const filtered = list.filter((e) => e.category === state.problemCategory);
    if (filtered.includes(sel)) return filtered;
  }
  return list;
}
function renderSourceJumpBar() {
  const bar = $('source-jump-bar');
  if (!bar) return;
  const sel = state.selectedProblem;
  if (!sel || sourcePaths.get(sel.file) !== state.current) {
    bar.hidden = true;
    bar.replaceChildren();
    return;
  }
  const isReview = sel.label !== 'rejected';
  const isDegraded = isDegradedEntry(sel);
  const tagText = sel.label === 'rejected'
    ? (t().tagBlocker || 'blocker')
    : isDegraded
      ? (t().tagDegraded || 'runtime-only')
      : sel.label === 'lowered'
        ? (t().tagLowered || 'lowered')
        : (t().tagRetained || 'retained');
  const codeHtml = sel.code ? `<span class="sjb-code">${escape(sel.code)}</span>` : '';
  const loc = `${sel.file}:${sel.line ?? '-'}${Number.isInteger(sel.col) && sel.col > 0 ? ':' + sel.col : ''}`;
  const msg = isReview ? sel.message : diagnostic(sel);
  const hasFix = typeof sel.suggestion === 'string' && sel.suggestion.trim().length > 0;
  const fixHeading = isReview ? (t().nextLabel || 'Next') : (t().fixLabel || 'Fix');
  const fixHtml = hasFix
    ? `<span class="sjb-fix"><span class="sjb-fix-label">${escape(fixHeading)}</span>${escape(suggestion(sel.suggestion))}</span>`
    : '';
  const copyFixBtn = hasFix
    ? `<button type="button" id="sjb-copy-fix" class="sjb-btn">${escape(t().copyFix || 'Copy fix')}</button>`
    : '';
  const seq = diagnosticSequenceFor(sel);
  const seqIdx = seq.indexOf(sel);
  const navHtml = seq.length > 1 && seqIdx >= 0
    ? `<span class="sjb-nav"><button type="button" id="sjb-prev" class="sjb-step" aria-label="${escape(t().prevDiagnostic || 'Previous diagnostic')}">‹</button><span class="sjb-pos">${seqIdx + 1}/${seq.length}</span><button type="button" id="sjb-next" class="sjb-step" aria-label="${escape(t().nextDiagnostic || 'Next diagnostic')}">›</button></span>`
    : '';
  bar.className = `source-jump-bar ${isReview ? 'review' : 'blocker'}`;
  bar.innerHTML = `<div class="sjb-main" tabindex="-1"><div class="sjb-head"><span class="sjb-tag">${escape(tagText)}</span>${codeHtml}<b class="sjb-loc">${escape(loc)}</b> <span class="sjb-msg">${escape(msg)}</span></div>${fixHtml}</div><div class="sjb-actions">${navHtml}${copyFixBtn}<button type="button" id="sjb-back" class="sjb-btn sjb-back" aria-label="${escape(t().backToDiagnostics || 'Diagnostics')}">←<span>${escape(t().backToDiagnostics || 'Diagnostics')}</span></button><button type="button" id="sjb-dismiss" class="sjb-close" aria-label="${escape(t().updateDismiss || 'Dismiss')}">×</button></div>`;
  bar.hidden = false;
}
function render(text, badLines, changedLines = new Set()) {
  const lines = text.split('\n');
  const selected = state.selectedProblem;
  const pinned = selected && sourcePaths.get(selected.file) === state.current ? selected : null;
  const pinLine = pinned?.line;
  const pinCol = pinned?.col;
  $('highlight').innerHTML = lines.map((line, i) => {
    const n = i + 1;
    const cls = badLines.has(n) ? ' bad' : changedLines.has(n) ? ' changed' : '';
    const html = highlightLine(line, n === pinLine ? pinCol : null);
    return `<span class="ln${cls}" data-line="${n}">${html || ' '}</span>`;
  }).join('');
  $('gutter').innerHTML = lines.map((_, i) => {
    const n = i + 1;
    const title = escape(t().review);
    if (badLines.has(n)) return `<span class="g-ln bad" data-line="${n}" title="${title}">${n}</span>`;
    if (changedLines.has(n)) return `<span class="g-ln changed" data-line="${n}" title="${title}">${n}</span>`;
    return `<span class="g-ln" data-line="${n}">${n}</span>`;
  }).join('\n');
  const input = $('input');
  input.style.height = '0';
  input.style.height = `${Math.max(input.scrollHeight, $('highlight').scrollHeight)}px`;
  if (pinned) markJump('highlight', 'gutter', pinned.line);
  renderSourceJumpBar();
}
function renderCurrentSource() {
  const entries = state.result?.entries ?? [];
  const bad = new Set(entries.filter((e) => e.label === 'rejected' && sourcePaths.get(e.file) === state.current).map((e) => e.line));
  const changed = new Set(entries.filter((e) => e.label === 'lowered' && sourcePaths.get(e.file) === state.current).map((e) => e.line));
  render(state.files[state.current] ?? '', bad, changed);
}

// ---------- conversion ----------
// Keep the original diagnostic in the downloadable, CLI-identical report.
function diagnostic(entryOrMsg) {
  const isObj = entryOrMsg && typeof entryOrMsg === 'object';
  const message = isObj ? entryOrMsg.message : String(entryOrMsg ?? '');
  if (state.lang === 'en') return message;
  const code = isObj ? entryOrMsg.code : null;
  if (code && CODE_MESSAGES[code]) {
    const localized = t()[CODE_MESSAGES[code]];
    if (localized) return localized;
  }
  if (message.startsWith("Rattle's Drop derive")) return t().dropDerive;
  if (message.startsWith('Unsafe Rust requires review') || message.startsWith('Unsafe attribute')) return t().unsafeCode;
  if (message.startsWith('Unsupported Rattle attribute')) return t().attribute;
  if (/^(requires|ensures|total_if|panics_only_if|canceled|always|spec) /.test(message) || message.startsWith('Unconverted ')) return t().contract;
  if (message.includes('pinned reference') || message.includes('`pin` parameter modifier')) return t().pin;
  if (message.startsWith('AnTT proof/specification')) return t().antt;
  if (message.startsWith('Build-dependent macro')) return t().buildMacro;
  if (message.includes('numeric main exit status')) return t().exitStatus;
  if (message.includes('#[path') || message.startsWith('Explicit module path')) return t().pathAttr;
  if (message.includes('async Send check')) return t().asyncSend;
  if (message.includes('not dyn-compatible')) return t().dynAsync;
  if (message.includes('named impl alias')) return t().namedImpl;
  if (message.startsWith('crate_edition') || message.startsWith('conflicting crate_edition')) return t().edition;
  if (message.startsWith('no .rt or .rs source files') || message.startsWith('directory needs a conventional')) return t().noEntry;
  if (message.startsWith('Unsupported or invalid Rust syntax')) return t().syntax;
  if (message.includes('has no source file') || message.includes('refers to another file')) return t().module;
  if (message.includes('#![dialect(Rust)]')) return t().dialect;
  return t().manual;
}

// Fix suggestions keep the converter's English in MIGRATION.md and
// downloads; on screen they follow the interface language.
const suggestion = (text) => localizeSuggestion(text, state.lang);

function computeReadiness(result) {
  if (result.readiness && typeof result.readiness.convertible_pct === 'number') {
    return result.readiness;
  }
  const [convertible, blocked, proofs, issues] = result.counts ?? [0, 0, 0, 0];
  const total = convertible + blocked;
  const ready = total > 0 && blocked === 0 && proofs === 0 && issues === 0;
  const pct = total === 0 ? 0 : ready ? 100 : blocked === 0
    ? Math.min(99, Math.floor((convertible * 100) / (total + proofs + issues)))
    : Math.floor((convertible * 100) / total);
  const blockerItems = result.entries.filter((e) => e.label === 'rejected').length;
  const reviewItems = result.entries.filter((e) => e.label === 'lowered' || e.label === 'retained').length;
  return {
    ready_to_compile: ready,
    convertible_files: convertible,
    total_source_files: total,
    convertible_pct: pct,
    review_items: reviewItems,
    blocker_items: blockerItems,
    markdown: result.report,
  };
}

function problemKey(e) {
  return `${e.file}:${e.line ?? 0}:${e.col ?? 0}:${e.label}:${e.message}`;
}

let reportOrigin = null;
function restoreProblem() {
  // An intermediate conversion can remove the diagnostic between typing
  // and Backspace. Reuse the original target only for this exact document.
  const previous = state.selectedProblem ?? (reportOrigin?.files === state.files
    && reportOrigin.file === state.current && reportOrigin.text === state.files[state.current]
    ? reportOrigin.entry : null);
  if (!previous) return;
  const candidates = state.result.entries.filter(e => e.file === previous.file && e.label === previous.label);
  const matches = candidates.filter(e => e.message === previous.message);
  state.selectedProblem = matches.find(e => e.line === previous.line && e.col === previous.col)
    ?? (matches.length === 1 ? matches[0] : null)
    ?? candidates.find(e => e.line === previous.line && e.col === previous.col && e.snippet === previous.snippet)
    ?? null;
}

function markJump(code, gutter, line, scroll = false) {
  for (const id of [code, gutter]) {
    $(id).querySelectorAll('.jump-target, .out-jump-target').forEach(el =>
      el.classList.remove('jump-target', 'jump-pulse', 'out-jump-target'));
  }
  if (!Number.isInteger(line) || line < 1) return;
  const target = $(code).querySelector(`[data-line="${line}"]`);
  if (!target) return;
  target.classList.add(code === 'out' ? 'out-jump-target' : 'jump-target');
  $(gutter).querySelector(`[data-line="${line}"]`)?.classList.add('jump-target');
  if (scroll) {
    const scroller = target.closest('.editor, .output-view');
    if (scroller) {
      const sRect = scroller.getBoundingClientRect();
      const tRect = target.getBoundingClientRect();
      const top = scroller.scrollTop + (tRect.top - sRect.top) - Math.max(0, (scroller.clientHeight - tRect.height) / 2);
      // A second smooth scroll on the other axis cancels the first on long lines.
      const col = target.querySelector('.col-target')?.getBoundingClientRect();
      let left = scroller.scrollLeft;
      if (col && (col.left < sRect.left + 64 || col.right > sRect.right - 24)) {
        left += col.left - sRect.left - Math.max(64, sRect.width * 0.3);
      }
      scroller.scrollTo({ top, left });
    } else {
      target.scrollIntoView({ block: 'center' });
    }
  }
}

function outputTarget() {
  const r = state.result;
  if (!state.selectedProblem || !r?.write || state.mode === 'audit') return null;
  return r.output_targets?.[r.entries.indexOf(state.selectedProblem)] ?? null;
}

function renderProblemsAndReadiness() {
  const r = state.result;
  const strip = $('readiness');
  const filterBar = $('problem-filters');
  if (!r) {
    if (strip) strip.hidden = true;
    if (filterBar) { filterBar.hidden = true; filterBar.replaceChildren(); }
    $('problems').replaceChildren();
    return;
  }
  const problems = r.entries.filter((e) => e.label === 'rejected');
  const reviews = r.entries.filter((e) => e.label === 'lowered' || e.label === 'retained');
  const info = computeReadiness(r);
  const degradedCount = typeof info.degraded_items === 'number'
    ? info.degraded_items
    : reviews.filter(isDegradedEntry).length;
  const compatibleCount = typeof info.compatible_files === 'number' ? info.compatible_files : 0;

  if (state.problemView === 'blockers' && problems.length === 0) {
    state.problemView = 'none';
  } else if (state.problemView === 'none' && problems.length > 0 && state.problemView !== 'collapsed') {
    state.problemView = 'blockers';
  } else if (state.problemView === 'reviews' && reviews.length === 0) {
    state.problemView = problems.length > 0 ? 'blockers' : 'none';
  }

  const activeAll = state.problemView === 'blockers'
    ? problems
    : state.problemView === 'reviews'
      ? reviews
      : [];

  const catCounts = new Map();
  for (const e of activeAll) {
    const cat = e.category || 'syntax';
    catCounts.set(cat, (catCounts.get(cat) ?? 0) + 1);
  }
  if (state.problemCategory !== 'all' && !catCounts.has(state.problemCategory)) {
    state.problemCategory = 'all';
  }
  const active = state.problemCategory === 'all'
    ? activeAll
    : activeAll.filter((e) => (e.category || 'syntax') === state.problemCategory);

  if (strip) {
    const fillEl = $('readiness-fill');
    const pctEl = $('readiness-pct');
    const compatEl = $('readiness-compatible');
    const degradedBtn = $('readiness-degraded');
    const blockBtn = $('readiness-blockers');
    const revBtn = $('readiness-reviews');
    const collapseBtn = $('readiness-collapse');
    const readinessTone = info.ready_to_compile ? 'ok' : info.convertible_pct > 0 ? 'partial' : 'bad';

    if (fillEl) {
      fillEl.style.width = `${Math.max(0, Math.min(100, info.convertible_pct))}%`;
      fillEl.className = readinessTone;
    }

    pctEl.textContent = format(t().readyPct, [info.convertible_pct, info.convertible_files, info.total_source_files]);
    pctEl.className = `pill status-pill ${readinessTone}`;

    if (compatEl) {
      if (compatibleCount > 0 && info.total_source_files >= 2) {
        compatEl.textContent = format(t().compatibleCount || TEXT.en.compatibleCount, [compatibleCount]);
        compatEl.hidden = false;
      } else {
        compatEl.hidden = true;
      }
    }

    if (degradedBtn) {
      if (degradedCount > 0) {
        const degradedOpen = state.problemView === 'reviews' && state.problemCategory === 'contract';
        degradedBtn.textContent = format(t().degradedCount || TEXT.en.degradedCount, [degradedCount]);
        degradedBtn.title = t().degradedTitle || TEXT.en.degradedTitle;
        degradedBtn.setAttribute('aria-pressed', String(degradedOpen));
        degradedBtn.hidden = false;
      } else {
        degradedBtn.hidden = true;
      }
    }

    const blockersOpen = state.problemView === 'blockers' && problems.length > 0;
    blockBtn.textContent = format(t().blockersCount, [problems.length]);
    blockBtn.className = problems.length ? 'pill pill-btn bad' : 'pill pill-btn';
    blockBtn.disabled = problems.length === 0;
    blockBtn.setAttribute('aria-pressed', String(blockersOpen));
    blockBtn.setAttribute('aria-expanded', String(blockersOpen));

    const reviewsOpen = state.problemView === 'reviews' && reviews.length > 0;
    revBtn.textContent = format(t().reviewsCount, [reviews.length]);
    revBtn.className = reviews.length ? 'pill pill-btn info' : 'pill pill-btn';
    revBtn.disabled = reviews.length === 0;
    revBtn.setAttribute('aria-pressed', String(reviewsOpen));
    revBtn.setAttribute('aria-expanded', String(reviewsOpen));

    if (collapseBtn) {
      collapseBtn.hidden = activeAll.length === 0;
      collapseBtn.setAttribute('aria-label', t().collapseList || 'Collapse list');
      collapseBtn.title = t().collapseList || 'Collapse list';
    }

    strip.hidden = false;
  }

  if (filterBar) {
    const focused = filterBar.contains(document.activeElement) ? document.activeElement.dataset.cat : null;
    filterBar.setAttribute('aria-label', t().filterCategoriesAria || TEXT.en.filterCategoriesAria);
    if (activeAll.length > 0 && catCounts.size >= 2) {
      const chips = [
        `<button type="button" class="cat-chip" data-cat="all" aria-pressed="${state.problemCategory === 'all'}">${escape(t().filterAll || 'All')} (${activeAll.length})</button>`,
        ...[...catCounts.entries()].map(([cat, count]) =>
          `<button type="button" class="cat-chip" data-cat="${escape(cat)}" aria-pressed="${state.problemCategory === cat}">${escape(categoryLabel(cat))} (${count})</button>`),
      ];
      filterBar.innerHTML = chips.join('');
      filterBar.hidden = false;
      if (focused) [...filterBar.children].find(chip => chip.dataset.cat === focused)?.focus({ preventScroll: true });
    } else {
      filterBar.hidden = true;
      filterBar.replaceChildren();
    }
  }

  const indices = new Map(r.entries.map((e, i) => [e, i]));
  const grouped = [...active];
  problemSuggestions = new Map();
  let prevFile = null;
  $('problems').innerHTML = grouped.map((e, idx) => {
    const isGroupStart = prevFile !== null && prevFile !== e.file;
    prevFile = e.file;
    const isReview = e.label !== 'rejected';
    const isDegraded = isDegradedEntry(e);
    const key = problemKey(e);
    const isSelected = state.selectedProblem === e;
    const cls = [isReview ? 'review' : '', isGroupStart ? 'group-start' : '', isSelected ? 'selected' : ''].filter(Boolean).join(' ');
    const badge = isReview
      ? `<span class="entry-tag${isDegraded ? ' degraded' : ''}">${escape(isDegraded ? (t().tagDegraded || 'runtime-only') : (e.label === 'lowered' ? t().tagLowered : t().tagRetained))}</span>`
      : '';
    const codeBadge = e.code ? `<span class="entry-code">${escape(e.code)}</span>` : '';
    const catBadge = e.category ? `<span class="entry-cat">${escape(categoryLabel(e.category))}</span>` : '';
    const msg = isReview ? e.message : diagnostic(e);
    const colHtml = Number.isInteger(e.col) && e.col > 0 ? `<span class="entry-col">:${e.col}</span>` : '';
    const snippetHtml = e.snippet ? `<code class="entry-snippet">${escape(e.snippet)}</code>` : '';
    let fixHtml = '';
    if (typeof e.suggestion === 'string' && e.suggestion.trim()) {
      const fixText = suggestion(e.suggestion);
      problemSuggestions.set(String(idx), fixText);
      const fixHeading = isReview ? (t().nextLabel || 'Next') : (t().fixLabel || 'Fix');
      const copyLabel = t().copyFix || 'Copy fix';
      fixHtml = `<div class="entry-fix"><span class="entry-fix-text"><span class="entry-fix-label">${escape(fixHeading)}</span>${escape(fixText)}</span><button type="button" class="entry-fix-copy" data-fix-idx="${idx}">${escape(copyLabel)}</button></div>`;
    }
    const colAttr = Number.isInteger(e.col) && e.col > 0 ? ` data-col="${e.col}"` : '';
    const codeAttr = e.code ? ` data-code="${escape(e.code)}"` : '';
    const catAttr = e.category ? ` data-category="${escape(e.category)}"` : '';
    const safeLine = Number.isInteger(e.line) ? e.line : 1;
    const jump = Number.isInteger(e.line) && e.line > 0 && sourcePaths.has(e.file)
      ? `<button type="button" class="entry-jump" aria-label="${escape(t().jumpToSource)} ${escape(e.file)}:${safeLine}${colAttr ? ':' + e.col : ''}">→</button>`
      : '';
    return `<li${cls ? ` class="${cls}"` : ''} tabindex="0"${isSelected ? ' aria-current="true"' : ''} data-index="${indices.get(e)}" data-key="${escape(key)}" data-file="${escape(e.file)}" data-line="${safeLine}"${colAttr}${codeAttr}${catAttr}><span class="entry-main"><span class="entry-head">${badge}${codeBadge}${catBadge}<b class="entry-loc">${escape(e.file)}:${e.line ?? '-'}${colHtml}</b> <span class="entry-msg">${escape(msg)}</span></span>${snippetHtml}${fixHtml}</span>${jump}</li>`;
  }).join('');
}

function fileStatusCounts() {
  const entries = state.result?.entries ?? [];
  const statuses = new Map();
  let blocked = 0;
  let attention = 0;
  let clean = 0;
  for (const name of Object.keys(state.files)) {
    const display = displayPath(name);
    const fileEntries = entries.filter((e) => e.file === display);
    const rej = fileEntries.filter((e) => e.label === 'rejected').length;
    const rev = fileEntries.filter((e) => e.label === 'lowered' || e.label === 'retained').length;
    const kind = rej > 0 ? 'blocked' : rev > 0 ? 'attention' : 'clean';
    if (kind === 'blocked') blocked++;
    else if (kind === 'attention') attention++;
    else clean++;
    statuses.set(name, { kind, rej, rev });
  }
  return { statuses, counts: { all: statuses.size, blocked, attention, clean } };
}

function renderFileBar() {
  const bar = $('file-bar');
  const list = $('file-list');
  const filters = $('file-filters');
  if (!bar || !list || !filters) return;
  const names = Object.keys(state.files);
  if (names.length < 2) {
    bar.hidden = true;
    list.replaceChildren();
    return;
  }
  const { statuses, counts } = fileStatusCounts();
  if (state.fileFilter !== 'all' && counts[state.fileFilter] === 0) {
    state.fileFilter = 'all';
  }
  const labels = {
    all: `${t().filterAll || 'All'} (${counts.all})`,
    blocked: `${t().filterBlocked || 'Blocked'} (${counts.blocked})`,
    attention: `${t().filterAttention || 'Attention'} (${counts.attention})`,
    clean: `${t().filterClean || 'Clean'} (${counts.clean})`,
  };
  for (const btn of filters.querySelectorAll('[data-filter]')) {
    const key = btn.dataset.filter;
    btn.textContent = labels[key];
    btn.disabled = key !== 'all' && counts[key] === 0;
    btn.setAttribute('aria-pressed', String(state.fileFilter === key));
  }
  const visible = names.filter((name) => state.fileFilter === 'all' || statuses.get(name)?.kind === state.fileFilter);
  if (!visible.length) {
    list.innerHTML = `<span class="file-empty">${escape(t().noMatchingFiles || 'No files match this filter.')}</span>`;
  } else {
    list.innerHTML = visible.map((name) => {
      const st = statuses.get(name) ?? { kind: 'clean', rej: 0, rev: 0 };
      const active = name === state.current;
      const badge = st.rej > 0
        ? `<span class="fc-badge">${st.rej} ✗</span>`
        : st.rev > 0
          ? `<span class="fc-badge">${st.rev}</span>`
          : '';
      return `<button type="button" role="listitem" class="file-chip status-${st.kind}" data-file="${escape(name)}"${active ? ' aria-current="true"' : ''}><span>${escape(displayPath(name))}</span>${badge}</button>`;
    }).join('');
  }
  bar.hidden = false;
}

function mayOmitDeepFiles() {
  return state.example === null && state.mayOmitDeep === true;
}
// MIGRATION.md as shown and downloaded: the converter's report, plus a note
// when the browser may have left files out of a folder import.
function reportText(result) {
  const report = withSkippedFiles(result.report, state.importSummary?.skippedPaths);
  if (!mayOmitDeepFiles()) return report;
  return report.replace(/\n*$/, '\n\n') + '> ' + TEXT.en.folderMayOmit + '\n';
}
function convert(cachedResult = null) {
  cancelPendingConvert();
  if (!wasm) {
    render(state.files[state.current] ?? '', new Set());
    return;
  }
  const previousResult = state.result;
  try {
    if (cachedResult && Array.isArray(cachedResult.entries)) {
      state.result = cachedResult;
    } else {
      const pairs = Object.entries(state.files).flat();
      state.result = JSON.parse(wasm.migrate(pairs, state.directory, state.name, state.build ?? undefined, state.mode));
      if (state.crateResults && state.crates) {
        state.crateResults[state.crateIndex] = state.result;
        refreshBatchSummary();
      }
    }
  } catch {
    wasm = undefined;
    render(state.files[state.current] ?? '', new Set());
    conversionError();
    return;
  }
  if (state.result !== previousResult) {
    excludedCount = state.result.report.split('\n').filter(line => excludedLine.test(line)).length;
    $('download-feedback').hidden = true;
  }
  $('excluded-report').hidden = excludedCount === 0;
  $('excluded-report').textContent = format(t().excludedCount, [excludedCount]);
  $('recovery').hidden = true;
  $('copy').disabled = $('download').disabled = false;
  $('download').textContent = state.result.write && state.mode !== 'audit' ? first().cargo : t().downloadReport;
  const problems = state.result.entries.filter((e) => e.label === 'rejected');
  const status = $('status');
  const heading = state.mode === 'audit' ? t().audit : state.result.write ? t().ok : format(t().blocked, [problems.length]);
  const parts = [heading, format(t().summary, state.result.counts)];
  if (state.batchSummary) parts.unshift(state.batchSummary + ' ·');
  const mayOmit = mayOmitDeepFiles();
  if (mayOmit) parts.push('·', t().folderMayOmit || TEXT.en.folderMayOmit);
  status.textContent = parts.join(' ');
  status.className = problems.length || !state.result.write ? 'status bad' : mayOmit ? 'status warn' : 'status ok';
  restoreProblem();
  renderProblemsAndReadiness();
  const menu = $('generated');
  const selected = menu.value;
  menu.replaceChildren(new Option(t().all, ''));
  for (const [path] of state.result.files) menu.append(new Option('src/' + displayPath(path), path));
  for (const [path] of state.result.extra_files ?? []) menu.append(new Option(displayPath(path), path));
  const allPaths = [
    ...state.result.files.map(([p]) => p),
    ...(state.result.extra_files ?? []).map(([p]) => p),
  ];
  menu.value = allPaths.includes(selected) ? selected : '';
  menu.setAttribute('aria-label', t().output);
  showOutput();
  const bad = new Set(problems.filter((e) => sourcePaths.get(e.file) === state.current).map((e) => e.line));
  const changed = new Set(state.result.entries.filter((e) => e.label === 'lowered' && sourcePaths.get(e.file) === state.current).map((e) => e.line));
  render(state.files[state.current] ?? '', bad, changed);
  [...$('file').options].forEach((o) => {
    const n = problems.filter((e) => sourcePaths.get(e.file) === o.value).length;
    const display = displayPath(o.value);
    o.textContent = n ? `${display}  (${n} ✗)` : display;
  });
  renderFileBar();
}
function emptyOutput() {
  return state.mode === 'audit' ? t().auditOnly : t().noRust;
}
function generatedRust() {
  const r = state.result;
  if (!r.write || state.mode === 'audit') return '// ' + emptyOutput();
  const val = $('generated').value;
  if (val) {
    const inSrc = r.files.find(([path]) => path === val);
    if (inSrc) return inSrc[1];
    const inExtra = (r.extra_files ?? []).find(([path]) => path === val);
    if (inExtra) return inExtra[1];
  }
  const combined = [
    ...r.files.map(([p, text]) => ['src/' + p, text]),
    ...(r.extra_files ?? []),
  ];
  return combined.map(([p, rust]) => (combined.length > 1 ? `// ===== ${displayPath(p)} =====\n` : '') + rust).join('\n');
}
// Only link locations backed by a structured entry, never arbitrary report text.
function reportHtml(text, entries) {
  const locations = new Map();
  entries.forEach((entry, index) => {
    const { file, line, col, code, category } = entry;
    if (!sourcePaths.has(file) || !line || !col) return;
    const loc = `${file}:${line}:${col}`;
    const prefix = `      rule: ${code} (${category}) | loc: `;
    locations.set(prefix + loc, { prefix, loc, index });
  });
  return text.split('\n').map(line => {
    const match = locations.get(line);
    if (match) {
      const { prefix, loc, index } = match;
      const current = entries[index] === state.selectedProblem ? ' aria-current="true"' : '';
      return escape(prefix) + `<button type="button" class="report-jump" data-index="${index}"${current} aria-label="${escape(t().jumpToSource)} ${escape(loc)}">${escape(loc)}</button>`;
    }
    return excludedLine.test(line) ? `<span class="excluded-line" tabindex="-1">${escape(line)}</span>` : escape(line);
  }).join('\n');
}

function showOutput(scroll = false) {
  const r = state.result;
  if (!r || state.tab === 'source') return;
  const totalOut = r.files.length + (r.extra_files?.length ?? 0);
  $('generated').hidden = state.tab !== 'rust' || !r.write || state.mode === 'audit' || totalOut < 2;
  const isRustCode = state.tab === 'rust' && r.write && state.mode !== 'audit';
  const text = state.tab === 'rust' ? generatedRust() : state.tab === 'report' ? reportText(r) : (r.write && state.mode !== 'audit' ? r.manifest : emptyOutput());
  const outGutter = $('out-gutter');
  if (state.tab === 'rust') {
    const lines = text.split('\n');
    let prevAddedPath = false;
    const loweredLine = lines.map((line) => {
      const lowered = isRustCode && (
        line.includes('/* UnRattle:')
        || line.includes('::std::process::ExitCode')
        || line.includes('__unrattle_main')
        || line.includes('UnRattle requires failed')
        || line.includes('UnRattle ensures failed')
        || (prevAddedPath && line.trimStart().startsWith('#[path = "'))
      );
      prevAddedPath = line.includes('/* UnRattle: added #[path]');
      return lowered;
    });
    $('out').innerHTML = lines.map((line, i) => {
      const n = i + 1;
      const html = highlightLine(line);
      const cls = loweredLine[i] ? 'out-ln diff-note' : 'out-ln';
      return `<span class="${cls}" data-line="${n}">${html}</span>`;
    }).join('\n');
    if (outGutter) {
      if (isRustCode) {
        outGutter.innerHTML = lines.map((_, i) => {
          const n = i + 1;
          return loweredLine[i]
            ? `<span class="g-ln changed" data-line="${n}">${n}</span>`
            : `<span class="g-ln" data-line="${n}">${n}</span>`;
        }).join('\n');
        outGutter.hidden = false;
      } else {
        outGutter.textContent = '';
        outGutter.hidden = true;
      }
    }
    const target = outputTarget();
    if (target && target[0] === $('generated').value) markJump('out', 'out-gutter', target[1], scroll);
  } else {
    $('out').innerHTML = state.tab === 'report' ? reportHtml(text, r.entries) : escape(text);
    if (outGutter) {
      outGutter.textContent = '';
      outGutter.hidden = true;
    }
  }
}

// ---------- sharing via URL hash ----------
function binary(bytes) {
  let text = '';
  for (let i = 0; i < bytes.length; i += 8192) text += String.fromCharCode(...bytes.subarray(i, i + 8192));
  return text;
}
const toBase64Url = (bytes) => btoa(binary(bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const fromBase64Url = (s) => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
function encodeState() {
  const payload = JSON.stringify({ v: 1, m: state.mode, d: state.directory, n: state.name, b: state.build, f: state.files, c: state.current });
  return `#code=${toBase64Url(new TextEncoder().encode(payload))}`;
}
function decodeHash() {
  const match = location.hash.match(/^#code=([A-Za-z0-9_-]+)$/);
  if (!match) return null;
  try {
    const data = JSON.parse(new TextDecoder().decode(fromBase64Url(match[1])));
    if (data.v !== 1 || typeof data.f !== 'object') return null;
    const files = Object.fromEntries(Object.entries(data.f).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'));
    if (!Object.keys(files).length || !Object.keys(files).every(safePath)) return null;
    return { mode: ['strict', 'checked', 'audit'].includes(data.m) ? data.m : 'strict', directory: !!data.d,
      name: typeof data.n === 'string' && safePath(data.n) && !data.n.includes('/') ? data.n : 'playground', build: typeof data.b === 'string' ? data.b : null,
      files, current: Object.hasOwn(files, data.c) ? data.c : Object.keys(files)[0] };
  } catch { return null; }
}

// ---------- UI ----------
let langEpoch = 0;
function applyLanguage() {
  langEpoch++;
  clearFlashButtons();
  document.title = 'UnRattle · ' + t().title;
  $('file').setAttribute('aria-label', t().file);
  $('input').setAttribute('aria-label', t().source);
  document.querySelector('.brand').href = '../?lang=' + state.lang;
  const mirror = location.hostname === 'unrattle.pages.dev' ? 'unrattle.online' : 'unrattle.pages.dev';
  $('wasm-mirror').href = `https://${mirror}/playground/?lang=${state.lang}`;
  $('wasm-cli').href = `../?lang=${state.lang}#install`;
  document.querySelectorAll('[data-i18n]').forEach((el) => { el.textContent = t()[el.dataset.i18n]; });
  document.querySelectorAll('[data-first]').forEach(el => { el.textContent = first()[el.dataset.first]; });
  if ($('draft-dismiss')) $('draft-dismiss').setAttribute('aria-label', t().updateDismiss);
  renderDraftBanner();
  renderImportBanner();
  if (!wasm) renderEngineStatus();
  fillExamples();
  updater?.refreshLabels();
  if (state.result) convert();
}
function fillExamples() {
  const select = $('example');
  select.innerHTML = '';
  if (state.example === null || importedDraft !== null) {
    select.append(new Option(importedOptionLabel(), ''));
  }
  const sections = new Map();
  for (const ex of EXAMPLES) {
    if (!sections.has(ex.group)) { const g = document.createElement('optgroup'); g.label = t()[groups[ex.group]]; sections.set(ex.group, g); select.append(g); }
    sections.get(ex.group).append(new Option(exampleLabel(ex), ex.id));
  }
  select.value = state.example ?? '';
  renderExampleReset();
}
function loadFiles(files, current) {
  reportOrigin = null;
  state.files = { ...files };
  state.current = current;
  const fileSelect = $('file');
  fileSelect.innerHTML = '';
  sourcePaths = new Map();
  for (const name of Object.keys(state.files)) {
    const display = displayPath(name);
    sourcePaths.set(display, name);
    fileSelect.append(new Option(display, name));
  }
  fileSelect.value = current;
  fileSelect.hidden = Object.keys(state.files).length < 2;
  $('input').value = state.files[current];
}
function crateOptionLabel(crate, res) {
  if (!res) return displayPath(crate.id);
  const rejected = res.entries.find((e) => e.label === 'rejected');
  if (res.write && !rejected) return `✓ ${displayPath(crate.id)}`;
  const loc = rejected ? `${rejected.file}:${rejected.line ?? 1}` : 'blocked';
  return `✗ ${displayPath(crate.id)} (${loc})`;
}
function refreshBatchSummary() {
  const select = $('crate');
  if (!state.crates || state.crates.length < 2 || !state.crateResults) {
    state.batchSummary = '';
    return;
  }
  let okCount = 0;
  state.crates.forEach((crate, idx) => {
    const res = state.crateResults[idx];
    if (res && res.write && !res.entries.some((e) => e.label === 'rejected')) okCount++;
    if (select.options[idx]) select.options[idx].textContent = crateOptionLabel(crate, res);
  });
  state.batchSummary = `${okCount}/${state.crates.length} crates`;
}
function fillCrates() {
  const select = $('crate');
  if (!state.crates || state.crates.length < 2) {
    select.hidden = true;
    select.innerHTML = '';
    state.crateResults = null;
    state.batchSummary = '';
    return;
  }
  select.innerHTML = '';
  state.crateResults = new Array(state.crates.length).fill(null);
  state.crates.forEach((crate, idx) => {
    let res = null;
    if (wasm) {
      try {
        res = JSON.parse(wasm.migrate(Object.entries(crate.files).flat(), true, crate.name, crate.build ?? undefined, state.mode));
        state.crateResults[idx] = res;
      } catch {}
    }
    select.append(new Option(crateOptionLabel(crate, res), String(idx)));
  });
  select.value = String(state.crateIndex);
  select.hidden = false;
  refreshBatchSummary();
}
function selectCrate(index) {
  if (!state.crates || !state.crates[index]) return;
  cancelActiveImport();
  cancelPendingConvert();
  state.crateIndex = index;
  const c = state.crates[index];
  const current = Object.hasOwn(c.files, c.current) ? c.current : Object.keys(c.files)[0];
  c.current = current;
  state.files = { ...c.files };
  state.current = current;
  state.directory = c.directory;
  state.build = c.build;
  state.name = c.name;
  state.problemView = 'blockers';
  state.problemCategory = 'all';
  state.selectedProblem = null;
  state.fileFilter = 'all';
  loadFiles(c.files, current);
  $('generated').value = '';
  convert(state.crateResults?.[index] ?? null);
}
function loadExample(id) {
  cancelActiveImport();
  cancelPendingConvert();
  const ex = EXAMPLES.find((e) => e.id === id) ?? EXAMPLES[0];
  state.example = ex.id;
  state.crates = null;
  state.crateIndex = 0;
  state.batchSummary = '';
  fillCrates();
  state.directory = ex.directory;
  state.build = ex.build;
  state.name = ex.name;
  state.problemView = 'blockers';
  state.problemCategory = 'all';
  state.selectedProblem = null;
  state.fileFilter = 'all';
  state.importSummary = null;
  renderImportBanner();
  const draft = exampleDrafts.get(ex.id);
  const files = draft ? draft.files : ex.files;
  const names = Object.keys(files);
  const current = draft && Object.hasOwn(files, draft.current)
    ? draft.current
    : names.find((n) => /(^|\/)main\.r[ts]$/.test(n)) ?? names.find((n) => /lib\.r[ts]$/.test(n)) ?? names[0];
  loadFiles(files, current);
  fillExamples();
  $('generated').value = '';
  convert();
}

// One-click reset for the current built-in example. Other examples' edits and
// any imported draft stay in this tab; once nothing is left the tab snapshot
// is dropped so a later reload starts clean.
function resetExample(id) {
  exampleDrafts.delete(id);
  loadExample(id);
  if (exampleDrafts.size || importedDraft?.dirty) {
    tabDraftDirty = true;
    saveTabDraft();
  } else {
    clearTabDraft();
  }
}
function loadImportedDraft() {
  if (!importedDraft) return;
  cancelActiveImport();
  cancelPendingConvert();
  state.example = null;
  state.mayOmitDeep = importedDraft.mayOmitDeep;
  state.directory = importedDraft.directory;
  state.build = importedDraft.build;
  state.name = importedDraft.name;
  state.crates = cloneCrates(importedDraft.crates);
  state.crateIndex = state.crates ? importedDraft.crateIndex : 0;
  state.batchSummary = '';
  state.problemView = 'blockers';
  state.problemCategory = 'all';
  state.selectedProblem = null;
  state.fileFilter = 'all';
  fillCrates();
  const files = state.crates ? state.crates[state.crateIndex].files : importedDraft.files;
  const current = state.crates ? state.crates[state.crateIndex].current : importedDraft.current;
  loadFiles(files, current);
  fillExamples();
  $('generated').value = '';
  convert(state.crateResults?.[state.crateIndex] ?? null);
}
function flash(message) {
  const status = $('status');
  status.textContent = message;
  status.className = 'status';
}
function announce(message) {
  const toast = $('toast');
  if (!toast) return;
  toast.textContent = '';
  requestAnimationFrame(() => { toast.textContent = message; });
}
const activeFlashButtons = new Set();
function clearFlashButtons() {
  for (const btn of activeFlashButtons) {
    clearTimeout(Number(btn.dataset.flashTimer || 0));
    if (btn.dataset.i18n) btn.textContent = t()[btn.dataset.i18n] ?? btn.dataset.origLabel ?? btn.textContent;
    else if (btn.dataset.origLabel) btn.textContent = btn.dataset.origLabel;
    delete btn.dataset.origLabel;
    delete btn.dataset.flashTimer;
    btn.classList.remove('copied');
  }
  activeFlashButtons.clear();
}
function flashButton(btn, message, ok = true, epoch = langEpoch) {
  if (message) announce(message);
  if (!btn || epoch !== langEpoch) return;
  if (!btn.dataset.origLabel) btn.dataset.origLabel = btn.textContent;
  clearTimeout(Number(btn.dataset.flashTimer || 0));
  activeFlashButtons.add(btn);
  btn.textContent = ok ? '✓' : '×';
  btn.classList.toggle('copied', ok);
  btn.dataset.flashTimer = String(setTimeout(() => {
    activeFlashButtons.delete(btn);
    if (epoch !== langEpoch) return;
    if (btn.dataset.i18n) btn.textContent = t()[btn.dataset.i18n] ?? btn.dataset.origLabel ?? btn.textContent;
    else if (btn.dataset.origLabel) btn.textContent = btn.dataset.origLabel;
    delete btn.dataset.origLabel;
    delete btn.dataset.flashTimer;
    btn.classList.remove('copied');
  }, 1300));
}
function downloadText(filename, content, mime = 'text/markdown;charset=utf-8') {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([content], { type: mime }));
  link.download = filename;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

function formatImportBytes(bytes) {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
  if (bytes >= 1024) return `${Math.max(1, Math.round(bytes / 1024))} KiB`;
  return `${bytes} B`;
}

function enableImports() {
  let request = 0;
  let controller = null;
  let slowTimer;
  let retryUrl;
  function clearProgress() {
    clearTimeout(slowTimer);
    $('import-slow').hidden = true;
    const bar = $('progress');
    bar.removeAttribute('value');
    bar.removeAttribute('max');
    bar.removeAttribute('aria-valuetext');
    bar.hidden = true;
    const label = $('progress-text');
    if (label) {
      label.hidden = true;
      label.textContent = '';
    }
    $('cancel').hidden = true;
  }
  function cancelImport(showCancelled = false) {
    if (!controller && $('progress').hidden) return;
    controller?.abort();
    controller = null;
    request++;
    clearProgress();
    if (showCancelled) {
      $('status').className = 'status';
      $('status').textContent = t().importCancelled || TEXT.en.importCancelled;
    }
  }
  cancelActiveImport = () => cancelImport(false);
  $('cancel').onclick = () => cancelImport(true);
  async function open(start, error, remoteUrl = null) {
    $('import-retry').hidden = true;
    controller?.abort();
    controller = new AbortController();
    clearProgress();
    $('progress').hidden = $('cancel').hidden = false;
    const id = ++request;
    if (remoteUrl !== null) slowTimer = setTimeout(() => { $('import-slow').hidden = false; }, 8000);
    flash(t().busy);
    try {
      const data = await start(controller.signal, (value, max, info) => {
        if (id !== request) return;
        const bar = $('progress');
        const label = $('progress-text');
        if (info?.phase === 'tree') {
          if (info.loaded > 0 && info.total && info.loaded <= info.total) {
            bar.max = info.total;
            bar.value = info.loaded;
            const loadedText = formatImportBytes(info.loaded);
            const totalText = formatImportBytes(info.total);
            const detail = `${loadedText} / ${totalText}`;
            bar.setAttribute('aria-valuetext', detail);
            if (label) { label.textContent = detail; label.hidden = false; }
            flash(format(t().readingTreeProgress || TEXT.en.readingTreeProgress, [loadedText, totalText]));
          } else if (info.loaded > 0) {
            bar.removeAttribute('value');
            bar.removeAttribute('max');
            const detail = formatImportBytes(info.loaded);
            bar.setAttribute('aria-valuetext', detail);
            if (label) { label.textContent = detail; label.hidden = false; }
            flash(format(t().readingTreeBytes || TEXT.en.readingTreeBytes, [detail]));
          } else {
            bar.removeAttribute('value');
            bar.removeAttribute('max');
            bar.removeAttribute('aria-valuetext');
            if (label) { label.textContent = ''; label.hidden = true; }
            flash(t().readingTree || TEXT.en.readingTree);
          }
          return;
        }
        if (typeof value === 'number' && typeof max === 'number' && max > 0) {
          if (value > 0) {
            bar.max = max;
            bar.value = value;
          } else {
            bar.removeAttribute('value');
            bar.removeAttribute('max');
          }
          const detail = `${value}/${max}`;
          bar.setAttribute('aria-valuetext', detail);
          if (label) { label.textContent = detail; label.hidden = false; }
        }
      });
      if (id !== request) return;
      const existingImport = state.example === null ? state : importedDraft;
      const replacing = existingImport !== null && (
        state.example === null
          ? (importedDraft?.dirty || tabDraftDirty || state.name === data.name
              || Object.keys(data.files).some(path => Object.hasOwn(state.files, path)))
          : importedDraft.dirty
      );
      if (replacing && !confirm(format(t().replaceImport, [displayPath(existingImport.current)]))) {
        convert();
        return;
      }
      cancelPendingConvert();
      clearTabDraft();
      history.replaceState(null, '', location.pathname + location.search);
      Object.assign(state, data, {
        example: null,
        crateIndex: 0,
        batchSummary: '',
        problemView: 'blockers',
        problemCategory: 'all',
        selectedProblem: null,
        fileFilter: 'all',
        mayOmitDeep: data.mayOmitDeep === true,
        importSummary: data.importSummary ?? null,
      });
      importedDraft = snapshotImportedProject(state, false);
      fillCrates();
      loadFiles(data.files, data.current);
      fillExamples();
      importBannerDismissed = false;
      renderImportBanner();
      $('generated').value = '';
      $('tab-rust').click();
      convert(state.crateResults?.[0] ?? null);
      if (exampleDrafts.size) {
        tabDraftDirty = true;
        saveTabDraft();
      }
    } catch (cause) {
      if (id !== request) return;
      importBannerDismissed = true;
      renderImportBanner();
      if (remoteUrl !== null) {
        retryUrl = remoteUrl;
        $('import-retry').hidden = false;
      }
      $('status').className = 'status bad';
      if (cause instanceof ImportError) {
        const template = t()[cause.key] || TEXT.en[cause.key] || t()[error];
        $('status').textContent = format(template, cause.args.map(displayPath));
      } else {
        $('status').textContent = (remoteUrl !== null && cause.name === 'TimeoutError' ? t().githubTimeout : t()[error]) + (cause.message && cause.name !== 'TimeoutError' ? ' · ' + cause.message : '');
      }
    } finally {
      if (id === request) {
        controller = null;
        clearProgress();
      }
    }
  }
  for (const [button, picker] of [['open', 'single'], ['folder', 'directory']]) {
    $(button).onclick = () => $(picker).click();
    $(picker).onchange = e => {
      const files = [...e.target.files];
      // WebKit builds the folder picker's file list by recursing with one open
      // directory per level; past roughly 250 levels it silently skips the rest
      // and the page cannot see what was left out. The picker gives no entries
      // to re-walk, so warn on every WebKit folder pick instead of showing a
      // clean success. Drag and drop uses the Entries API and is checked.
      const webkitFolderPicker = navigator.vendor === 'Apple Computer, Inc.';
      const mayOmitDeep = picker === 'directory' && webkitFolderPicker;
      if (files.length) open(async signal => {
        const data = await local(files.map(f => [f.webkitRelativePath || f.name, f]), signal);
        data.mayOmitDeep = mayOmitDeep;
        return data;
      }, 'badLocal');
      e.target.value = '';
    };
  }
  const openGithub = (url) => open((signal, progress) => github(url, signal, progress), 'badURL', url);
  $('imports').onsubmit = e => { e.preventDefault(); openGithub($('url').value); };
  $('import-retry').onclick = () => openGithub(retryUrl);
  $('url').oninput = () => { $('import-retry').hidden = true; };
  $('sample').onclick = () => { $('url').value = sample; $('imports').requestSubmit(); };
  document.addEventListener('dragover', e => { e.preventDefault(); $('imports').classList.add('over'); });
  document.addEventListener('dragleave', () => $('imports').classList.remove('over'));
  document.addEventListener('drop', e => {
    e.preventDefault();
    $('imports').classList.remove('over');
    const hasFiles = e.dataTransfer?.files?.length > 0
      || [...(e.dataTransfer?.items ?? [])].some(item => item.kind === 'file');
    if (!hasFiles) return;
    open(signal => dropped(e.dataTransfer, signal), 'badLocal');
  });
  $('generated').onchange = () => showOutput();
  $('example').addEventListener('input', () => cancelActiveImport());
}

function saveSourceZip() {
  const entries = new Map();
  for (const crate of state.crates ?? [state]) {
    const prefix = state.crates ? crate.id + '/' : '';
    for (const [path, text] of Object.entries(crate.files)) entries.set(prefix + path, text);
    if (crate.build !== null) entries.set(prefix + 'BUILD.bazel', crate.build);
  }
  downloadZip('playground-source.zip', [...entries]);
}

function downloadZip(filename, entries) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([zip(entries)], { type: 'application/zip' }));
  link.download = filename;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

function savePendingReloadState() {
  try {
    if (!Object.keys(state.files).every(safePath)) return false;
    const otherDrafts = [];
    for (const [id, draft] of exampleDrafts.entries()) {
      if (id === state.example) continue;
      if (Object.keys(draft.files).every(safePath)) otherDrafts.push([id, draft]);
    }
    const snapshot = {
      example: state.example,
      mode: state.mode,
      directory: state.directory,
      name: state.name,
      build: state.build,
      files: state.files,
      current: state.current,
    };
    if (state.crates?.length > 1) {
      snapshot.crates = state.crates;
      snapshot.crateIndex = state.crateIndex;
    }
    if (state.example === null && importedDraft && !importedDraft.dirty) {
      snapshot.importedDirty = false;
    }
    if (mayOmitDeepFiles()) snapshot.mayOmitDeep = true;
    const validImported = state.example !== null && importedDraft
      && Object.keys(importedDraft.files).every(safePath)
      && (!importedDraft.crates || importedDraft.crates.every((c) => Object.keys(c.files).every(safePath)));
    if (validImported && importedDraft.dirty) {
      snapshot.imported = importedDraft;
    }
    let payload = JSON.stringify(snapshot);
    if (payload.length > DRAFT_STORAGE_LIMIT) return false;
    const extras = {};
    if (otherDrafts.length) extras.drafts = otherDrafts;
    if (validImported && !importedDraft.dirty) extras.imported = importedDraft;
    if (Object.keys(extras).length) {
      const withExtras = JSON.stringify({ ...snapshot, ...extras });
      if (withExtras.length <= DRAFT_STORAGE_LIMIT) payload = withExtras;
    }
    sessionStorage.setItem(PENDING_RELOAD_KEY, payload);
    if (sessionStorage.getItem(PENDING_RELOAD_KEY) === payload) {
      reloadingForUpdate = true;
      try { sessionStorage.removeItem(TAB_DRAFT_KEY); } catch {}
      return true;
    }
  } catch {}
  try { sessionStorage.removeItem(PENDING_RELOAD_KEY); } catch {}
  return false;
}

function consumePendingReloadState() {
  try {
    const raw = sessionStorage.getItem(PENDING_RELOAD_KEY);
    if (!raw) return null;
    sessionStorage.removeItem(PENDING_RELOAD_KEY);
    const data = JSON.parse(raw);
    if (!data || !data.files || typeof data.files !== 'object') return null;
    const files = Object.fromEntries(Object.entries(data.files).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'));
    if (!Object.keys(files).length || !Object.keys(files).every(safePath)) return null;
    const drafts = [];
    if (Array.isArray(data.drafts)) {
      for (const item of data.drafts) {
        if (!Array.isArray(item) || typeof item[0] !== 'string' || !item[1] || !item[1].files || typeof item[1].files !== 'object') continue;
        const df = Object.fromEntries(Object.entries(item[1].files).filter(([k, v]) => typeof k === 'string' && typeof v === 'string'));
        if (!Object.keys(df).length || !Object.keys(df).every(safePath)) continue;
        const dc = Object.hasOwn(df, item[1].current) ? item[1].current : Object.keys(df)[0];
        drafts.push([item[0], { files: df, current: dc }]);
      }
    }
    const crates = parseCrates(data.crates);
    const crateIndex = crates && Number.isInteger(data.crateIndex) && data.crateIndex >= 0 && data.crateIndex < crates.length ? data.crateIndex : 0;
    return {
      example: typeof data.example === 'string' ? data.example : null,
      mode: ['strict', 'checked', 'audit'].includes(data.mode) ? data.mode : 'strict',
      directory: !!data.directory,
      name: typeof data.name === 'string' && safePath(data.name) && !data.name.includes('/') ? data.name : 'playground',
      build: typeof data.build === 'string' ? data.build : null,
      files,
      current: Object.hasOwn(files, data.current) ? data.current : Object.keys(files)[0],
      drafts,
      crates,
      crateIndex,
      imported: parseImportedProject(data.imported),
      mayOmitDeep: data.mayOmitDeep === true,
      importedDirty: data.importedDirty !== false,
    };
  } catch {
    return null;
  }
}

const android = window.UnRattleAndroid;
async function main() {
  if (android) {
    for (const el of document.querySelectorAll('#url, #folder, #sample, #share, #export-report, [type=submit], .privacy, footer a, #recovery a')) el.hidden = true;
    $('single').removeAttribute('accept');
    document.querySelector('.brand').removeAttribute('href');
  }
  updater = initPlaygroundUpdates({
    android,
    getVersion: () => wasm?.version?.() || '',
    getText: t,
    onBeforeReload: savePendingReloadState,
    onSaveSource: saveSourceZip,
    elements: {
      banner: $('update-banner'),
      message: $('update-message'),
      refreshBtn: $('update-refresh'),
      saveBtn: $('update-save'),
      link: $('update-link'),
      skipBtn: $('update-skip'),
      autoCheckbox: $('update-auto'),
      dismissBtn: $('update-dismiss'),
      checkBtn: $('check-updates'),
      statusEl: $('update-status'),
    },
  });
  languageMenu((lang) => { state.lang = lang; applyLanguage(); });
  const wantImport = !android && location.hash === '#import';
  if (!android && !wantImport && matchMedia('(max-width: 860px)').matches) $('import-tools').open = false;
  if (wantImport) {
    $('import-tools').open = true;
    if (!matchMedia('(max-width: 860px)').matches) requestAnimationFrame(() => $('url').focus());
  }
  window.__unrattleBooted = true;
  $('retry').onclick = loadConverter;
  // A valid incoming share starts a new project, including when only the
  // fragment changes and the browser keeps the previous document alive.
  function loadShare(shared) {
    cancelActiveImport();
    cancelPendingConvert();
    parkTabDraft();
    exampleDrafts.clear();
    try {
      sessionStorage.removeItem(RELOAD_KEY);
      sessionStorage.removeItem(PENDING_RELOAD_KEY);
    } catch {}
    Object.assign(state, {
      mode: shared.mode, directory: shared.directory, name: shared.name, build: shared.build,
      example: null, crates: null, crateIndex: 0, importSummary: null, mayOmitDeep: false,
      problemView: 'blockers', problemCategory: 'all', selectedProblem: null, fileFilter: 'all',
    });
    fillCrates();
    loadFiles(shared.files, shared.current);
    importedDraft = snapshotImportedProject(state, false);
    renderImportBanner();
    $('generated').value = '';
  }
  const restored = !android && consumePendingReloadState();
  const isReload = !android && isReloadNavigation();
  const param = !android ? new URLSearchParams(location.search).get('example') : null;
  const explicit = param === 'word_frequency' || EXAMPLES.some(ex => ex.id === param);
  const incoming = restored ? null : decodeHash();
  const plainVisit = !explicit && !incoming;
  const tabDraft = !android && !restored && (isReload || plainVisit) ? loadTabDraft(plainVisit) : null;
  // A share link can predate edits made in the current tab.
  const shared = tabDraft ? null : incoming;
  if (shared) {
    loadShare(shared);
  } else if (restored) {
    if (location.hash.startsWith('#code=')) history.replaceState(null, '', location.pathname + location.search);
    for (const [id, draft] of restored.drafts ?? []) exampleDrafts.set(id, draft);
    Object.assign(state, {
      mode: restored.mode,
      directory: restored.directory,
      name: restored.name,
      build: restored.build,
      example: restored.example,
      mayOmitDeep: restored.mayOmitDeep,
      crates: restored.crates ?? null,
      crateIndex: restored.crateIndex ?? 0,
      batchSummary: '',
    });
    loadFiles(restored.files, restored.current);
    saveExampleDraft();
    importedDraft = restored.example === null
      ? snapshotImportedProject(state, restored.importedDirty)
      : (restored.imported ?? null);
    // Keep restored edits durable across any subsequent manual browser reload.
    const baseEx = restored.example ? EXAMPLES.find((e) => e.id === restored.example) : null;
    const modified = !baseEx || restored.drafts?.length > 0 || restored.crates?.length > 1
      || !!restored.imported?.dirty
      || Object.keys(restored.files).length !== Object.keys(baseEx.files).length
      || Object.entries(restored.files).some(([k, v]) => !Object.hasOwn(baseEx.files, k) || baseEx.files[k] !== v);
    if (modified) {
      tabDraftDirty = true;
      saveTabDraft();
    }
  } else if (tabDraft) {
    if (location.hash.startsWith('#code=')) history.replaceState(null, '', location.pathname + location.search);
    for (const [id, draft] of tabDraft.drafts) exampleDrafts.set(id, draft);
    Object.assign(state, {
      mode: tabDraft.mode,
      directory: tabDraft.directory,
      name: tabDraft.name,
      build: tabDraft.build,
      example: tabDraft.example,
      mayOmitDeep: tabDraft.mayOmitDeep,
      crates: tabDraft.crates,
      crateIndex: tabDraft.crateIndex,
      batchSummary: '',
    });
    loadFiles(tabDraft.files, tabDraft.current);
    saveExampleDraft();
    importedDraft = tabDraft.example === null
      ? snapshotImportedProject(state, tabDraft.importedDirty)
      : (tabDraft.imported ?? null);
    tabDraftDirty = true;
    draftBannerMode = 'restored';
    renderDraftBanner();
  } else {
    if (explicit && !isReload) parkTabDraft();
    const requested = param === 'word_frequency' ? 'upstream/word_frequency'
      : (param && EXAMPLES.some((e) => e.id === param) ? param : 'samples/structs_traits');
    loadExample(requested);
  }
  document.querySelector(`input[name=mode][value=${state.mode}]`).checked = true;
  syncModeLabels();
  fillExamples();
  convert();

  enableImports();
  $('draft-reset')?.addEventListener('click', () => {
    const targetId = state.example;
    exampleDrafts.clear();
    importedDraft = null;
    clearTabDraft();
    const param = !android ? new URLSearchParams(location.search).get('example') : null;
    const fallback = param === 'word_frequency' ? 'upstream/word_frequency'
      : (param && EXAMPLES.some((e) => e.id === param) ? param : 'samples/structs_traits');
    loadExample(targetId ?? fallback);
  });
  $('example-reset')?.addEventListener('click', () => {
    if (state.example) resetExample(state.example);
  });
  $('draft-save')?.addEventListener('click', saveSourceZip);
  $('draft-dismiss')?.addEventListener('click', () => {
    if (draftBannerMode === 'cap' || draftBannerMode === 'quota') draftUnsavedDismissed = true;
    else draftBannerMode = null;
    renderDraftBanner();
  });
  $('import-banner-dismiss')?.addEventListener('click', () => {
    importBannerDismissed = true;
    renderImportBanner();
  });
  if (!android) {
    window.addEventListener('beforeunload', (e) => {
      try {
        if (tabDraftDirty) sessionStorage.setItem(RELOAD_KEY, location.href);
        else sessionStorage.removeItem(RELOAD_KEY);
      } catch {}
      if (tabDraftDirty && tabDraftUnsaved && !reloadingForUpdate) {
        e.preventDefault();
        e.returnValue = '';
      }
    });
  }
  $('example').addEventListener('change', (e) => {
    history.replaceState(null, '', location.pathname + location.search);
    if (e.target.value) {
      if (state.example === null) saveImportedDraft();
      loadExample(e.target.value);
      saveTabDraft();
    } else if (importedDraft) {
      loadImportedDraft();
      saveTabDraft();
    }
  });
  $('crate').addEventListener('change', (e) => {
    selectCrate(Number(e.target.value));
    saveImportedDraft();
    saveTabDraft();
  });
  $('file').addEventListener('change', (e) => {
    cancelActiveImport();
    state.current = e.target.value;
    if (state.crates?.[state.crateIndex]) state.crates[state.crateIndex].current = state.current;
    if (state.example && exampleDrafts.has(state.example)) exampleDrafts.get(state.example).current = state.current;
    saveImportedDraft();
    $('input').value = state.files[state.current];
    saveTabDraft();
    convert();
  });
  $('file-filters')?.addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-filter]');
    if (!btn || btn.disabled) return;
    state.fileFilter = btn.dataset.filter;
    renderFileBar();
  });
  $('file-list')?.addEventListener('click', (e) => {
    const chip = e.target.closest('button[data-file]');
    if (!chip) return;
    const target = chip.dataset.file;
    if (!Object.hasOwn(state.files, target) || target === state.current) return;
    cancelActiveImport();
    state.current = target;
    if (state.crates?.[state.crateIndex]) state.crates[state.crateIndex].current = state.current;
    if (state.example && exampleDrafts.has(state.example)) exampleDrafts.get(state.example).current = state.current;
    saveImportedDraft();
    $('file').value = state.current;
    $('input').value = state.files[state.current];
    saveTabDraft();
    convert(state.result);
  });
  $('input').addEventListener('input', (e) => {
    cancelActiveImport();
    state.files[state.current] = e.target.value;
    if (state.crates?.[state.crateIndex]) {
      state.crates[state.crateIndex].files[state.current] = e.target.value;
      state.crates[state.crateIndex].current = state.current;
      if (state.crateResults) state.crateResults[state.crateIndex] = null;
    }
    saveExampleDraft();
    saveImportedDraft(true);
    tabDraftDirty = true;
    saveTabDraft();
    cancelPendingConvert();
    pendingConvert = requestAnimationFrame(() => { pendingConvert = 0; convert(); });
  });
  document.querySelectorAll('input[name=mode]').forEach((r) => r.addEventListener('change', (e) => {
    cancelPendingConvert();
    state.mode = e.target.value;
    syncModeLabels();
    fillCrates();
    saveTabDraft();
    convert(state.crateResults?.[state.crateIndex] ?? null);
  }));
  document.querySelectorAll('[data-tab]').forEach((b) => b.addEventListener('click', () => {
    state.tab = b.dataset.tab;
    document.querySelector('main').dataset.view = state.tab;
    document.querySelectorAll('[data-tab]').forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    showOutput(true);
  }));
  document.querySelector('.tabs')?.addEventListener('keydown', (e) => {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) return;
    const visibleTabs = [...document.querySelectorAll('.tabs [data-tab]')].filter((el) => getComputedStyle(el).display !== 'none');
    const idx = visibleTabs.indexOf(document.activeElement);
    if (idx === -1) return;
    e.preventDefault();
    const next = e.key === 'Home' ? 0
      : e.key === 'End' ? visibleTabs.length - 1
      : (idx + (e.key === 'ArrowRight' ? 1 : -1) + visibleTabs.length) % visibleTabs.length;
    visibleTabs[next].focus();
    visibleTabs[next].click();
  });
  matchMedia('(max-width: 860px)').addEventListener('change', (event) => {
    if (!event.matches && state.tab === 'source') $('tab-rust').click();
  });
  function lineColToOffset(text, lineNum, colNum) {
    const targetLine = Math.max(1, Number(lineNum) || 1);
    const targetCol = Math.max(1, Number(colNum) || 1);
    let line = 1;
    let idx = 0;
    while (line < targetLine && idx < text.length) {
      const nl = text.indexOf('\n', idx);
      if (nl === -1) return text.length;
      idx = nl + 1;
      line++;
    }
    const lineEnd = text.indexOf('\n', idx);
    const end = lineEnd === -1 ? text.length : lineEnd;
    // Rust counts Unicode scalar values, textarea offsets count UTF-16 units.
    let col = 1;
    while (idx < end && col < targetCol) {
      idx += text.codePointAt(idx) > 0xffff ? 2 : 1;
      col++;
    }
    return idx;
  }
  function focusSourceLine(lineNum, colNum) {
    const safeLine = Number.parseInt(lineNum, 10) || 1;
    renderCurrentSource();
    markJump('highlight', 'gutter', safeLine, true);
    const lineEl = $('highlight').querySelector('.jump-target');
    lineEl?.classList.add('jump-pulse');
    if (matchMedia('(max-width: 860px)').matches) {
      $('source-jump-bar').scrollIntoView({ block: 'start' });
    }
    const input = $('input');
    if (input) {
      const pos = lineColToOffset(input.value, safeLine, colNum);
      try { input.setSelectionRange(pos, pos); } catch {}
    }
  }
  function focusOutputLine() {
    const target = outputTarget();
    if (!target) return;
    $('generated').value = target[0];
    if (state.tab !== 'rust' && !matchMedia('(max-width: 860px)').matches) {
      $('tab-rust').click();
    } else {
      showOutput(true);
    }
  }
  let returnTab = 'rust';
  let fromReportLink = false;
  function selectDiagnosticEntry(entry, moveFocus = false) {
    if (!entry || !state.result) return;
    state.selectedProblem = entry;
    const entryIndex = state.result.entries.indexOf(entry);
    document.querySelectorAll('#problems li.selected').forEach((el) => {
      el.classList.remove('selected');
      el.removeAttribute('aria-current');
    });
    const matchedLi = entryIndex >= 0
      ? document.querySelector(`#problems li[data-index="${entryIndex}"]`)
      : null;
    if (matchedLi) {
      matchedLi.classList.add('selected');
      matchedLi.setAttribute('aria-current', 'true');
      matchedLi.scrollIntoView({ block: 'nearest' });
    }
    const file = sourcePaths.get(entry.file);
    if (file === undefined) {
      renderCurrentSource();
      if (entry.file === 'BUILD.bazel' && state.result.write && state.mode !== 'audit') $('tab-manifest').click();
      else if (outputTarget()) focusOutputLine();
      else $('tab-report').click();
      return;
    }
    if (state.tab !== 'source') returnTab = state.tab;
    const hiddenByFilter = state.fileFilter !== 'all' &&
      fileStatusCounts().statuses.get(file)?.kind !== state.fileFilter;
    if (hiddenByFilter) state.fileFilter = 'all';
    if (file !== state.current) {
      state.current = file;
      if (state.crates?.[state.crateIndex]) state.crates[state.crateIndex].current = file;
      if (exampleDrafts.has(state.example)) exampleDrafts.get(state.example).current = file;
      saveImportedDraft();
      saveTabDraft();
      $('file').value = file;
      $('input').value = state.files[file];
      convert(state.result);
    } else if (hiddenByFilter) {
      renderFileBar();
    }
    if (matchMedia('(max-width: 860px)').matches) $('tab-source').click();
    const list = $('file-list');
    const chip = list.querySelector('[aria-current=true]');
    if (chip) list.scrollLeft += chip.getBoundingClientRect().left - list.getBoundingClientRect().left;
    reportOrigin = fromReportLink ? { files: state.files, file, text: state.files[file], entry } : null;
    // Both panes are visible on desktop. A deferred reveal would steal
    // the caret if editing starts in the same frame as this jump.
    focusSourceLine(entry.line ?? 1, entry.col);
    if (state.tab === 'report') showOutput();
    else focusOutputLine();
    if (moveFocus && fromReportLink && state.tab === 'report') {
      $('input').focus({ preventScroll: true });
    } else if (moveFocus) {
      const summary = $('source-jump-bar').querySelector('.sjb-main');
      summary?.focus({ preventScroll: true });
      summary?.scrollIntoView({ block: 'nearest' });
    }
  }
  function activateProblem(item, moveFocus) {
    if (!item || !state.result) return;
    fromReportLink = item.matches('.report-jump');
    selectDiagnosticEntry(state.result.entries[Number(item.dataset.index)], moveFocus);
  }
  $('source-pane').addEventListener('keydown', e => {
    if (e.key !== 'Escape' || e.isComposing) return;
    // On wide screens the editor and the report are visible together. Focus
    // inside the jump bar always came from a diagnostic, so return it there.
    const inBar = $('source-jump-bar').contains(e.target);
    if (!inBar && state.tab !== 'source' && !(state.tab === 'report' && reportOrigin)) return;
    // The transient result may have hidden the bar. Flush before testing it.
    if (fromReportLink && e.target === $('input') && pendingConvert) convert();
    const bar = $('source-jump-bar');
    if (bar.hidden || !(bar.contains(e.target) || (fromReportLink && e.target === $('input')))) return;
    e.preventDefault();
    $('sjb-back')?.click();
  });
  $('source-jump-bar')?.addEventListener('click', async (e) => {
    if (e.target.closest('#sjb-prev') || e.target.closest('#sjb-next')) {
      const seq = diagnosticSequenceFor(state.selectedProblem);
      const curIdx = seq.indexOf(state.selectedProblem);
      if (seq.length > 1 && curIdx >= 0) {
        const delta = e.target.closest('#sjb-prev') ? -1 : 1;
        selectDiagnosticEntry(seq[(curIdx + delta + seq.length) % seq.length], e.detail === 0);
      }
      return;
    }
    if (e.target.closest('#sjb-dismiss')) {
      reportOrigin = null;
      state.selectedProblem = null;
      document.querySelectorAll('#problems li.selected').forEach((el) => {
        el.classList.remove('selected');
        el.removeAttribute('aria-current');
      });
      renderCurrentSource();
      showOutput();
      $('input').focus({ preventScroll: true });
      return;
    }
    if (e.target.closest('#sjb-back')) {
      // Remap the selection before looking up the live return target.
      if (pendingConvert) convert();
      reportOrigin = null;
      const sel = state.selectedProblem;
      if (sel) {
        const wantView = sel.label === 'rejected' ? 'blockers' : 'reviews';
        const needResetCat = state.problemCategory !== 'all' && sel.category !== state.problemCategory;
        if (state.problemView !== wantView || needResetCat) {
          state.problemView = wantView;
          if (needResetCat) state.problemCategory = 'all';
          renderProblemsAndReadiness();
        }
      } else if (state.problemView === 'collapsed' || state.problemView === 'none') {
        const entries = state.result?.entries ?? [];
        const hasBlockers = entries.some((x) => x.label === 'rejected');
        const hasReviews = entries.some((x) => x.label === 'lowered' || x.label === 'retained');
        state.problemView = hasBlockers ? 'blockers' : hasReviews ? 'reviews' : 'none';
        renderProblemsAndReadiness();
      }
      if (matchMedia('(max-width: 860px)').matches) $('tab-' + returnTab).click();
      // A report jump can re-render both panes. Resolve the live link again.
      const reportLink = fromReportLink && state.tab === 'report' && document.querySelector('.report-jump[aria-current=true]');
      const target = reportLink || document.querySelector('#problems li.selected')
        || (!$('readiness-blockers')?.disabled ? $('readiness-blockers') : null)
        || (!$('readiness-reviews')?.disabled ? $('readiness-reviews') : null)
        || $('tab-rust');
      if (target) {
        target.scrollIntoView({ block: 'nearest' });
        target.focus({ preventScroll: false });
      }
      return;
    }
    const copyBtn = e.target.closest('#sjb-copy-fix');
    if (copyBtn && state.selectedProblem?.suggestion) {
      const epoch = langEpoch;
      try {
        await navigator.clipboard.writeText(suggestion(state.selectedProblem.suggestion));
        flashButton(copyBtn, t().copiedFix || t().copied, true, epoch);
      } catch {
        flashButton(copyBtn, t().copyError, false, epoch);
      }
    }
  });
  $('copy-source')?.addEventListener('click', async () => {
    const epoch = langEpoch;
    const text = state.files[state.current] ?? '';
    try {
      await navigator.clipboard.writeText(text);
      flashButton($('copy-source'), t().copiedSource || t().copied, true, epoch);
    } catch {
      flashButton($('copy-source'), t().copyError, false, epoch);
    }
  });
  $('out').addEventListener('click', e => {
    const button = e.target.closest('.report-jump');
    if (button) activateProblem(button, true);
  });
  $('problems').addEventListener('click', async (e) => {
    const copyBtn = e.target.closest('button.entry-fix-copy');
    if (copyBtn) {
      e.stopPropagation();
      const fixText = problemSuggestions.get(copyBtn.dataset.fixIdx);
      if (!fixText) return;
      const epoch = langEpoch;
      try {
        await navigator.clipboard.writeText(fixText);
        flashButton(copyBtn, t().copiedFix || t().copied, true, epoch);
      } catch {
        flashButton(copyBtn, t().copyError, false, epoch);
      }
      return;
    }
    activateProblem(e.target.closest('li'), e.detail === 0);
  });
  $('problems').addEventListener('keydown', (e) => {
    if (e.target.closest('button')) return;
    if (e.key === 'Enter' || e.key === ' ') {
      const item = e.target.closest('li');
      if (item) { e.preventDefault(); activateProblem(item, true); }
    }
  });
  $('readiness-degraded')?.addEventListener('click', () => {
    const alreadyOpen = state.problemView === 'reviews' && state.problemCategory === 'contract';
    if (alreadyOpen) {
      state.problemView = 'collapsed';
      state.problemCategory = 'all';
    } else {
      state.problemView = 'reviews';
      state.problemCategory = 'contract';
    }
    renderProblemsAndReadiness();
    renderSourceJumpBar();
  });
  $('readiness-blockers')?.addEventListener('click', () => {
    state.problemView = state.problemView === 'blockers' ? 'collapsed' : 'blockers';
    state.problemCategory = 'all';
    renderProblemsAndReadiness();
    renderSourceJumpBar();
  });
  $('readiness-reviews')?.addEventListener('click', () => {
    const isAllReviewsOpen = state.problemView === 'reviews' && state.problemCategory === 'all';
    state.problemView = isAllReviewsOpen ? 'collapsed' : 'reviews';
    state.problemCategory = 'all';
    renderProblemsAndReadiness();
    renderSourceJumpBar();
  });
  $('readiness-collapse')?.addEventListener('click', () => {
    state.problemView = 'collapsed';
    state.problemCategory = 'all';
    renderProblemsAndReadiness();
  });
  $('problem-filters')?.addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-cat]');
    if (!btn) return;
    state.problemCategory = btn.dataset.cat;
    renderProblemsAndReadiness();
    renderSourceJumpBar();
  });
  $('excluded-report').addEventListener('click', () => {
    $('tab-report').click();
    const first = $('out').querySelector('.excluded-line');
    first?.focus({ preventScroll: true });
    first?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  });
  $('copy-report')?.addEventListener('click', async () => {
    if (!state.result) return;
    const epoch = langEpoch;
    const md = computeReadiness(state.result).markdown || state.result.report;
    try {
      await navigator.clipboard.writeText(md);
      flashButton($('copy-report'), t().copiedReport, true, epoch);
    } catch {
      flashButton($('copy-report'), t().copyError, false, epoch);
    }
  });
  $('export-report')?.addEventListener('click', () => {
    if (!state.result) return;
    const md = computeReadiness(state.result).markdown || state.result.report;
    const filename = `${safeArchiveRoot(state.name)}-readiness.md`;
    downloadText(filename, md);
    flashButton($('export-report'), `${t().exportedReport || t().downloaded} ${filename}`, true);
  });
  $('copy').addEventListener('click', async () => {
    const epoch = langEpoch;
    const text = $('out').textContent;
    try {
      await navigator.clipboard.writeText(text);
      flashButton($('copy'), t().copied, true, epoch);
    } catch {
      flashButton($('copy'), t().copyError, false, epoch);
    }
  });
  $('download').addEventListener('click', () => {
    const r = state.result;
    const isCargoProject = Boolean(r.write && state.mode !== 'audit');
    const root = `${safeArchiveRoot(state.name)}-${isCargoProject ? 'rs' : 'migration-report'}`;
    const entries = [[`${root}/MIGRATION.md`, reportText(r)]];
    if (isCargoProject) {
      entries.push(
        [`${root}/Cargo.toml`, r.manifest],
        ...r.files.map(([p, rust]) => [`${root}/src/${p}`, rust]),
        ...(r.extra_files ?? []).map(([p, text]) => [`${root}/${p}`, text]),
      );
    }
    if (android) {
      const blob = new Blob([zip(entries)], { type: 'application/zip' });
      if (blob.size > 12 * 1024 * 1024) {
        $('status').textContent = 'ZIP > 12 MiB';
        return;
      }
      const reader = new FileReader();
      reader.onload = () => android.save(reader.result.split(',')[1]);
      reader.readAsDataURL(blob);
      return;
    }
    downloadZip(`${root}.zip`, entries);
    const feedback = $('download-feedback');
    feedback.hidden = false;
    feedback.textContent = `${t().downloaded} ${displayPath(root)}.zip`;
    announce(feedback.textContent);
  });
  $('share').addEventListener('click', async () => {
    const epoch = langEpoch;
    history.replaceState(null, '', encodeState());
    try {
      await navigator.clipboard.writeText(location.href);
      flashButton($('share'), t().shared, true, epoch);
    } catch {
      flashButton($('share'), t().shareFallback, false, epoch);
    }
  });
  window.addEventListener('hashchange', () => {
    const shared = decodeHash();
    if (!shared) return;
    fromReportLink = false;
    loadShare(shared);
    document.querySelector(`input[name=mode][value=${state.mode}]`).checked = true;
    syncModeLabels();
    fillExamples();
    convert();
  });
  await loadConverter();
}
main().catch(() => conversionError());
