import { crc32 } from './zip.js';

export const MiB = 1024 * 1024;
export const MAX_PATH_DEPTH = 256;

export function pathCollision(path, previous) {
  if (path === previous) return new ImportError('duplicatePath', path);
  const key = path.toLowerCase() === previous.toLowerCase() ? 'caseCollision' : 'unicodeCollision';
  return new ImportError(key, path, previous);
}
export class ImportError extends Error {
  constructor(key, ...args) {
    super(args.join(': '));
    this.key = key;
    this.args = args;
  }
}
export const isIgnoredPath = path => path.split('/').some(p => p.startsWith('.') || p === 'target' || p === '__MACOSX');
export const relevant = path => /(?:\.(rt|rs|antt)|(?:^|\/)BUILD\.bazel)$/.test(path)
  && !isIgnoredPath(path);
export const safePath = path => path.length > 0 && path.length <= 4096
  && path.split('/').length <= MAX_PATH_DEPTH
  && path.split('/').every(part =>
    part && !/[. ]$/.test(part) && !/[\\:*?"<>|\x00-\x1f\x7f]/.test(part)
    && !/^(con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])$/i.test(part.split('.', 1)[0].trimEnd()));

export function normalizeArchivePath(raw, allowTrailingSlash = true) {
  if (typeof raw !== 'string' || !raw || raw.length > 4097 || /[\x00-\x1f\x7f]/.test(raw) || raw.includes(':')) {
    throw new ImportError('unsafePath', String(raw || '(empty)'));
  }
  // ZIP names are not URLs, but reject percent-encoded separators and dot
  // segments as well. Browsers and archive tools commonly decode these names
  // before presenting them, so accepting them would bypass the traversal
  // check and could replace the current project with an unexpected root.
  let decoded = raw;
  try {
    // Decode repeatedly so double-encoded traversal cannot become active in a
    // later consumer. A bounded loop prevents pathological inputs.
    for (let pass = 0; pass < 4 && decoded.includes('%'); pass++) {
      const next = decodeURIComponent(decoded);
      if (next === decoded) break;
      decoded = next;
    }
  } catch {
    throw new ImportError('unsafePath', raw);
  }
  const normalized = decoded.replace(/\\/g, '/');
  if (normalized.startsWith('/')) {
    throw new ImportError('unsafePath', raw);
  }
  const isDir = allowTrailingSlash && normalized.endsWith('/');
  const trimmed = isDir ? normalized.slice(0, -1) : normalized;
  if (!trimmed || trimmed.endsWith('/')) {
    throw new ImportError('unsafePath', raw);
  }
  const parts = trimmed.split('/');
  if (parts.length > MAX_PATH_DEPTH) {
    throw new ImportError('pathDepth', raw, String(MAX_PATH_DEPTH));
  }
  if (!safePath(trimmed)) {
    throw new ImportError('unsafePath', raw);
  }
  return { path: trimmed, isDir };
}

