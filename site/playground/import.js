export const sample = 'https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt';
import { MiB as limit, relevant, safePath, bounded, unzip } from './archive.js';
export { safePath };
export async function github(value, signal, progress = () => {}) {
  const url = value.trim().split('#')[0].replace(/\/$/, '');
  const match = /^https:\/\/(github\.com|raw\.githubusercontent\.com)\/([\w./-]+)$/.exec(url);
  if (!match || url.length > 2048 || !safePath(match[2])) throw Error();
  const [owner, repo, ...rest] = match[2].split('/');
  if (!repo) throw Error();
  const raw = 'https://raw.githubusercontent.com/' + owner + '/' + repo + '/';
  const timeout = AbortSignal.timeout(60000);
  async function get(target, max) {
    const response = await fetch(target, { credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer',
      signal: signal ? AbortSignal.any([timeout, signal]) : timeout });
    if (response.status !== 200) throw Error('GitHub HTTP ' + response.status);
    return bounded(response.body, max, signal);
  }
  if (match[1] !== 'github.com' || rest[0] === 'blob') {
    if (match[1] === 'github.com') rest.shift();
    if (rest.length < 2 || !rest.at(-1).endsWith('.rt')) throw Error();
    const name = rest.at(-1);
    return local([[name, new File([await get(raw + rest.join('/'), limit)], name)]], signal);
  }
  const [kind, ref, ...dir] = rest;
  if (kind && (kind !== 'tree' || !ref)) throw Error();
  const api = 'https://api.github.com/repos/' + owner + '/' + repo;
  let remaining = 16 * limit;
  async function json(path) {
    const bytes = await get(api + path, Math.min(remaining, 8 * limit));
    remaining -= bytes.length;
    return JSON.parse(new TextDecoder().decode(bytes));
  }
  const commit = await json('/commits/' + (ref || 'HEAD'));
  if (dir.length > 12) throw Error('Path too deep');
  let sha = commit.commit.tree.sha;
  for (const part of dir) {
    const level = await json('/git/trees/' + sha);
    sha = level.tree.find(e => e.type === 'tree' && e.path === part)?.sha;
    if (!sha) throw Error('Directory missing');
  }
  const tree = await json('/git/trees/' + sha + '?recursive=1');
  if (tree.truncated || !/^[a-f0-9]{40}$/.test(commit.sha)) throw Error('Incomplete Git tree');

  const selected = [];
  let total = 0;
  for (const entry of tree.tree) {
    const path = entry.path;
    if (!safePath(path)) throw Error('Select a smaller, regular source tree');
    if (!relevant(path) || entry.type === 'tree') continue;
    if (!['100644', '100755'].includes(entry.mode) ||
        !Number.isSafeInteger(entry.size) || entry.size < 0 ||
        selected.length >= 256 || (total += entry.size) > limit) {
      throw Error('Select a smaller, regular source tree');
    }
    selected.push([path, entry.size]);
  }
  const items = [];
  for (const [path, size] of selected) {
    progress(items.length, selected.length);
    const bytes = await get(raw + commit.sha + '/' + [...dir, ...path.split('/')].map(encodeURIComponent).join('/'), size);
    if (bytes.length !== size) throw Error("Incomplete source");
    items.push([(dir.at(-1) || repo) + '/' + path, new File([bytes], path)]);
  }
  return local(items, signal);
}

export async function local(items, signal) {
  if (items.length === 1 && /\.zip$/i.test(items[0][0])) items = await unzip(items[0][1], signal);
  if (items.length > 4096) throw Error('Too many files');
  const seen = new Set();
  const directory = items.length > 1 || items[0]?.[0].includes('/');
  const root = items[0]?.[0].split('/')[0];
  const prefix = directory && root !== "src" && items.every(([p]) => p.startsWith(root + '/')) ? root + '/' : '';
  const files = Object.create(null);
  let total = 0, count = 0, build = null;
  for (const [full, file] of items) {
    if (signal?.aborted) throw signal.reason;
    const key = full.normalize().toLowerCase();
    if (!safePath(full) || seen.has(key)) throw Error('Unsafe or duplicate path');
    seen.add(key);
    const path = full.slice(prefix.length);
    if (path.split('/').some(p => p.startsWith('.') || p === 'target')) continue;
    if (!/\.(rt|rs|antt)$/.test(path) && path !== 'BUILD.bazel' && !path.endsWith('/BUILD.bazel')) continue;
    total += file.size;
    if (!safePath(path) || ++count > 256 || total > limit || Object.prototype.hasOwnProperty.call(files, path)) throw Error();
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

export async function dropped(transfer, signal) {
  const entries = [...transfer.items].map(item => item.webkitGetAsEntry?.());
  if (!entries.length || entries.some(e => !e)) return local([...transfer.files].map(f => [f.name, f]), signal);
  const items = [];
  async function walk(entry) {
    if (signal?.aborted) throw signal.reason;
    if (items.length >= 4096) throw Error();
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
  return local(items, signal);
}
