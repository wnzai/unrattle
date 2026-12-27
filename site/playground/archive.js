import { crc32 } from './zip.js';

export const MiB = 1024 * 1024;
export class ImportError extends Error {
  constructor(key, ...args) {
    super(args.join(': '));
    this.key = key;
    this.args = args;
  }
}
export const relevant = path => /(?:\.(rt|rs|antt)|(?:^|\/)BUILD\.bazel)$/.test(path)
  && !path.split('/').some(p => p.startsWith('.') || p === 'target');
export const safePath = path => path.length <= 512 && path.split('/').every(part =>
  part && !/[. ]$/.test(part) && !/[\\:*?"<>|\x00-\x1f]/.test(part)
  && !/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(part));

function normalizePosix(base, raw, allowDir = false) {
  if (!raw || raw.startsWith('/') || raw.includes('\\') || raw.includes(':')) return null;
  const parts = base ? base.split('/').filter(Boolean) : [];
  for (const seg of raw.split('/')) {
    if (!seg || seg === '.') continue;
    if (seg === '..') {
      if (!parts.length) return null;
      parts.pop();
    } else {
      if (seg.startsWith('.') || seg === 'target') return null;
      parts.push(seg);
    }
  }
  const joined = parts.join('/');
  if (!joined || (!allowDir && joined.endsWith('.rt')) || !safePath(joined)) return null;
  return joined;
}

function unescapeRustStr(raw) {
  let out = '';
  for (let i = 0; i < raw.length; i++) {
    if (raw[i] !== '\\' || i + 1 >= raw.length) { out += raw[i]; continue; }
    const n = raw[++i];
    if (n === 'n') out += '\n';
    else if (n === 'r') out += '\r';
    else if (n === 't') out += '\t';
    else if (n === '\\') out += '\\';
    else if (n === '"') out += '"';
    else if (n === '\'') out += '\'';
    else out += '\\' + n;
  }
  return out;
}

function tokenizeRustForPaths(text) {
  const tokens = [];
  let i = 0;
  const n = text.length;
  if (text.charCodeAt(0) === 0xfeff) i = 1;
  if (text.startsWith('#!', i) && !text.startsWith('#![', i)) {
    const nl = text.indexOf('\n', i);
    i = nl === -1 ? n : nl + 1;
  }
  const isIdentStart = c => /[A-Za-z_\u0080-\uffff]/.test(c);
  const isIdentCont = c => /[A-Za-z0-9_\u0080-\uffff]/.test(c);
  while (i < n) {
    const c = text[i];
    if (/\s/.test(c)) { i++; continue; }
    if (c === '/' && text[i + 1] === '/') {
      const nl = text.indexOf('\n', i + 2);
      i = nl === -1 ? n : nl + 1;
      continue;
    }
    if (c === '/' && text[i + 1] === '*') {
      i += 2;
      let depth = 1;
      while (i < n && depth > 0) {
        if (text[i] === '/' && text[i + 1] === '*') { depth++; i += 2; }
        else if (text[i] === '*' && text[i + 1] === '/') { depth--; i += 2; }
        else i++;
      }
      continue;
    }
    // Raw string: r#*"..."#*, br#*"..."#*, cr#*"..."#*
    const rawPrefix = (c === 'r' ? 1 : ((c === 'b' || c === 'c') && text[i + 1] === 'r') ? 2 : 0);
    if (rawPrefix) {
      let j = i + rawPrefix;
      while (j < n && text[j] === '#') j++;
      if (text[j] === '"') {
        const hashes = j - (i + rawPrefix);
        const start = j + 1;
        const close = '"' + '#'.repeat(hashes);
        const end = text.indexOf(close, start);
        const value = end === -1 ? text.slice(start) : text.slice(start, end);
        tokens.push({ kind: 'str', value });
        i = end === -1 ? n : end + close.length;
        continue;
      }
    }
    // Regular / byte / C string: "...", b"...", c"..."
    const strOffset = (c === '"') ? 0 : ((c === 'b' || c === 'c') && text[i + 1] === '"') ? 1 : -1;
    if (strOffset !== -1) {
      let j = i + strOffset + 1;
      const start = j;
      while (j < n) {
        if (text[j] === '\\') { j += 2; continue; }
        if (text[j] === '"') break;
        j++;
      }
      tokens.push({ kind: 'str', value: unescapeRustStr(text.slice(start, j)) });
      i = j < n ? j + 1 : n;
      continue;
    }
    // Char literal or lifetime
    if (c === '\'' || (c === 'b' && text[i + 1] === '\'')) {
      const start = c === 'b' ? i + 2 : i + 1;
      if (c === '\'' && text.startsWith('r#', start) && start + 2 < n && isIdentStart(text[start + 2])) {
        let j = start + 3;
        while (j < n && isIdentCont(text[j])) j++;
        tokens.push({ kind: 'other', value: text.slice(i, j) });
        i = j;
        continue;
      }
      if (c === '\'' && start < n && isIdentStart(text[start]) && text[start + 1] !== '\'') {
        let j = start + 1;
        while (j < n && isIdentCont(text[j])) j++;
        if (text[j] === '\'') j++;
        tokens.push({ kind: 'other', value: text.slice(i, j) });
        i = j;
        continue;
      }
      let j = start;
      while (j < n && text[j] !== '\n') {
        if (text[j] === '\\') { j += 2; continue; }
        if (text[j] === '\'') { j++; break; }
        j++;
      }
      tokens.push({ kind: 'other', value: text.slice(i, j) });
      i = j;
      continue;
    }
    // Raw identifier r#ident
    if (c === 'r' && text[i + 1] === '#' && i + 2 < n && isIdentStart(text[i + 2])) {
      let j = i + 3;
      while (j < n && isIdentCont(text[j])) j++;
      tokens.push({ kind: 'ident', value: text.slice(i + 2, j) });
      i = j;
      continue;
    }
    if (isIdentStart(c)) {
      let j = i + 1;
      while (j < n && isIdentCont(text[j])) j++;
      tokens.push({ kind: 'ident', value: text.slice(i, j) });
      i = j;
      continue;
    }
    tokens.push({ kind: 'punct', value: c });
    i++;
  }
  return tokens;
}

function resolveInlineBases(fileDir, submodDir, modStack) {
  if (!modStack.length) return [fileDir];
  let dirs = modStack[0].paths
    ? modStack[0].paths.map(p => normalizePosix(fileDir, p, true)).filter(Boolean)
    : [normalizePosix(submodDir, modStack[0].modName, true)].filter(Boolean);
  for (let s = 1; s < modStack.length && dirs.length; s++) {
    const step = modStack[s];
    const next = new Set();
    for (const cur of dirs) {
      if (step.paths) {
        for (const p of step.paths) {
          const resolved = normalizePosix(cur, p, true);
          if (resolved) next.add(resolved);
        }
      } else {
        const resolved = normalizePosix(cur, step.modName, true);
        if (resolved) next.add(resolved);
      }
    }
    dirs = [...next];
  }
  return dirs;
}

export function discoverPathTargets(sourcePath, text) {
  if (sourcePath.endsWith('.rt') || sourcePath.endsWith('.antt')) return [];
  if (!text.includes('#') || !text.includes('path') || !text.includes('"')) return [];
  const slash = sourcePath.lastIndexOf('/');
  const dir = slash === -1 ? '' : sourcePath.slice(0, slash);
  const file = slash === -1 ? sourcePath : sourcePath.slice(slash + 1);
  const dot = file.lastIndexOf('.');
  const stem = dot > 0 ? file.slice(0, dot) : file;
  const submodDirs = (stem === 'main' || stem === 'lib' || stem === 'mod')
    ? [dir]
    : [dir, dir ? `${dir}/${stem}` : stem];
  const tokens = tokenizeRustForPaths(text);
  const out = new Set();
  const modStack = [];
  let pendingPaths = [];
  let braceDepth = 0;

  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    // Outer attribute `#[...]` (skip inner `#![...]`)
    if (tok.kind === 'punct' && tok.value === '#') {
      if (tokens[i + 1]?.kind === 'punct' && tokens[i + 1].value === '[') {
        let depth = 1;
        let j = i + 2;
        const inner = [];
        while (j < tokens.length && depth > 0) {
          if (tokens[j].kind === 'punct' && tokens[j].value === '[') depth++;
          else if (tokens[j].kind === 'punct' && tokens[j].value === ']') {
            depth--;
            if (depth === 0) break;
          }
          inner.push(tokens[j]);
          j++;
        }
        for (let k = 0; k + 2 < inner.length; k++) {
          if (inner[k].kind === 'ident' && inner[k].value === 'path'
            && inner[k + 1].kind === 'punct' && inner[k + 1].value === '='
            && inner[k + 2].kind === 'str') {
            pendingPaths.push(inner[k + 2].value);
          }
        }
        i = j;
        continue;
      }
    }
    if (tok.kind === 'ident' && tok.value === 'mod' && tokens[i + 1]?.kind === 'ident') {
      const modName = tokens[i + 1].value;
      const after = tokens[i + 2];
      if (after?.kind === 'punct' && after.value === '{') {
        braceDepth++;
        if (pendingPaths.length) {
          modStack.push({ braceDepth, paths: pendingPaths });
        } else {
          modStack.push({ braceDepth, modName });
        }
        pendingPaths = [];
        i += 2;
        continue;
      }
      if (after?.kind === 'punct' && after.value === ';') {
        for (const raw of pendingPaths) {
          for (const submodDir of submodDirs) {
            for (const base of resolveInlineBases(dir, submodDir, modStack)) {
              const joined = normalizePosix(base, raw, false);
              if (joined) out.add(joined);
            }
          }
        }
        pendingPaths = [];
        i += 2;
        continue;
      }
    }
    if (tok.kind === 'punct' && tok.value === '{') {
      braceDepth++;
      pendingPaths = [];
    } else if (tok.kind === 'punct' && tok.value === '}') {
      while (modStack.length && modStack[modStack.length - 1].braceDepth >= braceDepth) {
        modStack.pop();
      }
      braceDepth = Math.max(0, braceDepth - 1);
      pendingPaths = [];
    } else if (tok.kind === 'punct' && tok.value === ';') {
      pendingPaths = [];
    }
  }
  return [...out];
}

