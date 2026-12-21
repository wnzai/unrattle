// UnRattle Playground. Everything runs here, in the browser: the converter is
// the same Rust code as the CLI, compiled to WebAssembly (pkg/). No request
// leaves this origin, and the source is never uploaded.
import init, { migrate, version } from './pkg/unrattle_wasm.js';
import { EXAMPLES } from './examples.js';
import { zip } from './zip.js';

const TEXT = {
  en: {
    title: 'Playground', example: 'Example', mode: 'Mode', source: 'Rattle source', output: 'Output',
    copy: 'Copy', download: 'Download .zip', share: 'Share link', custom: 'Your code (from link)',
    privacy: 'Runs entirely in your browser as WebAssembly. Your code never leaves this page.',
    foot: "Generated Rust carries none of Rattle's proofs. Review MIGRATION.md before use.",
    loading: 'Loading the converter…', ok: 'Converted.', audit: 'Audit report written; blockers are listed below.',
    blocked: (n) => `Blocked: ${n} problem${n === 1 ? '' : 's'}. Nothing would be written.`,
    noRust: '// No Rust is generated while conversion is blocked.\n// See the problems above, or switch to audit mode for the report.',
    copied: 'Copied to the clipboard.', shared: 'Link copied. It contains the code, encoded in the URL.',
    shareFallback: 'Copy this link from the address bar.', downloaded: 'Downloaded',
    groups: { 'UnRattle samples': 'UnRattle samples', 'Upstream first_programs': 'Upstream first_programs', 'Rejected on purpose': 'Rejected on purpose' },
  },
  zh: {
    title: '在线试用', example: '示例', mode: '模式', source: 'Rattle 源码', output: '输出',
    copy: '复制', download: '下载 .zip', share: '分享链接', custom: '你的代码（来自链接）',
    privacy: '完全在浏览器中以 WebAssembly 运行，代码不会离开本页面。',
    foot: '生成的 Rust 不带有 Rattle 的任何证明，使用前请先阅读 MIGRATION.md。',
    loading: '正在加载转换器…', ok: '转换完成。', audit: '已生成审计报告，阻塞项见下方。',
    blocked: (n) => `已阻止：${n} 个问题，不会写出任何文件。`,
    noRust: '// 转换被阻止时不生成 Rust。\n// 请查看上方的问题，或切换到 audit 模式查看报告。',
    copied: '已复制到剪贴板。', shared: '链接已复制，代码编码在 URL 中。',
    shareFallback: '请从地址栏复制链接。', downloaded: '已下载',
    groups: { 'UnRattle samples': 'UnRattle 示例', 'Upstream first_programs': '上游 first_programs', 'Rejected on purpose': '故意被拒绝的示例' },
  },
};

const $ = (id) => document.getElementById(id);
const state = {
  lang: localStorage.getItem('unrattle-lang') || (navigator.language.toLowerCase().startsWith('zh') ? 'zh' : 'en'),
  example: null, files: {}, current: '', directory: true, build: null, name: 'playground',
  mode: 'strict', tab: 'rust', result: null,
};
const t = () => TEXT[state.lang];

// ---------- highlighting ----------
const KEYWORDS = new Set('as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while requires ensures ghost'.split(' '));
const escape = (s) => s.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
function highlightLine(line) {
  return line.replace(/(\/\/.*$)|(\/\*.*?\*\/)|("(?:[^"\\]|\\.)*"?)|(#!?\[[^\]]*\]?)|([A-Za-z_][A-Za-z0-9_]*)|([^A-Za-z_"#/]+|.)/g,
    (m, lc, bc, st, at, id, other) => {
      if (lc || bc) return `<span class="cm">${escape(m)}</span>`;
      if (st) return `<span class="st">${escape(m)}</span>`;
      if (at) return `<span class="at">${escape(m)}</span>`;
      if (id) return KEYWORDS.has(id) ? `<span class="kw">${id}</span>` : id;
      return escape(m);
    });
}
function render(text, badLines) {
  const lines = text.split('\n');
  $('highlight').innerHTML = lines.map((line, i) =>
    `<span class="ln${badLines.has(i + 1) ? ' bad' : ''}" data-line="${i + 1}">${highlightLine(line) || ' '}</span>`).join('');
  $('gutter').innerHTML = lines.map((_, i) => badLines.has(i + 1) ? `<span class="bad" title="rejected">${i + 1}</span>` : `${i + 1}`).join('\n');
  const input = $('input');
  input.style.height = '0';
  input.style.height = `${Math.max(input.scrollHeight, $('highlight').scrollHeight)}px`;
}

