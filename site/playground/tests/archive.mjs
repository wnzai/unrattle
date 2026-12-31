import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { withSkippedFiles, github, local, formatRateLimitWait, TREE_LIMIT, TREE_LIMIT_LABEL } from '../import.js';
import { zip } from '../zip.js';
import { MiB, MAX_PATH_DEPTH, bounded, ImportError, discoverPathTargets } from '../archive.js';
import { TEXT } from '../messages.js';

for (const raw of ['file.in/', 'file.in/.', 'NUL/../file.in', 'dir./../file.in', '../escape.in']) {
  const source = `#[cfg_attr(all(), path = "${raw}")] mod child;`;
  assert.deepEqual([...discoverPathTargets('main.rs', source)], [], raw);
}
assert.deepEqual([...discoverPathTargets('main.rs', '#[cfg_attr(all(), path = "data/表.in")] mod child;')], ['data/表.in']);

assert.equal(MAX_PATH_DEPTH, 256);
assert.ok(TEXT.en.symlink.includes('regular file') && TEXT['zh-CN'].symlink.includes('普通文件') && TEXT.ja.symlink.includes('通常のファイル'));

const read = bytes => local([['sample.zip', new File([bytes], 'sample.zip')]]);
for (const literal of [String.raw`\u{6f}k.in`, String.raw`\x6fk.in`, String.raw`\u{0_06f_}k.in`, "o\\\n   k.in", "o\\\r\n  k.in"]) {
  const source = `#[path = "${literal}"] mod x;`;
  assert.deepEqual(discoverPathTargets('engine.rs', source), ['ok.in'], literal);
}
for (const literal of [String.raw`\u{110000}`, String.raw`\u{D800}`, String.raw`\xFF`, String.raw`\0`, String.raw`\u{2e}./outside`]) {
  assert.deepEqual(discoverPathTargets('engine.rs', `#[path = "${literal}.in"] mod x;`), []);
}
assert.deepEqual(discoverPathTargets('engine.rs', String.raw`#[path = "it\'s.in"] mod x;`), ["it's.in"]);

const file = ['demo/src/main.rs', 'fn main() {}'];
for (const device of ['con .rs', 'PRN ..in', 'COM¹.rs', 'COM².rs', 'COM³.rs', 'LPT¹.rs', 'LPT².rs', 'LPT³.rs']) {
  assert.deepEqual(discoverPathTargets('engine.rs', `#[path = "${device}"] mod x;`), []);
  await assert.rejects(read(zip([file, [`demo/src/${device}`, '']])), { key: 'unsafePath' });
}

const escaped = await read(zip([
  ['demo/src/main.rt', 'mod engine; fn main() { engine::run(); }'],
  ['demo/src/engine.rs', String.raw`#[path = "\u{6f}k.in"] mod x; pub fn run() { x::f(); }`],
  ['demo/src/ok.in', 'pub fn f() {}'],
]));
assert.equal(escaped.files['src/ok.in'], 'pub fn f() {}');

const valid = zip([file, ['demo/BUILD.bazel', 'deps = []']]);
assert.equal((await read(valid)).build, 'deps = []');
const deflated = execFileSync('python3', ['-c', `
import io,sys,zipfile
out=io.BytesIO()
with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED) as z:
    z.writestr("src/main.rs","fn main() {}")
sys.stdout.buffer.write(out.getvalue())`]);
assert.equal((await read(deflated)).current, 'src/main.rs');
for (const bad of [
  '../escape.rt', '..\\escape.rt', 'a/../b.rt', 'a\\..\\b.rt',
  '/absolute.rt', '\\absolute.rt', '\\\\server\\share\\x.rt',
  'C:/x.rt', 'C:\\x.rt', 'a/CON.rt', 'a/bad\x7f.rt',
  '%2e%2e/escape.rt', '%2E%2e/escape.rt', '%252e%252e/escape.rt',
  '..%2fevil.rt', '%5cevil.rt', '%2fabsolute.rt',
  'src/main.rt.', 'src/main.rs ', 'src/CON.rs', 'src/com1.txt', 'src/lpt9.rs',
  'src/bad"name.rs', 'a/bad\x7f.rt', 'src/main.rs%20', 'src/main.rt%2e',
  'src/%43%4f%4e.rs', 'src/%2543%254f%254e.rs',
  '%2e%2e/escape.rt', '%252e%252e/escape.rt', '..%2fevil.rt', '%5cevil.rt', '%2fabsolute.rt',
]) {
  await assert.rejects(read(zip([file, [bad, '']])), { key: 'unsafePath' });
}
for (const good of ['src/ok.rs', 'src/com0.rs', 'src/lpt0.rs', 'src/console.rs', 'src/CONsole .rs']) {
  const parsed = await read(zip([file, [good, '']]));
  assert.ok(Object.hasOwn(parsed.files, good));
}
await assert.rejects(read(zip([file, ['demo/src/Main.rs', '']])), {
  key: 'caseCollision', args: ['demo/src/Main.rs', 'demo/src/main.rs'],
});
await assert.rejects(local([
  ['src/main.rt', new TextEncoder().encode('#![dialect(Rust)]\nfn main() {}\n')],
  ['src/Main.rt', new TextEncoder().encode('pub fn x() {}\n')],
]), { key: 'caseCollision', args: ['src/Main.rt', 'src/main.rt'] });