export async function bounded(stream, max, signal) {
  const reader = stream.getReader();
  const data = new Uint8Array(max);
  let n = 0;
  try {
    for (;;) {
      if (signal?.aborted) throw signal.reason;
      const { done, value } = await reader.read();
      if (done) return data.subarray(0, n);
      if (n + value.length > max) throw Error('Size limit exceeded');
      data.set(value, n);
      n += value.length;
    }
  } finally { await reader.cancel(); }
}

// Read in memory. Never extract paths to the host. Reject ZIP64 and multipart.
export async function unzip(file, signal, filename = file.name) {
  const archiveName = filename || 'archive.zip';
  if (file.size > 16 * MiB) throw new ImportError('zipLimit', archiveName, '16 MiB');
  try {
    const b = new Uint8Array(await file.arrayBuffer());
    const view = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const u16 = i => view.getUint16(i, true);
    const u32 = i => view.getUint32(i, true);
    const name = (i, n) => new TextDecoder('utf-8', { fatal: true }).decode(b.subarray(i, i + n));
    const check = ok => { if (!ok) throw new ImportError('badZip', archiveName); };
    let end = b.length - 22;
    while (end >= 0 && u32(end) !== 0x06054b50) end--;
    check(end >= 0 && end + 22 + u16(end + 20) === b.length && !u32(end + 4));
    const count = u16(end + 10);
    let pos = u32(end + 16), total = 0, sources = 0;
    if (count > 4096) throw new ImportError('zipLimit', archiveName, '4096');
    check(count === u16(end + 8) && pos + u32(end + 12) === end);
    const items = [], seen = new Set();
    const entriesByPath = new Map();
    const loaded = new Set();
    const rsQueue = [];
    const decoder = new TextDecoder('utf-8', { fatal: true });
    async function inflateEntry(entry) {
      if ((sources += entry.length) > MiB) throw new ImportError('zipLimit', entry.path, '1 MiB');
      if (items.length >= 256) throw new ImportError('zipLimit', entry.path, '256');
      let bytes = b.subarray(entry.start, entry.start + entry.size);
      if (entry.method === 8) {
        bytes = await bounded(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')), entry.length, signal);
      }
      check(bytes.length === entry.length && crc32(bytes) === entry.crc);
      loaded.add(entry.path);
      items.push([entry.path, new File([bytes], entry.path)]);
      if (!entry.path.endsWith('.rt') && !entry.path.endsWith('.antt') && entry.path !== 'BUILD.bazel' && !entry.path.endsWith('/BUILD.bazel')) {
        try { rsQueue.push([entry.path, decoder.decode(bytes)]); } catch {}
      }
    }
    for (let i = 0; i < count; i++) {
      if (signal?.aborted) throw signal.reason;
      check(u32(pos) === 0x02014b50 && !(u16(pos + 8) & 1) && !u16(pos + 34));
      const method = u16(pos + 10), crc = u32(pos + 16), size = u32(pos + 20), length = u32(pos + 24);
      const path = name(pos + 46, u16(pos + 28)), offset = u32(pos + 42);
      check(path.length <= 513);
      const key = path.replace(/\/$/, '').normalize().toLowerCase();
      check(safePath(key) && (u16(pos + 40) & 0xf000) !== 0xa000);
      if (seen.has(key)) throw new ImportError('duplicatePath', path);
      seen.add(key);
      check(u32(offset) === 0x04034b50 && u16(offset + 8) === method && !(u16(offset + 6) & 1)
        && name(offset + 30, u16(offset + 26)) === path);
      const start = offset + 30 + u16(offset + 26) + u16(offset + 28);
      check(start + size <= u32(end + 16) && (method === 0 || method === 8));
      pos += 46 + u16(pos + 28) + u16(pos + 30) + u16(pos + 32);
      check(pos <= end);
      if ((total += length) > 32 * MiB) throw new ImportError('zipLimit', path, '32 MiB');
      if (path.endsWith('/')) continue;
      const entry = { path, method, crc, size, length, start };
      if (/\.(rt|rs|antt)$|(^|\/)BUILD\.bazel$/.test(path)) {
        await inflateEntry(entry);
      } else if (!path.split('/').some(p => p.startsWith('.') || p === 'target')) {
        entriesByPath.set(path, entry);
      }
    }
    check(pos === end);
    while (rsQueue.length) {
      const [srcPath, text] = rsQueue.shift();
      for (const target of discoverPathTargets(srcPath, text)) {
        if (loaded.has(target)) continue;
        const entry = entriesByPath.get(target);
        if (entry) await inflateEntry(entry);
      }
    }
    return items;
  } catch (err) {
    if (err instanceof ImportError || signal?.aborted || err?.name === 'AbortError') throw err;
    throw new ImportError('badZip', archiveName);
  }
}
