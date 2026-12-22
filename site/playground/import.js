// Local files never go through fetch. Both pickers and drops use the same reader.
const limit = 1024 * 1024;
export const sample = 'https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt';
export const safePath = path => path.split('/').every(part =>
  part && part !== '.' && part !== '..' && !/[\\:\x00-\x1f]/.test(part));

export async function github(value) {
  const url = value.trim().split('#')[0];
  const match = /^https:\/\/(github\.com|raw\.githubusercontent\.com)\/([\w./-]+\.rt)$/.exec(url);
  if (!match || url.length > 2048 || !safePath(match[2])) throw Error();
  const parts = match[2].split('/');
  if (match[1] === 'github.com' && parts.splice(2, 1)[0] !== 'blob') throw Error();
  if (parts.length < 4) throw Error();
  const response = await fetch('https://raw.githubusercontent.com/' + parts.join('/'), {
    credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(15000),
  });
  if (response.status !== 200) throw Error();
  const reader = response.body.getReader();
  const data = new Uint8Array(limit);
  let length = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    if (length + value.length > limit) { await reader.cancel(); throw Error(); }
    data.set(value, length);
    length += value.length;
  }
  return local([[parts.at(-1), new File([data.subarray(0, length)], parts.at(-1))]]);
}

export async function local(items) {
  const directory = items.length > 1 || items[0]?.[0].includes('/');
  const root = items[0]?.[0].split('/')[0];
  const prefix = directory && items.every(([p]) => p.startsWith(root + '/')) ? root + '/' : '';
  const files = Object.create(null);
  let total = 0, count = 0, build = null;
  for (const [full, file] of items) {
    const path = full.slice(prefix.length);
    if (path.split('/').some(p => p.startsWith('.') || p === 'target')) continue;
    if (!/\.(rt|rs|antt)$/.test(path) && path !== 'BUILD.bazel') continue;
    total += file.size;
    if (!safePath(path) || ++count > 256 || total > limit || Object.hasOwn(files, path)) throw Error();
    const text = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
    if (path === 'BUILD.bazel') build = text;
    else files[path] = text;
  }
  const names = Object.keys(files).sort();
  if (!names.length) throw Error();
  const name = prefix ? root : directory ? 'project' : root.replace(/\.[^.]+$/, '');
  const current = names.find(p => /^(src\/)?(main|lib)\.(rt|rs)$/.test(p)) || names[0];
  return { files, current, directory, name, build };
}

export async function dropped(transfer) {
  const entries = [...transfer.items].map(item => item.webkitGetAsEntry?.());
  if (!entries.length || entries.some(e => !e)) return local([...transfer.files].map(f => [f.name, f]));
  const items = [];
  async function walk(entry) {
    if (entry.name.startsWith('.') || entry.name === 'target') return;
    if (entry.isFile) {
      const file = await new Promise((ok, fail) => entry.file(ok, fail));
      items.push([entry.fullPath.slice(1), file]);
      return;
    }
    const reader = entry.createReader();
    for (;;) {
      const batch = await new Promise((ok, fail) => reader.readEntries(ok, fail));
      if (!batch.length) break;
      for (const child of batch) await walk(child);
    }
  }
  for (const entry of entries) await walk(entry);
  return local(items);
}