for (const [first, second, key] of [
  ['中文é.rt', '中文e\u0301.rt', 'unicodeCollision'],
  ['中文É.rt', '中文e\u0301.rt', 'unicodeCollision'],
  ['中文E\u0301.rt', '中文e\u0301.rt', 'caseCollision'],
  ['Foo.rt', 'foo.rt', 'caseCollision'],
]) {
  const pair = ['src/' + first, 'src/' + second];
  const expected = { key, args: [pair[1], pair[0]] };
  await assert.rejects(read(zip(pair.map(path => [path, '']))), expected);
  await assert.rejects(local(pair.map(path => [path, new Uint8Array()])), expected);
}
for (const messages of Object.values(TEXT)) {
  assert.match(messages.unicodeCollision, /Unicode/);
  assert.ok(messages.unicodeCollision.includes('{0}') && messages.unicodeCollision.includes('{1}'));
  assert.notEqual(messages.unicodeCollision, messages.caseCollision);
}

// Windows backslash separators inside ZIP archives normalize cleanly to POSIX `/`,
// strip single shared top-level wrapper folder, and resolve #[path] targets.
const winZip = zip([
  ['win-proj\\src\\main.rs', '#[path = "./parts/table.in"]\nmod table;\nfn main() { let _ = table::N; }\n'],
  ['win-proj\\src\\parts\\table.in', 'pub const N: u8 = 9;\n'],
  ['win-proj\\README.md', '# readme\n'],
  ['__MACOSX/win-proj/src/._main.rs', 'not-valid-rs'],
]);
const parsedWin = await read(winZip);
assert.equal(parsedWin.name, 'win-proj');
assert.equal(parsedWin.current, 'src/main.rs');
assert.equal(parsedWin.files['src/parts/table.in'], 'pub const N: u8 = 9;\n');
assert.equal(parsedWin.importSummary.strippedRoot, 'win-proj');
assert.equal(parsedWin.importSummary.importedCount, 2);
assert.equal(parsedWin.importSummary.skippedCount, 2);

// Duplicate paths after Windows backslash normalization are caught cleanly.
await assert.rejects(read(zip([['a\\b.rt', 'x'], ['a/b.rt', 'y']])), {
  key: 'duplicatePath', args: ['a/b.rt'],
});

// Deeply nested paths (> 256 segments) are rejected in both ZIP and local folder imports.
const deepPath = 'd/'.repeat(257) + 'main.rt';
await assert.rejects(read(zip([[deepPath, 'fn main() {}']])), {
  key: 'pathDepth', args: [deepPath, '256'],
});
await assert.rejects(local([[deepPath, new TextEncoder().encode('fn main() {}')]]), {
  key: 'pathDepth', args: [deepPath, '256'],
});

// Empty ZIP, directory-only ZIP, and zero-.rt/non-source-only ZIP give actionable diagnostics.
await assert.rejects(read(zip([])), { key: 'emptyZip', args: ['sample.zip'] });
await assert.rejects(read(zip([['only_dir/', '']])), { key: 'emptyZip', args: ['sample.zip'] });
await assert.rejects(read(zip([
  ['docs/README.md', '# hello'],
  ['assets/logo.png', 'PNG'],
  ['data.bin', '0101'],
])), { key: 'noSourceFiles', args: ['sample.zip', '3'] });

