export const sample = 'https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt';
import {
  MiB as limit,
  MAX_PATH_DEPTH,
  relevant,
  safePath,
  isIgnoredPath,
  normalizeArchivePath,
  bounded,
  unzip,
  discoverPathTargets,
  ImportError,
} from './archive.js';
export { safePath };
export const TREE_LIMIT = 8 * limit;
export const TREE_LIMIT_LABEL = `${TREE_LIMIT / limit} MiB`;

function buildBazelHasRattleRule(text) {
  if (!text) return false;
  for (const line of text.split('\n')) {
    const code = line.split('#')[0];
    if (/(?:^|[^\w])(rattle_binary|rattle_library|program_test|rattle_test)\s*\(/.test(code)) {
      return true;
    }
  }
  return false;
}

function discoverCrates(files, rootBuild) {
  const paths = Object.keys(files).sort();
  const rootHasEntry = [
    'src/main.rt', 'src/lib.rt', 'src/main.rs', 'src/lib.rs',
    'main.rt', 'lib.rt', 'main.rs', 'lib.rs',
  ].some(p => Object.prototype.hasOwnProperty.call(files, p));
  if (rootHasEntry || buildBazelHasRattleRule(rootBuild)) return null;

  const dirsWithSources = new Set();
  const crateDirs = new Set();
  for (const p of paths) {
    if (/\.(rt|rs)$/.test(p)) {
      const srcIdx = p.lastIndexOf('/src/');
      if (srcIdx !== -1) dirsWithSources.add(p.slice(0, srcIdx));
      else if (p.includes('/')) dirsWithSources.add(p.slice(0, p.lastIndexOf('/')));
      else dirsWithSources.add('');
    }
    if (p.endsWith('/src/main.rt') || p.endsWith('/src/lib.rt')) {
      crateDirs.add(p.slice(0, p.lastIndexOf('/src/')));
    }
  }
  for (const p of paths) {
    if (!p.endsWith('/BUILD.bazel')) continue;
    const dir = p.slice(0, -'/BUILD.bazel'.length);
    if (!crateDirs.has(dir) && dirsWithSources.has(dir) && buildBazelHasRattleRule(files[p])) {
      crateDirs.add(dir);
    }
  }
  if (!crateDirs.size) return null;

  const sortedDirs = [...crateDirs].sort();
  const crates = [];
  for (const dir of sortedDirs) {
    const prefix = dir + '/';
    const directNestedLibs = new Set();
    for (const p of paths) {
      if (!p.startsWith(prefix)) continue;
      const rel = p.slice(prefix.length);
      const parts = rel.split('/');
      if (parts.length === 3 && parts[1] === 'src' && (parts[2] === 'lib.rt' || parts[2] === 'lib.rs')) {
        directNestedLibs.add(parts[0]);
      }
    }
    const subFiles = Object.create(null);
    let subBuild = null;
    for (const p of paths) {
      if (!p.startsWith(prefix)) continue;
      const rel = p.slice(prefix.length);
      let inOther = false;
      let cursor = rel;
      while (cursor.includes('/')) {
        const parent = cursor.slice(0, cursor.lastIndexOf('/'));
        const candidate = dir + '/' + parent;
        if (candidate !== dir && crateDirs.has(candidate)) {
          const firstSeg = parent.split('/')[0];
          if (!(parent === firstSeg && directNestedLibs.has(firstSeg))) {
            inOther = true;
            break;
          }
        }
        cursor = parent;
      }
      if (inOther) continue;
      if (rel === 'BUILD.bazel') subBuild = files[p];
      else subFiles[rel] = files[p];
    }
    const names = Object.keys(subFiles).sort();
    if (!names.length) continue;
    const current = names.find(p => /^(src\/)?(main|lib)\.(rt|rs)$/.test(p)) || names[0];
    crates.push({
      id: dir,
      name: dir.split('/').at(-1),
      files: subFiles,
      current,
      directory: true,
      build: subBuild,
    });
  }
  return crates.length ? crates : null;
}

export function formatRateLimitWait(retryAfter, resetHeader, nowMs = Date.now()) {
  const retry = typeof retryAfter === 'string' ? retryAfter.trim() : '';
  if (retry) {
    if (/^\d+$/.test(retry)) {
      const secs = Number.parseInt(retry, 10);
      if (secs > 0) return secs <= 120 ? `${secs}s` : `~${Math.ceil(secs / 60)} min`;
    } else {
      const parsedMs = Date.parse(retry);
      if (Number.isFinite(parsedMs)) {
        if (parsedMs > nowMs) {
          const secs = Math.max(1, Math.ceil((parsedMs - nowMs) / 1000));
          return secs <= 120 ? `${secs}s` : `~${Math.ceil(secs / 60)} min`;
        }
        // Past HTTP-date: fall through to resetHeader / empty string.
      } else {
        const safe = retry.replace(/[^\x20-\x7e]/g, '').trim().slice(0, 64);
        if (safe) return safe;
      }
    }
  }
  const reset = typeof resetHeader === 'string' ? resetHeader.trim() : '';
  if (/^\d+$/.test(reset)) {
    const resetEpoch = Number.parseInt(reset, 10);
    const nowSecs = Math.floor(nowMs / 1000);
    if (resetEpoch > nowSecs) {
      const delta = resetEpoch - nowSecs;
      return delta <= 120 ? `${delta}s` : `~${Math.ceil(delta / 60)} min`;
    }
  }
  return '';
}

export async function github(value, signal, progress = () => {}) {
  const url = value.trim().split('#')[0].replace(/\/$/, '');
  const match = /^https:\/\/(github\.com|raw\.githubusercontent\.com)\/([\w./-]+)$/.exec(url);
  if (!match || url.length > 2048 || !safePath(match[2])) {
    throw Error('Use a public GitHub repo, /tree/<ref>/<subdir>, or blob/raw .rt URL');
  }
  const [owner, rawRepo, ...rest] = match[2].split('/');
  const repo = rawRepo?.replace(/\.git$/, '');
  if (!repo) throw Error('Use a public GitHub repo, /tree/<ref>/<subdir>, or blob/raw .rt URL');
  const raw = 'https://raw.githubusercontent.com/' + owner + '/' + repo + '/';
  const repoUrl = 'https://github.com/' + owner + '/' + repo;
  const treeTooLarge = () => new ImportError('githubTreeTooLarge', TREE_LIMIT_LABEL, repoUrl);
  const timeout = AbortSignal.timeout(60000);
  const combinedSignal = signal ? AbortSignal.any([timeout, signal]) : timeout;
  async function get(target, max, { checkContentLength = false, onTooLarge, onProgress } = {}) {
    const response = await fetch(target, {
      credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer',
      signal: combinedSignal,
    });
    if (response.status === 429 || response.status === 403) {
      const remaining = response.headers.get('x-ratelimit-remaining')?.trim();
      const retryAfter = response.headers.get('retry-after');
      const resetHeader = response.headers.get('x-ratelimit-reset');
      let bodyMentionsLimit = false;
      if (response.status === 403 && remaining !== '0' && !retryAfter) {
        try {
          const snippetBytes = response.body ? await bounded(response.body, 4096, combinedSignal) : new Uint8Array(0);
          const snippet = new TextDecoder().decode(snippetBytes).toLowerCase();
          bodyMentionsLimit = snippet.includes('rate limit') || snippet.includes('secondary rate') || snippet.includes('abuse');
        } catch {
          combinedSignal.throwIfAborted();
        }
      }
      const isRateLimit = response.status === 429 || remaining === '0' || Boolean(retryAfter?.trim()) || bodyMentionsLimit;
      if (isRateLimit) {
        const wait = formatRateLimitWait(retryAfter, resetHeader);
        if (wait) throw new ImportError('githubRateLimitWait', String(response.status), wait);
        throw new ImportError('githubRateLimit', String(response.status));
      }
      throw new ImportError('githubAccessDenied', String(response.status));
    }
    if (response.status !== 200) throw Error('GitHub HTTP ' + response.status);
    const encodings = (response.headers.get('content-encoding') || '')
      .split(',')
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean);
    const isEncoded = encodings.some((enc) => enc !== 'identity');
    const rawLength = isEncoded ? null : response.headers.get('content-length')?.trim();
    const contentLength = rawLength && /^\d+$/.test(rawLength) ? Number.parseInt(rawLength, 10) : null;
    if (checkContentLength && contentLength !== null && contentLength > max) {
      try { await response.body?.cancel?.(); } catch {}
      throw onTooLarge ? onTooLarge() : Error('Size limit exceeded');
    }
    let knownTotal = contentLength !== null && contentLength > 0 && contentLength <= max ? contentLength : null;
    if (onProgress) {
      onProgress(0, knownTotal);
    }
    if (!response.body) return new Uint8Array(0);
    try {
      return await bounded(
        response.body,
        max,
        combinedSignal,
        onProgress ? (loaded) => {
          if (knownTotal !== null && loaded > knownTotal) knownTotal = null;
          onProgress(loaded, knownTotal);
        } : undefined,
      );
    } catch (err) {
      if (onTooLarge && err?.message === 'Size limit exceeded') {
        throw onTooLarge();
      }
      throw err;
    }
  }
  if (match[1] !== 'github.com' || rest[0] === 'blob') {
    if (match[1] === 'github.com') rest.shift();
    if (rest.length < 2 || !/\.(rt|rs)$/.test(rest.at(-1))) {
      throw Error('Use a public GitHub repo, /tree/<ref>/<subdir>, or blob/raw .rt/.rs URL');
    }
    const name = rest.at(-1);
    return local([[name, await get(raw + rest.join('/'), limit)]], signal);
  }
  const [kind, ref, ...dir] = rest;
  if (kind && (kind !== 'tree' || !ref)) {
    throw Error('Use a public GitHub repo, /tree/<ref>/<subdir>, or blob/raw .rt URL');
  }
  if (dir.length > 12) throw Error('Path too deep');
  const effectiveRef = ref || 'HEAD';
  const api = 'https://api.github.com/repos/' + owner + '/' + repo;
  const treeSpec = dir.length ? effectiveRef + ':' + dir.join('/') : effectiveRef;
  progress(null, null, { phase: 'tree', loaded: 0, total: null });
  const treeBytes = await get(
    api + '/git/trees/' + encodeURIComponent(treeSpec) + '?recursive=1',
    TREE_LIMIT,
    {
      checkContentLength: true,
      onTooLarge: treeTooLarge,
      onProgress: (loaded, total) => progress(
        total ? loaded : null,
        total,
        { phase: 'tree', loaded, total },
      ),
    },
  );
  const tree = JSON.parse(new TextDecoder().decode(treeBytes));
  if (tree.truncated) {
    throw treeTooLarge();
  }
  if (!Array.isArray(tree.tree)) throw Error('Incomplete Git tree');

  const selected = [];
  const items = [];
  const extraBlobs = new Map();
  let total = 0;
  for (const entry of tree.tree) {
    const path = entry.path;
    if (!safePath(path)) throw Error('Select a smaller, regular source tree');
    if (entry.type === 'tree') continue;
    if (entry.mode === '120000') throw new ImportError('githubSymlink', path);
    if (!relevant(path)) {
      if (!path.split('/').some(p => p.startsWith('.') || p === 'target')
        && ['100644', '100755'].includes(entry.mode)
        && Number.isSafeInteger(entry.size) && entry.size >= 0 && entry.size <= limit) {
        extraBlobs.set(path, entry.size);
      }
      continue;
    }
    if (path.endsWith('.antt')) {
      items.push([(dir.at(-1) || repo) + '/' + path, new Uint8Array(0)]);
      continue;
    }
    if (!['100644', '100755'].includes(entry.mode) ||
        !Number.isSafeInteger(entry.size) || entry.size < 0 ||
        selected.length >= 256 || (total += entry.size) > limit) {
      throw Error('Select a smaller, regular source tree (or paste a /tree/<ref>/<subdir> link / use the CLI)');
    }
    selected.push([path, entry.size]);
  }
  const rootPrefix = (dir.at(-1) || repo) + '/';
  const fetchedPaths = new Set(selected.map(([p]) => p));
  const decoder = new TextDecoder('utf-8', { fatal: true });
  async function fetchBatch(batch) {
    const concurrency = Math.min(12, Math.max(1, batch.length));
    const fetched = new Array(batch.length);
    let next = 0;
    let done = 0;
    progress(0, batch.length);
    async function worker() {
      while (next < batch.length) {
        const idx = next++;
        const [path, size] = batch[idx];
        const bytes = await get(
          raw + encodeURIComponent(effectiveRef) + '/' + [...dir, ...path.split('/')].map(encodeURIComponent).join('/'),
          size,
        );
        if (bytes.length !== size) throw Error('Incomplete source');
        fetched[idx] = [path, bytes];
        progress(++done, batch.length);
      }
    }
    await Promise.all(Array.from({ length: concurrency }, worker));
    return fetched;
  }
  let batch = selected;
  let fetchedCount = selected.length;
  for (let hop = 0; hop < 8 && batch.length; hop++) {
    const fetched = await fetchBatch(batch);
    const nextBatch = [];
    for (const [p, bytes] of fetched) {
      items.push([rootPrefix + p, bytes]);
      if (extraBlobs.size && !p.endsWith('.rt') && !p.endsWith('.antt') && p !== 'BUILD.bazel' && !p.endsWith('/BUILD.bazel')) {
        try {
          const text = decoder.decode(bytes);
          for (const target of discoverPathTargets(p, text)) {
            if (fetchedPaths.has(target) || !extraBlobs.has(target)) continue;
            const size = extraBlobs.get(target);
            if (++fetchedCount > 256 || (total += size) > limit) {
              throw Error('Select a smaller, regular source tree (or paste a /tree/<ref>/<subdir> link / use the CLI)');
            }
            fetchedPaths.add(target);
            nextBatch.push([target, size]);
          }
        } catch (err) {
          if (err?.message?.includes('Select a smaller')) throw err;
        }
      }
    }
    batch = nextBatch;
  }
  return local(items, signal);
}