function normalizePosix(base, raw, allowDir = false) {
  if (!raw.trim() || /[\x00-\x1f\x7f-\x9f]/.test(raw) || raw.startsWith('/') || raw.includes('\\') || raw.includes(':')) return null;
  if (!allowDir && ['', '.', '..'].includes(raw.split('/').at(-1))) return null;
  const parts = base ? base.split('/').filter(Boolean) : [];
  for (const seg of raw.split('/')) {
    if (!seg || seg === '.') continue;
    if (seg === '..') {
      if (!parts.length) return null;
      parts.pop();
    } else {
      if (seg.startsWith('.') || seg === 'target' || !safePath(seg)) return null;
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
    else if (n === '0') out += '\0';
    else if (n === 'x') {
      const hex = raw.slice(i + 1, i + 3);
      if (!/^[0-7][\da-f]$/i.test(hex)) return null;
      out += String.fromCharCode(parseInt(hex, 16));
      i += 2;
    } else if (n === 'u' && raw[i + 1] === '{') {
      const end = raw.indexOf('}', i + 2);
      if (end < 0) return null;
      const digits = raw.slice(i + 2, end);
      if (!/^[\da-f][\da-f_]*$/i.test(digits)) return null;
      const hex = digits.replaceAll('_', '');
      const code = parseInt(hex, 16);
      if (hex.length > 6 || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) return null;
      out += String.fromCodePoint(code);
      i = end;
    } else if (n === '\n' || (n === '\r' && raw[i + 1] === '\n')) {
      while (i + 1 < raw.length && /[ \t\r\n]/.test(raw[i + 1])) i++;
    } else return null;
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
        tokens.push({ kind: rawPrefix === 1 && end !== -1 ? 'str' : 'other', value });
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
      const value = strOffset === 0 && j < n ? unescapeRustStr(text.slice(start, j)) : null;
      tokens.push({ kind: value === null ? 'other' : 'str', value });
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

export async function bounded(stream, max, signal, onProgress) {
  const reader = stream.getReader();
  const chunks = [];
  let n = 0;
  try {
    for (;;) {
      if (signal?.aborted) throw signal.reason;
      const { done, value } = await reader.read();
      if (done) {
        if (chunks.length === 1) return chunks[0];
        const data = new Uint8Array(n);
        let at = 0;
        for (const chunk of chunks) { data.set(chunk, at); at += chunk.length; }
        return data;
      }
      if (n + value.length > max) throw Error('Size limit exceeded');
      chunks.push(value);
      n += value.length;
      onProgress?.(n);
    }
  } finally { await reader.cancel(); }
}

// Read in memory. Never extract paths to the host. Reject ZIP64 and multipart.
export async function unzip(file, signal, filename = file.name) {
  const archiveName = filename || 'archive.zip';
  if (file.size > 16 * MiB) throw new ImportError('zipLimit', archiveName, '16 MiB');
  try {
    const b = new Uint8Array(await file.arrayBuffer());
    if (b.length < 22) throw new ImportError('badZip', archiveName);
    const view = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const u16 = i => view.getUint16(i, true);
    const u32 = i => view.getUint32(i, true);
    const name = (i, n) => new TextDecoder('utf-8', { fatal: true }).decode(b.subarray(i, i + n));
    const check = ok => { if (!ok) throw new ImportError('badZip', archiveName); };
    const minEnd = Math.max(0, b.length - (65535 + 22));
    let end = b.length - 22;
    while (end >= minEnd && !(u32(end) === 0x06054b50 && end + 22 + u16(end + 20) === b.length)) end--;
    check(end >= minEnd && !u32(end + 4));
    const count = u16(end + 10);
    const cdSize = u32(end + 12);
    const cdOffset = u32(end + 16);
    // Reject ZIP64 sentinels as unsupported before checking the 4096-entry cap.
    check(count !== 0xffff && u16(end + 8) !== 0xffff && cdSize !== 0xffffffff && cdOffset !== 0xffffffff);
    if (count > 4096) throw new ImportError('zipLimit', archiveName, '4096');
    check(count === u16(end + 8) && cdOffset + cdSize === end);
    if (count === 0) throw new ImportError('emptyZip', archiveName);
    let pos = cdOffset, total = 0, sources = 0, fileEntryCount = 0;
    const items = [];
    const seen = new Map();
    const entriesByPath = new Map();
    const loaded = new Set();
    const skippedFiles = [];
    const rsQueue = [];
    const decoder = new TextDecoder('utf-8', { fatal: true });
    async function inflateEntry(entry) {
      if ((sources += entry.length) > MiB) throw new ImportError('zipLimit', entry.path, '1 MiB');
      if (items.length >= 256) throw new ImportError('zipLimit', entry.path, '256');
      let bytes = b.subarray(entry.start, entry.start + entry.size);
      if (entry.method === 8) {
        try {
          bytes = await bounded(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')), entry.length, signal);
        } catch (err) {
          if (signal?.aborted || err?.name === 'AbortError') throw err;
          if (err?.message === 'Size limit exceeded') throw new ImportError('zipBomb', entry.path);
          throw err;
        }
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
      check(pos + 46 <= end && u32(pos) === 0x02014b50 && !(u16(pos + 8) & 1) && !u16(pos + 34));
      const method = u16(pos + 10), crc = u32(pos + 16), size = u32(pos + 20), length = u32(pos + 24);
      const nameLen = u16(pos + 28), extraLen = u16(pos + 30), commentLen = u16(pos + 32);
      const offset = u32(pos + 42);
      check(pos + 46 + nameLen + extraLen + commentLen <= end);
      check(size !== 0xffffffff && length !== 0xffffffff && offset !== 0xffffffff);
      const rawPath = name(pos + 46, nameLen);
      const { path, isDir } = normalizeArchivePath(rawPath, true);
      if ((u16(pos + 40) & 0xf000) === 0xa000) {
        throw new ImportError('symlink', path);
      }
      const key = path.normalize().toLowerCase();
      const prev = seen.get(key);
      if (prev) {
        if (prev.isDir && isDir && prev.path === path) {
          pos += 46 + nameLen + extraLen + commentLen;
          continue;
        }
        throw pathCollision(path, prev.path);
      }
      seen.set(key, { path, isDir });
      check(offset + 30 <= cdOffset && u32(offset) === 0x04034b50 && u16(offset + 8) === method && !(u16(offset + 6) & 1)
        && name(offset + 30, u16(offset + 26)) === rawPath);
      const start = offset + 30 + u16(offset + 26) + u16(offset + 28);
      check(start + size <= cdOffset && (method === 0 || method === 8));
      pos += 46 + nameLen + extraLen + commentLen;
      check(pos <= end);
      if ((total += length) > 32 * MiB) throw new ImportError('zipLimit', path, '32 MiB');
      if (isDir) continue;
      fileEntryCount++;
      if (isIgnoredPath(path)) {
        skippedFiles.push(path);
        continue;
      }
      const entry = { path, method, crc, size, length, start };
      if (/\.(rt|rs|antt)$|(^|\/)BUILD\.bazel$/.test(path)) {
        await inflateEntry(entry);
      } else {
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
    for (const candidatePath of entriesByPath.keys()) {
      if (!loaded.has(candidatePath)) skippedFiles.push(candidatePath);
    }
    if (fileEntryCount === 0) throw new ImportError('emptyZip', archiveName);
    if (items.length === 0) throw new ImportError('noSourceFiles', archiveName, String(skippedFiles.length));
    Object.defineProperty(items, 'meta', {
      value: {
        source: archiveName,
        skippedCount: skippedFiles.length,
        skippedSample: skippedFiles.slice(0, 5),
      },
    });
    return items;
  } catch (err) {
    if (err instanceof ImportError || signal?.aborted || err?.name === 'AbortError') throw err;
    throw new ImportError('badZip', archiveName);
  }
}