// Spoofed-header deflate zip bomb (declares 10 bytes, inflates to 64 KiB) is blocked cleanly.
const spoofedBomb = execFileSync('python3', ['-c', `
import io, struct, sys, zlib
raw = b'A' * 65536
comp = zlib.compressobj(level=9, wbits=-15)
payload = comp.compress(raw) + comp.flush()
name = b'bomb.rt'
crc = zlib.crc32(raw) & 0xffffffff
declared_len = 10
lfh = struct.pack('<IHHHHHIIIHH', 0x04034b50, 20, 0, 8, 0, 0, crc, len(payload), declared_len, len(name), 0)
cd = struct.pack('<IHHHHHHIIIHHHHHII', 0x02014b50, 0x0314, 20, 0, 8, 0, 0, crc, len(payload), declared_len, len(name), 0, 0, 0, 0, 0o100644 << 16, 0)
cd_off = len(lfh) + len(name) + len(payload)
eocd = struct.pack('<IHHHHIIH', 0x06054b50, 0, 0, 1, 1, len(cd) + len(name), cd_off, 0)
sys.stdout.buffer.write(lfh + name + payload + cd + name + eocd)
`]);
await assert.rejects(read(spoofedBomb), { key: 'zipBomb', args: ['bomb.rt'] });

// Top-level src/ without wrapper folder preserves src/ prefix (strippedRoot = null).
const plainSrc = await read(zip([
  ['src/main.rt', '#![dialect(Rust)]\nmod util;\nfn main() {}\n'],
  ['src/util.rt', 'pub fn f() {}\n'],
]));
assert.equal(plainSrc.current, 'src/main.rt');
assert.equal(plainSrc.importSummary.strippedRoot, null);
assert.equal(plainSrc.importSummary.importedCount, 2);
assert.equal(plainSrc.importSummary.skippedCount, 0);
for (const [mutate, expected] of [
  [b => b[30]++, { key: 'badZip', args: ['sample.zip'] }], // local name
  [b => b[30 + file[0].length]++, { key: 'badZip', args: ['sample.zip'] }], // CRC
  [(b, c) => b[c+41] = 0xa0, { key: 'symlink', args: ['demo/src/main.rs'] }], // symlink
  [(b, c) => b[c+27] = 0x40, { key: 'zipLimit', args: ['demo/src/main.rs', '32 MiB'] }], // declared size
  [(b, c) => b[c+8] = 1, { key: 'badZip', args: ['sample.zip'] }], // encrypted
]) {
  const b = valid.slice();
  mutate(b, new DataView(b.buffer).getUint32(b.length-6, true));
  await assert.rejects(read(b), expected);
}
const symlinkZip = valid.slice();
const symlinkCd = new DataView(symlinkZip.buffer).getUint32(symlinkZip.length - 6, true);
symlinkZip[symlinkCd + 41] = 0xa0;
await assert.rejects(read(symlinkZip), { key: 'symlink', args: ['demo/src/main.rs'] });
await assert.rejects(read(valid.slice(0,-1)), { key: 'badZip', args: ['sample.zip'] });
await assert.rejects(read(new TextEncoder().encode('not a zip file')), { key: 'badZip', args: ['sample.zip'] });
await assert.rejects(read(new Uint8Array(16779383)), { key: 'zipLimit', args: ['sample.zip', '16 MiB'] });
await assert.rejects(read(zip([['src/main.rt', 'a'], ['src/main.rt', 'b']])), {
  key: 'duplicatePath', args: ['src/main.rt'],
});
await assert.rejects(read(zip([['src/main.rt', 'x'.repeat(MiB + 1)]])), {
  key: 'zipLimit', args: ['src/main.rt', '1 MiB'],
});
for (const bytes of [[255, 10, 255], [0xe2, 0x82], [0xc3, 10]]) {
  const bad = new File(['// 中文😀\r\n'.repeat(67), '// ', new Uint8Array(bytes)], 'bad.rt');
  await assert.rejects(local([['bad.rt', bad]]), { key: 'invalidUtf8', args: ['bad.rt:68'] });
}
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
await assert.rejects(github('https://github.com/a/b'), {
  key: 'githubTreeTooLarge',
  args: [TREE_LIMIT_LABEL, 'https://github.com/a/b'],
});