function decodeSource(bytes, path) {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    // A streaming decoder accepts an incomplete final character. Find the
    // first prefix with a definite error, including truncated EOF sequences.
    let low = 0, high = bytes.length;
    while (low + 1 < high) {
      const mid = Math.floor((low + high) / 2);
      try {
        new TextDecoder('utf-8', { fatal: true }).decode(bytes.subarray(0, mid), { stream: true });
        low = mid;
      } catch {
        high = mid;
      }
    }
    let line = 1;
    for (let i = 0; i < low; i++) if (bytes[i] === 10) line++;
    throw new ImportError('invalidUtf8', path + ':' + line);
  }
}

// Match project::escape_display_path (src/project.rs) while retaining raw paths as file keys.
export const displayPath = value => String(value).replace(/[\p{Cc}\u00ad\u061c\u06dd\u070f\u0890\u0891\u180e\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff\ufff9-\ufffb\u{1bca0}-\u{1bca3}\u{1d173}-\u{1d17a}\u{e0001}\u{e0020}-\u{e007f}]/gu,
  char => '\\u{' + char.codePointAt(0).toString(16).toUpperCase() + '}');

// Directory imports filter paths before WASM sees them. Keep the report in
// sync with the CLI without reading unreferenced blobs.
export function withSkippedFiles(report, paths) {
  if (!paths?.length) return report;
  const lines = [...paths].sort().map(path => `    ${displayPath(path)}: non-source\n`);
  return report + '\n## Skipped non-source files\n\n' + lines.join('');
}