// ---------- conversion ----------
function convert() {
  const pairs = Object.entries(state.files).flat();
  state.result = JSON.parse(migrate(pairs, state.directory, state.name, state.build ?? undefined, state.mode));
  const problems = state.result.entries.filter((e) => e.label === 'rejected');
  const status = $('status');
  if (state.mode === 'audit') { status.textContent = `${t().audit} ${state.result.summary}`; status.className = problems.length ? 'status bad' : 'status ok'; }
  else if (!state.result.write) { status.textContent = t().blocked(problems.length); status.className = 'status bad'; }
  else { status.textContent = `${t().ok} ${state.result.summary}`; status.className = 'status ok'; }
  $('problems').innerHTML = problems.map((e) =>
    `<li data-file="${escape(e.file)}" data-line="${e.line ?? 1}"><b>${escape(e.file)}:${e.line ?? '-'}</b> ${escape(e.message)}</li>`).join('');
  showOutput();
  const bad = new Set(problems.filter((e) => e.file === state.current).map((e) => e.line));
  render(state.files[state.current] ?? '', bad);
  [...$('file').options].forEach((o) => {
    const n = problems.filter((e) => e.file === o.value).length;
    o.textContent = n ? `${o.value}  (${n} ✗)` : o.value;
  });
}
function generatedRust() {
  const r = state.result;
  if (!r.write || state.mode === 'audit') return t().noRust;
  return r.files.map(([p, rust]) => (r.files.length > 1 ? `// ===== src/${p} =====\n` : '') + rust).join('\n');
}
function showOutput() {
  const r = state.result;
  const text = state.tab === 'rust' ? generatedRust() : state.tab === 'report' ? r.report : (r.write && state.mode !== 'audit' ? r.manifest : '');
  $('out').innerHTML = state.tab === 'rust' ? text.split('\n').map(highlightLine).join('\n') : escape(text);
}

// ---------- sharing via URL hash ----------
const toBase64Url = (bytes) => btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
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
    if (!Object.keys(files).length) return null;
    return { mode: ['strict', 'checked', 'audit'].includes(data.m) ? data.m : 'strict', directory: !!data.d,
      name: typeof data.n === 'string' ? data.n : 'playground', build: typeof data.b === 'string' ? data.b : null,
      files, current: files[data.c] !== undefined ? data.c : Object.keys(files)[0] };
  } catch { return null; }
}

// ---------- UI ----------
function applyLanguage() {
  document.documentElement.lang = state.lang === 'zh' ? 'zh-CN' : 'en';
  document.querySelectorAll('[data-i18n]').forEach((el) => { el.textContent = t()[el.dataset.i18n]; });
  $('lang').textContent = state.lang === 'zh' ? 'English' : '中文';
  fillExamples();
  if (state.result) convert();
}
function fillExamples() {
  const select = $('example');
  select.innerHTML = '';
  if (state.example === null) select.append(new Option(t().custom, ''));
  const groups = new Map();
  for (const ex of EXAMPLES) {
    if (!groups.has(ex.group)) { const g = document.createElement('optgroup'); g.label = t().groups[ex.group]; groups.set(ex.group, g); select.append(g); }
    groups.get(ex.group).append(new Option(ex.name, ex.id));
  }
  select.value = state.example ?? '';
}
function loadFiles(files, current) {
  state.files = { ...files };
  state.current = current;
  const fileSelect = $('file');
  fileSelect.innerHTML = '';
  for (const name of Object.keys(state.files)) fileSelect.append(new Option(name, name));
  fileSelect.value = current;
  fileSelect.hidden = Object.keys(state.files).length < 2;
  $('input').value = state.files[current];
}
function loadExample(id) {
  const ex = EXAMPLES.find((e) => e.id === id) ?? EXAMPLES[0];
  state.example = ex.id;
  state.directory = ex.directory;
  state.build = ex.build;
  state.name = ex.name;
  const names = Object.keys(ex.files);
  loadFiles(ex.files, names.find((n) => /(^|\/)main\.r[ts]$/.test(n)) ?? names.find((n) => /lib\.r[ts]$/.test(n)) ?? names[0]);
  fillExamples();
  convert();
}
function flash(message) {
  const status = $('status');
  status.textContent = message;
  status.className = 'status ok';
}