globalThis.fetch = async () => new Response('rate limit', { status: 403, headers: { 'x-ratelimit-remaining': '0' } });
await assert.rejects(github('https://github.com/a/b/tree/main/sub'), { key: 'githubRateLimit', args: ['403'] });

await assert.rejects(read(zip([['main.rt', 'x'.repeat(MiB)], ['lib.rt', 'x']])));
await assert.rejects(read(zip(Array.from({ length: 257 }, (_, i) => [i + '.rt', '']))));
for (const invalid of [
  { path: '../bad.rt' }, { size: MiB + 1 },
]) {
  globalThis.fetch = async () => new Response(JSON.stringify({
    tree: [{ path: 'main.rt', mode: '100644', type: 'blob', size: 1, ...invalid }],
    truncated: false,
  }));
  await assert.rejects(github('https://github.com/a/b'), /regular source tree/);
}

const symlinkPath = 'src/link\u202e.rt';
globalThis.fetch = async (url) => {
  assert.ok(url.startsWith('https://api.github.com/'), 'reject before fetching any source');
  return new Response(JSON.stringify({
    tree: [
      { path: 'src/main.rt', mode: '100644', type: 'blob', size: 1 },
      { path: symlinkPath, mode: '120000', type: 'blob', size: 1 },
    ],
    truncated: false,
  }));
};
await assert.rejects(github('https://github.com/a/b'), { key: 'githubSymlink', args: [symlinkPath] });

// AnTT proof files are never fetched, but a symlinked .antt still names the entry instead of being skipped.
const anttLink = 'proofs/lemma\u200b.antt';
globalThis.fetch = async (url) => {
  assert.ok(url.startsWith('https://api.github.com/'), 'reject before fetching any source');
  return new Response(JSON.stringify({
    tree: [
      { path: 'src/main.rt', mode: '100644', type: 'blob', size: 1 },
      { path: anttLink, mode: '120000', type: 'blob', size: 1 },
    ],
    truncated: false,
  }));
};
await assert.rejects(github('https://github.com/a/b'), { key: 'githubSymlink', args: [anttLink] });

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

// Unicode + space filenames in zip() use UNIX version-made-by (0x0314) + UTF-8 flag (0x0800)
// and extract cleanly with both Playground unzip() and system `unzip`.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
const unicodeBody = '#![dialect(Rust)]\nfn main() { println!("你好 世界"); }\n';
const unicodeZip = zip([['中文 项目/src/你好 世界.rt', unicodeBody]]);
const cdirOffset = new DataView(unicodeZip.buffer).getUint32(unicodeZip.length - 6, true);
assert.equal(new DataView(unicodeZip.buffer).getUint16(cdirOffset + 4, true), 0x0314);
const parsedUnicode = await read(unicodeZip);
assert.equal(parsedUnicode.name, '中文 项目');
assert.equal(parsedUnicode.files['src/你好 世界.rt'], unicodeBody);
const unicodeTmp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-unicode-zip-'));
try {
  const zipFile = path.join(unicodeTmp, '中文 项目.zip');
  const outDir = path.join(unicodeTmp, 'out');
  fs.writeFileSync(zipFile, unicodeZip);
  fs.mkdirSync(outDir);
  execFileSync('unzip', ['-q', zipFile, '-d', outDir]);
  assert.equal(fs.readFileSync(path.join(outDir, '中文 项目/src/你好 世界.rt'), 'utf8'), unicodeBody);
} finally {
  fs.rmSync(unicodeTmp, { recursive: true, force: true });
}

// Local folder, ZIP, and GitHub imports keep non-.rs files referenced via #[path = "..."]
// (such as parts/table.in) while ignoring unreferenced non-source files.
const tableMain = '#[path = "./parts/table.in"]\nmod table;\nfn main() { let _ = table::N; }\n';
const tableIn = 'pub const N: u8 = 7;\n';
const pathZip = zip([
  ['modproj/src/main.rs', tableMain],
  ['modproj/src/parts/table.in', tableIn],
  ['modproj/src/ignored.txt', 'ignore me'],
]);
const parsedPathZip = await read(pathZip);
assert.equal(parsedPathZip.files['src/main.rs'], tableMain);
assert.equal(parsedPathZip.files['src/parts/table.in'], tableIn);
assert.equal(parsedPathZip.files['src/ignored.txt'], undefined);

