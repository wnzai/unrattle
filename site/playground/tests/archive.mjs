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
const sha = 'a'.repeat(40);
const responses = [{ sha, commit: { tree: { sha } } }, {
  tree: [{ path: 'src/main.rs', type: 'blob', mode: '100644', size: 12 }],
}, 'fn main() {}'];
globalThis.fetch = async (url, options) => {
  assert.equal(options.redirect, 'error');
  assert.equal(options.credentials, 'omit');
  if (responses.length === 1) assert.equal(url, 'https://raw.githubusercontent.com/a/b/' + sha + '/src/main.rs');
  const data = responses.shift();
  return new Response(typeof data === 'string' ? data : JSON.stringify(data));
};
assert.equal((await github('https://github.com/a/b')).current, 'src/main.rs');
assert.equal(responses.length, 0);

const controller = new AbortController();
controller.abort();
await assert.rejects(local([['main.rs', new File([''], 'main.rs')]], controller.signal), { name: 'AbortError' });
globalThis.fetch = async () => new Response(new Uint8Array(8 * MiB + 1));
await assert.rejects(github('https://github.com/a/b'), /Size limit/);

await assert.rejects(read(zip([['main.rt', 'x'.repeat(MiB)], ['lib.rt', 'x']])));
await assert.rejects(read(zip(Array.from({ length: 257 }, (_, i) => [i + '.rt', '']))));
for (const invalid of [
  { path: '../bad.rt' }, { mode: '120000' }, { size: MiB + 1 },
]) {
  const replies = [{ sha, commit: { tree: { sha } } }, {
    tree: [{ path: 'main.rt', mode: '100644', type: 'blob', size: 1, ...invalid }],
  }];
  globalThis.fetch = async () => new Response(JSON.stringify(replies.shift()));
  await assert.rejects(github('https://github.com/a/b'), /regular source tree/);
}

// /tree/<ref>/<subdir> with multiple Rattle crates discovers all crates
const alphaBuild = 'rattle_binary(name = "alpha")\n';
const alphaMain = '#![dialect(Rust)]\nfn main(){}\n';
const betaLib = '#![dialect(Rust)]\npub fn f(){}\n';
const multiTree = [
  { sha, commit: { tree: { sha: 'rootsha' } } },
  { tree: [{ path: 'examples', type: 'tree', sha: 'exsha' }] },
  {
    tree: [
      { path: 'alpha/BUILD.bazel', type: 'blob', mode: '100644', size: alphaBuild.length },
      { path: 'alpha/src/main.rt', type: 'blob', mode: '100644', size: alphaMain.length },
      { path: 'beta/src/lib.rt', type: 'blob', mode: '100644', size: betaLib.length },
    ],
  },
  alphaBuild,
  alphaMain,
  betaLib,
];
globalThis.fetch = async () => {
  const data = multiTree.shift();
  return new Response(typeof data === 'string' ? data : JSON.stringify(data));
};
const batch = await github('https://github.com/a/b/tree/main/examples');
assert.equal(batch.crates.length, 2);
assert.equal(batch.crates[0].id, 'alpha');
assert.equal(batch.crates[1].id, 'beta');
assert.equal(batch.name, 'alpha');
