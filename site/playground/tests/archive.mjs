import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { github, local } from '../import.js';
import { zip } from '../zip.js';
import { MiB, bounded } from '../archive.js';

const read = bytes => local([['sample.zip', new File([bytes], 'sample.zip')]]);
const file = ['demo/src/main.rs', 'fn main() {}'];
const valid = zip([file, ['demo/BUILD.bazel', 'deps = []']]);
assert.equal((await read(valid)).build, 'deps = []');
const deflated = execFileSync('python3', ['-c', `
import io,sys,zipfile
out=io.BytesIO()
with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED) as z:
    z.writestr("src/main.rs","fn main() {}")
sys.stdout.buffer.write(out.getvalue())`]);
assert.equal((await read(deflated)).current, 'src/main.rs');
for (const bad of ['../escape.rt', '/absolute.rt', 'C:/x.rt', 'a\\b.rt', 'a/CON.rt', 'demo/src/Main.rs']) {
  await assert.rejects(read(zip([file, [bad, '']])));
}
for (const mutate of [
  b => b[30]++, // local name
  b => b[30 + file[0].length]++, // CRC
  (b, c) => b[c+41] = 0xa0, // symlink
  (b, c) => b[c+27] = 0x40, // declared size
  (b, c) => b[c+8] = 1, // encrypted
]) {
  const b = valid.slice();
  mutate(b, new DataView(b.buffer).getUint32(b.length-6, true));
  await assert.rejects(read(b));
}
await assert.rejects(read(valid.slice(0,-1)));
await assert.rejects(read(new Uint8Array(16 * MiB + 1)));
await assert.rejects(bounded(new Blob(['xx']).stream(), 1));
await assert.rejects(github('https://github.com.example/a/b'));
const seenUrls = [];
const routes = new Map([
  ['https://api.github.com/repos/a/b/git/trees/HEAD?recursive=1', JSON.stringify({
    tree: [{ path: 'src/main.rs', type: 'blob', mode: '100644', size: 12 }],
    truncated: false,
  })],
  ['https://raw.githubusercontent.com/a/b/HEAD/src/main.rs', 'fn main() {}'],
]);
globalThis.fetch = async (url, options) => {
  assert.equal(options.redirect, 'error');
  assert.equal(options.credentials, 'omit');
  seenUrls.push(url);
  assert.ok(routes.has(url), 'unexpected url: ' + url);
  return new Response(routes.get(url));
};
assert.equal((await github('https://github.com/a/b')).current, 'src/main.rs');
assert.equal(seenUrls.length, 2);

const controller = new AbortController();
controller.abort();
await assert.rejects(local([['main.rs', new File([''], 'main.rs')]], controller.signal), { name: 'AbortError' });
globalThis.fetch = async () => new Response(new Uint8Array(8 * MiB + 1));
await assert.rejects(github('https://github.com/a/b'), /Size limit/);

globalThis.fetch = async () => new Response('rate limit', { status: 403, headers: { 'x-ratelimit-remaining': '0' } });
await assert.rejects(github('https://github.com/a/b/tree/main/sub'), /60\/hr anonymous/);

await assert.rejects(read(zip([['main.rt', 'x'.repeat(MiB)], ['lib.rt', 'x']])));
await assert.rejects(read(zip(Array.from({ length: 257 }, (_, i) => [i + '.rt', '']))));
for (const invalid of [
  { path: '../bad.rt' }, { mode: '120000' }, { size: MiB + 1 },
]) {
  globalThis.fetch = async () => new Response(JSON.stringify({
    tree: [{ path: 'main.rt', mode: '100644', type: 'blob', size: 1, ...invalid }],
    truncated: false,
  }));
  await assert.rejects(github('https://github.com/a/b'), /regular source tree/);
}

// /tree/<ref>/<subdir> uses a single git trees API request and fetches files concurrently
const alphaBuild = 'rattle_binary(name = "alpha")\n';
const alphaMain = '#![dialect(Rust)]\nfn main(){}\n';
const betaLib = '#![dialect(Rust)]\npub fn f(){}\n';
let apiCalls = 0;
const multiRoutes = new Map([
  ['https://api.github.com/repos/a/b/git/trees/main%3Aexamples?recursive=1', JSON.stringify({
    tree: [
      { path: 'alpha/BUILD.bazel', type: 'blob', mode: '100644', size: alphaBuild.length },
      { path: 'alpha/src/main.rt', type: 'blob', mode: '100644', size: alphaMain.length },
      { path: 'beta/src/lib.rt', type: 'blob', mode: '100644', size: betaLib.length },
    ],
    truncated: false,
  })],
  ['https://raw.githubusercontent.com/a/b/main/examples/alpha/BUILD.bazel', alphaBuild],
  ['https://raw.githubusercontent.com/a/b/main/examples/alpha/src/main.rt', alphaMain],
  ['https://raw.githubusercontent.com/a/b/main/examples/beta/src/lib.rt', betaLib],
]);
globalThis.fetch = async (url) => {
  if (url.startsWith('https://api.github.com/')) apiCalls++;
  assert.ok(multiRoutes.has(url), 'unexpected url: ' + url);
  return new Response(multiRoutes.get(url));
};
const batch = await github('https://github.com/a/b/tree/main/examples');
assert.equal(apiCalls, 1);
assert.equal(batch.crates.length, 2);
assert.equal(batch.crates[0].id, 'alpha');
assert.equal(batch.crates[1].id, 'beta');
assert.equal(batch.name, 'alpha');

// Blob .rs URLs are supported, while query-string URLs remain rejected for CLI parity.
globalThis.fetch = async (url) => {
  assert.equal(url, 'https://raw.githubusercontent.com/a/b/main/src/main.rs');
  return new Response('fn main() {}');
};
assert.equal((await github('https://github.com/a/b/blob/main/src/main.rs')).current, 'main.rs');
await assert.rejects(github('https://github.com/a/b/blob/main/src/main.rt?plain=1'));

// Direct Uint8Array inputs work without File wrapping.
const direct = await local([['main.rt', new TextEncoder().encode('#![dialect(Rust)]\nfn main() {}\n')]]);
assert.equal(direct.current, 'main.rt');