const pathLocal = await local([
  ['modproj/src/main.rs', new TextEncoder().encode(tableMain)],
  ['modproj/src/parts/table.in', new TextEncoder().encode(tableIn)],
  ['modproj/src/ignored.txt', new TextEncoder().encode('ignore me')],
]);
assert.equal(pathLocal.files['src/parts/table.in'], tableIn);
assert.equal(pathLocal.files['src/ignored.txt'], undefined);

const skipped = ['notes.txt', 'src/a.RT', 'src/b.rt.txt', 'src/util．rt'];
const mixed = await local([
  ['p/src/main.rt', new TextEncoder().encode('#![dialect(Rust)]\nfn main(){}')],
  ...skipped.map(path => ['p/' + path, new Uint8Array([255])]),
]);
assert.deepEqual(mixed.importSummary.skippedPaths, skipped);
assert.deepEqual(Object.keys(mixed.files), ['src/main.rt']);
assert.deepEqual(pathLocal.importSummary.skippedPaths, ['src/ignored.txt']);
assert.equal(withSkippedFiles('report', skipped), 'report\n## Skipped non-source files\n\n'
  + skipped.map(path => `    ${path}: non-source\n`).join(''));

const ghPathRoutes = new Map([
  ['https://api.github.com/repos/a/b/git/trees/HEAD?recursive=1', JSON.stringify({
    tree: [
      { path: 'src/main.rs', type: 'blob', mode: '100644', size: tableMain.length },
      { path: 'src/parts/table.in', type: 'blob', mode: '100644', size: tableIn.length },
      { path: 'README.md', type: 'blob', mode: '100644', size: 5 },
    ],
    truncated: false,
  })],
  ['https://raw.githubusercontent.com/a/b/HEAD/src/main.rs', tableMain],
  ['https://raw.githubusercontent.com/a/b/HEAD/src/parts/table.in', tableIn],
]);
globalThis.fetch = async (url) => {
  assert.ok(ghPathRoutes.has(url), 'unexpected url: ' + url);
  return new Response(ghPathRoutes.get(url));
};
const ghPath = await github('https://github.com/a/b');
assert.equal(ghPath.files['src/parts/table.in'], tableIn);
assert.equal(ghPath.files['README.md'], undefined);

// Non-.rs #[path] inside inline modules (including nested inline mods and #[path] on inline mods)
// must be discovered identically to CLI while ignoring fake mod/path tokens in comments and strings.
const inlineModMain = `
/* mod fake { #[path = "fake.in"] mod bad; } */
const S: &str = r#"mod fake2 { #[path = "fake2.in"] mod bad2; }"#;
mod inline_box {
    #[path = r#"nested.in"#]
    pub mod table;
    pub mod deeper {
        #[path = "leaf.in"]
        pub mod leaf;
    }
}
#[path = "alt_dir"]
mod mapped_box {
    #[path = "mapped.in"]
    pub mod mapped;
}
fn main() { let _ = (S, inline_box::table::N, inline_box::deeper::leaf::L, mapped_box::mapped::M); }
`;
const inlineZip = zip([
  ['demo2/src/main.rs', inlineModMain],
  ['demo2/src/inline_box/nested.in', 'pub const N: u8 = 1;\n'],
  ['demo2/src/inline_box/deeper/leaf.in', 'pub const L: u8 = 2;\n'],
  ['demo2/src/alt_dir/mapped.in', 'pub const M: u8 = 3;\n'],
  ['demo2/src/fake/fake.in', 'ignored\n'],
  ['demo2/src/fake2/fake2.in', 'ignored\n'],
]);
const parsedInline = await read(inlineZip);
assert.equal(parsedInline.files['src/inline_box/nested.in'], 'pub const N: u8 = 1;\n');
assert.equal(parsedInline.files['src/inline_box/deeper/leaf.in'], 'pub const L: u8 = 2;\n');
assert.equal(parsedInline.files['src/alt_dir/mapped.in'], 'pub const M: u8 = 3;\n');
assert.equal(parsedInline.files['src/fake/fake.in'], undefined);
assert.equal(parsedInline.files['src/fake2/fake2.in'], undefined);

