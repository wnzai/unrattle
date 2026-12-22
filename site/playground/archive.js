import { crc32 } from './zip.js';

export const MiB = 1024 * 1024;
export const relevant = path => /(?:\.(rt|rs|antt)|(?:^|\/)BUILD\.bazel)$/.test(path)
  && !path.split('/').some(p => p.startsWith('.') || p === 'target');
export const safePath = path => path.length <= 512 && path.split('/').every(part =>
  part && !/[. ]$/.test(part) && !/[\\:*?"<>|\x00-\x1f]/.test(part)
  && !/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(part));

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
export async function unzip(file, signal) {
  if (file.size > 16 * MiB) throw Error('ZIP > 16 MiB');
  const b = new Uint8Array(await file.arrayBuffer());
  const view = new DataView(b.buffer);
  const u16 = i => view.getUint16(i, true);
  const u32 = i => view.getUint32(i, true);
  const name = (i, n) => new TextDecoder('utf-8', { fatal: true }).decode(b.subarray(i, i+n));
  const check = ok => { if (!ok) throw Error('Unsafe, oversized or unsupported ZIP'); };
  let end = b.length - 22;
  while (end >= 0 && u32(end) !== 0x06054b50) end--;
  check(end >= 0 && end + 22 + u16(end+20) === b.length && !u32(end+4));
  const count = u16(end+10);
  let pos = u32(end+16), total = 0, sources = 0;
  check(count <= 4096 && count === u16(end+8) && pos + u32(end+12) === end);
  const items = [], seen = new Set();
  for (let i = 0; i < count; i++) {
    if (signal?.aborted) throw signal.reason;
    check(u32(pos) === 0x02014b50 && !(u16(pos+8) & 1) && !u16(pos+34));
    const method = u16(pos+10), crc = u32(pos+16), size = u32(pos+20), length = u32(pos+24);
    const path = name(pos+46, u16(pos+28)), offset = u32(pos+42);
    check(path.length <= 513);
    const key = path.replace(/\/$/, '').normalize().toLowerCase();
    check(safePath(key) && !seen.has(key) && (u16(pos+40) & 0xf000) !== 0xa000);
    seen.add(key);
    check(u32(offset) === 0x04034b50 && u16(offset+8) === method && !(u16(offset+6)&1)
      && name(offset+30, u16(offset+26)) === path);
    const start = offset + 30 + u16(offset+26) + u16(offset+28);
    check(start + size <= u32(end+16) && (method === 0 || method === 8));
    pos += 46 + u16(pos+28) + u16(pos+30) + u16(pos+32);
    check(pos <= end && (total += length) <= 32 * MiB);
    if (!/\.(rt|rs|antt)$|(^|\/)BUILD\.bazel$/.test(path)) continue;
    check((sources += length) <= MiB && items.length < 256);
    let bytes = b.subarray(start, start+size);
    if (method === 8) {
      bytes = await bounded(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')), length, signal);
    }
    check(bytes.length === length && crc32(bytes) === crc);
    items.push([path, new File([bytes], path)]);
  }
  check(pos === end);
  return items;
}