export async function local(items, signal) {
  let archiveMeta = null;
  if (items.length === 1 && /\.zip$/i.test(items[0][0])) {
    items = await unzip(items[0][1], signal, items[0][0]);
    archiveMeta = items.meta ?? null;
  }
  if (!items.length) throw new ImportError('noSourceFiles', archiveMeta?.source || 'project', '0');
  if (items.length > 4096) throw new ImportError('zipLimit', items[0]?.[0] || 'project', '4096');
  const seen = new Map();
  const normalizedItems = [];
  for (const [rawFull, file] of items) {
    if (signal?.aborted) throw signal.reason;
    const { path: full } = normalizeArchivePath(rawFull, false);
    const key = full.normalize().toLowerCase();
    const prev = seen.get(key);
    if (prev) {
      if (prev === full) throw new ImportError('duplicatePath', full);
      throw new ImportError('caseCollision', full, prev);
    }
    seen.set(key, full);
    normalizedItems.push([full, file]);
  }
  const visibleItems = normalizedItems.filter(([p]) => !isIgnoredPath(p));
  const directory = normalizedItems.length > 1 || normalizedItems[0]?.[0].includes('/');
  const root = visibleItems[0]?.[0].split('/')[0];
  const prefix = directory && root && root !== 'src' && visibleItems.every(([p]) => p.startsWith(root + '/'))
    ? root + '/'
    : '';
  const files = Object.create(null);
  const extras = new Map();
  const localSkipped = [];
  const rsQueue = [];
  let total = 0, count = 0, build = null;
  async function readFileEntry(path, file) {
    const byteSize = file instanceof Uint8Array ? file.byteLength : file.size;
    total += byteSize;
    if (!safePath(path)) throw new ImportError('unsafePath', path);
    if (++count > 256) throw new ImportError('zipLimit', path, '256');
    if (total > limit) throw new ImportError('zipLimit', path, '1 MiB');
    if (Object.prototype.hasOwnProperty.call(files, path)) throw new ImportError('duplicatePath', path);
    const rawBytes = file instanceof Uint8Array ? file : new Uint8Array(await file.arrayBuffer());
    const text = decodeSource(rawBytes, path);
    if (path === 'BUILD.bazel') build = text;
    else {
      files[path] = text;
      if (!path.endsWith('.rt') && !path.endsWith('.antt') && !path.endsWith('/BUILD.bazel')) {
        rsQueue.push([path, text]);
      }
    }
  }
  for (const [full, file] of normalizedItems) {
    if (signal?.aborted) throw signal.reason;
    if (isIgnoredPath(full)) {
      localSkipped.push(full);
      continue;
    }
    const path = full.slice(prefix.length);
    if (!/\.(rt|rs|antt)$/.test(path) && path !== 'BUILD.bazel' && !path.endsWith('/BUILD.bazel')) {
      if (directory && safePath(path)) extras.set(path, file);
      else localSkipped.push(path);
      continue;
    }
    await readFileEntry(path, file);
  }
  while (rsQueue.length && extras.size) {
    const [srcPath, text] = rsQueue.shift();
    for (const target of discoverPathTargets(srcPath, text)) {
      if (Object.prototype.hasOwnProperty.call(files, target)) continue;
      const extraFile = extras.get(target);
      if (!extraFile) continue;
      extras.delete(target);
      if (signal?.aborted) throw signal.reason;
      await readFileEntry(target, extraFile);
    }
  }
  for (const unreferenced of extras.keys()) localSkipped.push(unreferenced);
  const names = Object.keys(files).sort();
  const totalSkipped = (archiveMeta?.skippedCount ?? 0) + localSkipped.length;
  const sourceLabel = archiveMeta?.source || (prefix ? root : (directory ? 'folder' : (normalizedItems[0]?.[0] || 'project')));
  if (!names.length) {
    throw new ImportError('noSourceFiles', sourceLabel, String(totalSkipped));
  }
  const skippedSample = [
    ...(archiveMeta?.skippedSample ?? []),
    ...localSkipped,
  ].slice(0, 5);
  const crates = directory ? discoverCrates(files, build) : null;
  const importSummary = {
    source: sourceLabel,
    importedCount: names.length + (build !== null ? 1 : 0),
    skippedCount: totalSkipped,
    skippedSample,
    skippedPaths: localSkipped,
    strippedRoot: prefix ? root : null,
    crateCount: crates ? crates.length : 1,
  };
  if (crates) {
    return { ...crates[0], crates, importSummary };
  }
  const name = prefix ? root : directory ? 'project' : root.replace(/\.[^.]+$/, '');
  const current = names.find(p => /^(src\/)?(main|lib)\.(rt|rs)$/.test(p)) || names[0];
  return { files, current, directory, name, build, crates: null, importSummary };
}

export async function dropped(transfer, signal) {
  const entries = [...transfer.items].map(item => item.webkitGetAsEntry?.());
  if (!entries.length || entries.some(e => !e)) return local([...transfer.files].map(f => [f.name, f]), signal);
  const items = [];
  async function walk(entry, depth = 0) {
    if (signal?.aborted) throw signal.reason;
    if (depth > MAX_PATH_DEPTH) {
      throw new ImportError('pathDepth', entry.fullPath?.slice(1) || entry.name, String(MAX_PATH_DEPTH));
    }
    if (items.length >= 4096) throw new ImportError('zipLimit', entry.name || 'folder', '4096');
    if (entry.name.startsWith('.') || entry.name === 'target' || entry.name === '__MACOSX') return;
    if (entry.isFile) {
      const file = await new Promise((ok, fail) => entry.file(ok, fail));
      items.push([entry.fullPath.slice(1), file]);
      return;
    }
    const reader = entry.createReader();
    for (;;) {
      const batch = await new Promise((ok, fail) => reader.readEntries(ok, fail));
      if (!batch.length) break;
      for (const child of batch) await walk(child, depth + 1);
    }
  }
  for (const entry of entries) await walk(entry, 1);
  return local(items, signal);
}