// formatRateLimitWait & GitHub 403/429 structured recovery errors.
assert.equal(formatRateLimitWait('45', null, 1_000_000), '45s');
assert.equal(formatRateLimitWait('180', null, 1_000_000), '~3 min');
assert.equal(formatRateLimitWait(null, '1300', 1_000_000), '~5 min');
assert.equal(formatRateLimitWait(null, '1060', 1_000_000), '60s');
assert.equal(formatRateLimitWait('Wed, 21 Oct 2026 07:28:00 GMT', null, Date.parse('Wed, 21 Oct 2026 07:26:30 GMT')), '90s');
assert.equal(formatRateLimitWait('Wed, 21 Oct 2026 07:20:00 GMT', null, Date.parse('Wed, 21 Oct 2026 07:26:30 GMT')), '');
assert.equal(formatRateLimitWait('Wed, 21 Oct 2026 07:20:00 GMT', String(Math.floor(Date.parse('Wed, 21 Oct 2026 07:29:30 GMT') / 1000)), Date.parse('Wed, 21 Oct 2026 07:26:30 GMT')), '~3 min');
assert.equal(formatRateLimitWait(null, null, 1_000_000), '');

const origFetch = globalThis.fetch;
try {
  // 1. HTTP 403 primary rate limit with X-RateLimit-Remaining: 0 + X-RateLimit-Reset
  const resetFuture = String(Math.floor(Date.now() / 1000) + 300);
  globalThis.fetch = async () => new Response('{"message":"API rate limit exceeded"}', {
    status: 403,
    headers: { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': resetFuture },
  });
  await assert.rejects(
    github('https://github.com/acme/demo/tree/main/sub'),
    (err) => err.key === 'githubRateLimitWait' && err.args[0] === '403' && err.args[1].includes('min'),
  );

  // 2. HTTP 403 secondary rate limit with Retry-After
  globalThis.fetch = async () => new Response('{"message":"You have exceeded a secondary rate limit"}', {
    status: 403,
    headers: { 'retry-after': '75' },
  });
  await assert.rejects(
    github('https://github.com/acme/demo/tree/main/sub'),
    (err) => err.key === 'githubRateLimitWait' && err.args[0] === '403' && err.args[1] === '75s',
  );

  // 3. HTTP 403 secondary rate limit detected from body without headers
  globalThis.fetch = async () => new Response('{"message":"You have exceeded a secondary rate limit"}', {
    status: 403,
  });
  await assert.rejects(
    github('https://github.com/acme/demo/tree/main/sub'),
    (err) => err.key === 'githubRateLimit' && err.args[0] === '403',
  );

  // 4. HTTP 429 with Retry-After in minutes
  globalThis.fetch = async () => new Response('Too Many Requests', {
    status: 429,
    headers: { 'retry-after': '180' },
  });
  await assert.rejects(
    github('https://github.com/acme/demo/blob/main/src/main.rt'),
    (err) => err.key === 'githubRateLimitWait' && err.args[0] === '429' && err.args[1] === '~3 min',
  );

  // 5. HTTP 403 plain access denied (non-rate-limit)
  globalThis.fetch = async () => new Response('{"message":"Resource not accessible"}', { status: 403 });
  await assert.rejects(
    github('https://github.com/acme/demo/tree/main/sub'),
    (err) => err.key === 'githubAccessDenied' && err.args[0] === '403',
  );

  // 6. Oversized GitHub tree WITH Content-Length > TREE_LIMIT rejects immediately without reading body.
  let pulledOversizedBody = false;
  let cancelledOversizedBody = false;
  const oversizedHeaderStream = new ReadableStream({
    pull() {
      pulledOversizedBody = true;
      throw new Error('should not read body when Content-Length exceeds limit');
    },
    cancel() {
      cancelledOversizedBody = true;
    },
  }, { highWaterMark: 0 });
  globalThis.fetch = async () => new Response(oversizedHeaderStream, {
    status: 200,
    headers: { 'content-length': String(19 * MiB + 12345) },
  });
  await assert.rejects(
    github('https://github.com/anthropics/rattle'),
    (err) => err instanceof ImportError
      && err.key === 'githubTreeTooLarge'
      && err.args[0] === '8 MiB'
      && err.args[1] === 'https://github.com/anthropics/rattle',
  );
  assert.equal(pulledOversizedBody, false, 'Content-Length > 8 MiB must not download body');
  assert.equal(cancelledOversizedBody, true, 'Content-Length > 8 MiB must cancel stream');

  // 7. Oversized GitHub tree WITHOUT Content-Length reports live tree byte progress and aborts at > 8 MiB.
  let chunksEmitted = 0;
  let chunkedCancelled = false;
  const chunkSize = MiB;
  const oversizedChunkedStream = new ReadableStream({
    pull(ctrl) {
      if (chunksEmitted >= 12) { ctrl.close(); return; }
      chunksEmitted++;
      ctrl.enqueue(new Uint8Array(chunkSize));
    },
    cancel() {
      chunkedCancelled = true;
    },
  }, { highWaterMark: 0 });
  const treeProgressEvents = [];
  globalThis.fetch = async () => new Response(oversizedChunkedStream, { status: 200 });
  await assert.rejects(
    github('https://github.com/anthropics/rattle', undefined, (value, max, info) => {
      treeProgressEvents.push({ value, max, info });
    }),
    (err) => err instanceof ImportError
      && err.key === 'githubTreeTooLarge'
      && err.args[0] === '8 MiB'
      && err.args[1] === 'https://github.com/anthropics/rattle',
  );
  assert.equal(chunkedCancelled, true, 'oversized chunked stream must be cancelled at limit');
  assert.ok(chunksEmitted <= 9, `must stop once exceeding 8 MiB (emitted ${chunksEmitted} chunks)`);
  const byteUpdates = treeProgressEvents.filter((e) => e.info?.phase === 'tree' && e.info.loaded > 0);
  assert.ok(byteUpdates.length >= 2, 'must report live loaded bytes during chunked tree download');
  assert.equal(byteUpdates.at(-1).info.loaded, TREE_LIMIT);
  assert.equal(byteUpdates.at(-1).info.total, null);

  // 8. Normal tree WITH Content-Length reports determinate loaded/total bytes and subdir import succeeds.
  const subMain = '#![dialect(Rust)]\nfn main() { println!("subdir_ok"); }\n';
  const subTreeJson = JSON.stringify({
    truncated: false,
    tree: [{ path: 'src/main.rt', mode: '100644', type: 'blob', size: subMain.length }],
  });
  const subProgress = [];
  globalThis.fetch = async (url) => {
    if (url.includes('/git/trees/main%3Arattle%2Fword_frequency?recursive=1')) {
      return new Response(subTreeJson, {
        status: 200,
        headers: { 'content-length': String(Buffer.byteLength(subTreeJson)) },
      });
    }
    if (url === 'https://raw.githubusercontent.com/anthropics/rattle/main/rattle/word_frequency/src/main.rt') {
      return new Response(subMain, { status: 200 });
    }
    throw new Error('unexpected url: ' + url);
  };
  const subResult = await github(
    'https://github.com/anthropics/rattle/tree/main/rattle/word_frequency',
    undefined,
    (value, max, info) => subProgress.push({ value, max, info }),
  );
  assert.equal(subResult.current, 'src/main.rt');
  assert.ok(subResult.files['src/main.rt'].includes('subdir_ok'));
  const detTreeUpdate = subProgress.find((e) => e.info?.phase === 'tree' && e.info.loaded > 0);
  assert.ok(detTreeUpdate, 'determinate tree progress emitted');
  assert.equal(detTreeUpdate.info.loaded, Buffer.byteLength(subTreeJson));
  assert.equal(detTreeUpdate.info.total, Buffer.byteLength(subTreeJson));

  // 9. GitHub git/trees response with truncated: true produces the same actionable error.
  globalThis.fetch = async () => new Response(JSON.stringify({ truncated: true, tree: [] }), { status: 200 });
  await assert.rejects(
    github('https://github.com/anthropics/rattle'),
    (err) => err instanceof ImportError
      && err.key === 'githubTreeTooLarge'
      && err.args[0] === '8 MiB'
      && err.args[1] === 'https://github.com/anthropics/rattle',
  );

  // 9b. Compressed responses (Content-Encoding: gzip/br) ignore Content-Length for both progress denominator
  // and early Content-Length fast-reject, reporting indeterminate progress + decompressed bytes read.
  let gzipChunks = 0;
  const gzipOversizedStream = new ReadableStream({
    pull(ctrl) {
      if (gzipChunks >= 10) { ctrl.close(); return; }
      gzipChunks++;
      ctrl.enqueue(new Uint8Array(MiB));
    },
  }, { highWaterMark: 0 });
  const gzipProgress = [];
  globalThis.fetch = async () => new Response(gzipOversizedStream, {
    status: 200,
    headers: {
      'content-encoding': 'gzip',
      'content-length': String(Math.round(2.5 * MiB)),
    },
  });
  await assert.rejects(
    github('https://github.com/anthropics/rattle', undefined, (value, max, info) => {
      gzipProgress.push({ value, max, info });
    }),
    (err) => err instanceof ImportError
      && err.key === 'githubTreeTooLarge'
      && err.args[0] === '8 MiB'
      && err.args[1] === 'https://github.com/anthropics/rattle',
  );
  const gzipTreeUpdates = gzipProgress.filter((e) => e.info?.phase === 'tree');
  assert.ok(gzipTreeUpdates.some((e) => e.info.loaded > 0), 'gzip tree reports decompressed bytes read');
  assert.ok(gzipTreeUpdates.every((e) => e.value === null && e.max === null && e.info.total === null),
    'gzip tree must never use compressed Content-Length as progress denominator');

  // Content-Encoding: br with Content-Length > 8 MiB does NOT fast-reject on compressed length when body fits.
  const brMain = '#![dialect(Rust)]\nfn main() { println!("br_ok"); }\n';
  const brTreeJson = JSON.stringify({
    truncated: false,
    tree: [{ path: 'src/main.rt', mode: '100644', type: 'blob', size: brMain.length }],
  });
  const brProgress = [];
  globalThis.fetch = async (url) => {
    if (url.includes('/git/trees/')) {
      return new Response(brTreeJson, {
        status: 200,
        headers: {
          'content-encoding': 'br',
          'content-length': String(9 * MiB),
        },
      });
    }
    return new Response(brMain, { status: 200 });
  };
  const brResult = await github('https://github.com/acme/br-demo', undefined, (value, max, info) => {
    brProgress.push({ value, max, info });
  });
  assert.equal(brResult.current, 'src/main.rt');
  assert.ok(brProgress.filter((e) => e.info?.phase === 'tree').every((e) => e.info.total === null),
    'br tree must not use Content-Length as denominator');

  // Content-Encoding: identity still fast-rejects when Content-Length > 8 MiB without reading body.
  let identityPulled = false;
  globalThis.fetch = async () => new Response(new ReadableStream({
    pull() { identityPulled = true; },
  }, { highWaterMark: 0 }), {
    status: 200,
    headers: {
      'content-encoding': 'identity',
      'content-length': String(19 * MiB),
    },
  });
  await assert.rejects(
    github('https://github.com/anthropics/rattle'),
    (err) => err instanceof ImportError && err.key === 'githubTreeTooLarge',
  );
  assert.equal(identityPulled, false, 'identity Content-Encoding still fast-rejects on Content-Length > 8 MiB');

  // 10. All 8 languages define synchronized oversized-tree and tree-progress copy matching TREE_LIMIT_LABEL.
  const langs = Object.keys(TEXT);
  assert.equal(langs.length, 8);
  for (const lang of langs) {
    const msg = TEXT[lang].githubTreeTooLarge;
    assert.equal(typeof msg, 'string', `${lang}.githubTreeTooLarge missing`);
    assert.ok(msg.includes('{0}'), `${lang}.githubTreeTooLarge must interpolate actual limit`);
    assert.ok(msg.includes('/tree/<ref>/'), `${lang}.githubTreeTooLarge must mention /tree/<ref>/<subdir>`);
    assert.ok(msg.includes('unrattle convert {1}'), `${lang}.githubTreeTooLarge must include CLI command`);
    assert.ok(!msg.includes('1 MiB'), `${lang}.githubTreeTooLarge must not mention 1 MiB`);
    for (const k of ['readingTree', 'readingTreeBytes', 'readingTreeProgress']) {
      assert.ok(typeof TEXT[lang][k] === 'string' && TEXT[lang][k].length > 0, `${lang}.${k} missing`);
    }
  }
} finally {
  globalThis.fetch = origFetch;
}