async function main() {
  $('status').textContent = t().loading;
  await init();
  $('version').textContent = `v${version()}`;
  const shared = decodeHash();
  if (shared) {
    Object.assign(state, { mode: shared.mode, directory: shared.directory, name: shared.name, build: shared.build, example: null });
    loadFiles(shared.files, shared.current);
  } else {
    loadExample('samples/structs_traits');
  }
  document.querySelector(`input[name=mode][value=${state.mode}]`).checked = true;
  applyLanguage();
  convert();

  $('example').addEventListener('change', (e) => { if (e.target.value) { history.replaceState(null, '', location.pathname); loadExample(e.target.value); } });
  $('file').addEventListener('change', (e) => { state.current = e.target.value; $('input').value = state.files[state.current]; convert(); });
  let pending = 0;
  $('input').addEventListener('input', (e) => {
    state.files[state.current] = e.target.value;
    cancelAnimationFrame(pending);
    pending = requestAnimationFrame(convert);
  });
  $('input').addEventListener('keydown', (e) => {
    if (e.key === 'Tab' && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      document.execCommand('insertText', false, '    ');
    }
  });
  document.querySelectorAll('input[name=mode]').forEach((r) => r.addEventListener('change', (e) => { state.mode = e.target.value; convert(); }));
  document.querySelectorAll('[data-tab]').forEach((b) => b.addEventListener('click', () => {
    state.tab = b.dataset.tab;
    document.querySelectorAll('[data-tab]').forEach((x) => x.setAttribute('aria-selected', String(x === b)));
    showOutput();
  }));
  $('problems').addEventListener('click', (e) => {
    const item = e.target.closest('li');
    if (!item) return;
    if (state.files[item.dataset.file] !== undefined && item.dataset.file !== state.current) {
      state.current = item.dataset.file; $('file').value = state.current; $('input').value = state.files[state.current]; convert();
    }
    const line = document.querySelector(`#highlight .ln[data-line="${item.dataset.line}"]`);
    line?.scrollIntoView({ block: 'center' });
  });
  $('lang').addEventListener('click', () => { state.lang = state.lang === 'zh' ? 'en' : 'zh'; localStorage.setItem('unrattle-lang', state.lang); applyLanguage(); });
  $('copy').addEventListener('click', async () => {
    const text = state.tab === 'rust' ? generatedRust() : state.tab === 'report' ? state.result.report : state.result.manifest;
    try { await navigator.clipboard.writeText(text); flash(t().copied); } catch { flash(t().shareFallback); }
  });
  $('download').addEventListener('click', () => {
    const r = state.result;
    const root = `${state.name || 'migrated-rattle'}-rs`;
    const entries = [[`${root}/MIGRATION.md`, r.report]];
    if (r.write && state.mode !== 'audit') {
      entries.push([`${root}/Cargo.toml`, r.manifest], ...r.files.map(([p, rust]) => [`${root}/src/${p}`, rust]));
    }
    const blob = new Blob([zip(entries)], { type: 'application/zip' });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(blob);
    link.download = `${root}.zip`;
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
    flash(`${t().downloaded} ${root}.zip (${entries.length} files).`);
  });
  $('share').addEventListener('click', async () => {
    history.replaceState(null, '', encodeState());
    try { await navigator.clipboard.writeText(location.href); flash(t().shared); } catch { flash(t().shareFallback); }
  });
  window.addEventListener('hashchange', () => {
    const s = decodeHash();
    if (!s) return;
    Object.assign(state, { mode: s.mode, directory: s.directory, name: s.name, build: s.build, example: null });
    document.querySelector(`input[name=mode][value=${state.mode}]`).checked = true;
    loadFiles(s.files, s.current);
    fillExamples();
    convert();
  });
}
main();
