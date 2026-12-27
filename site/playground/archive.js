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

function normalizePosix(base, raw) {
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
  if (!joined || joined.endsWith('.rt') || !safePath(joined)) return null;
  return joined;
}

export function discoverPathTargets(sourcePath, text) {
  if (sourcePath.endsWith('.rt') || sourcePath.endsWith('.antt')) return [];
  const slash = sourcePath.lastIndexOf('/');
  const dir = slash === -1 ? '' : sourcePath.slice(0, slash);
  const file = slash === -1 ? sourcePath : sourcePath.slice(slash + 1);
  const dot = file.lastIndexOf('.');
  const stem = dot > 0 ? file.slice(0, dot) : file;
  const bases = [dir, dir ? `${dir}/${stem}` : stem];
  const out = new Set();
  for (const m of text.matchAll(/\bpath\s*=\s*(?:r(#*)"([^"]+)"\1|"([^"]+)")/g)) {
    const raw = m[2] ?? m[3];
    if (!raw || raw.startsWith('/') || raw.includes('\\') || raw.includes(':')) continue;
    for (const base of bases) {
      const joined = normalizePosix(base, raw);
      if (joined) out.add(joined);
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
