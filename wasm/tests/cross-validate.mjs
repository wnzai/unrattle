// Multi-scenario CLI vs WASM cross-validation and offline Cargo check/test suite.
//   node wasm/tests/cross-validate.mjs <pkg-dir> <unrattle-binary>
// Runs in an isolated temporary directory and cleans up on exit. Covers:
// - Unicode out-of-line modules (`mod 数学;`) + BOM + CRLF + `fn main() -> u8`
// - Chinese paths with spaces (single-entry and multi-file crates)
// - Checked runtime equality contracts (including reversed clause order)
// - Non-.rs `#[path = "parts/table.in"]` local modules
// - Mixed unsupported constructs / proofs / unsafe / `&pin` / `.antt`
// - Malformed boundary inputs and missing-entry project diagnostics
// Verifies byte-identical CLI vs WASM output, 1:1 structured `entries` parity
// with MIGRATION.md `[rejected]` lines, and offline `cargo check` + `cargo test`.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { withSkippedFiles } from '../../site/playground/import.js';
import { discoverPathTargets } from '../../site/playground/archive.js';

const hasClippy = spawnSync('cargo', ['clippy', '--version'], { encoding: 'utf8' }).status === 0;

const [pkg, cli] = process.argv.slice(2);
if (!pkg || !cli) {
  console.error('Usage: node wasm/tests/cross-validate.mjs <pkg-dir> <unrattle-binary>');
  process.exit(2);
}

const bindings = await import(path.resolve(pkg, 'unrattle_wasm.js'));
await bindings.default({ module_or_path: fs.readFileSync(path.resolve(pkg, 'unrattle_wasm_bg.wasm')) });

function walk(dir, base = dir, out = [], all = false) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('.') || entry.name === 'target') continue;
    const full = path.join(dir, entry.name);
    if (fs.statSync(full).isDirectory()) walk(full, base, out, all);
    else if (all || /\.(rt|rs|antt)$/.test(entry.name) || (entry.name === 'BUILD.bazel' && dir !== base)) {
      out.push(path.relative(base, full));
    }
  }
  return out;
}

function discoverPathExtras(rootDir, relFiles) {
  const seen = new Set(relFiles.map((p) => p.split(path.sep).join('/')));
  const queue = [...seen];
  while (queue.length) {
    const rel = queue.shift();
    if (rel.endsWith('.rt') || rel.endsWith('.antt')) continue;
    const text = fs.readFileSync(path.join(rootDir, rel), 'utf8');
    for (const joined of discoverPathTargets(rel, text)) {
      if (seen.has(joined)) continue;
      const full = path.join(rootDir, joined);
      if (fs.existsSync(full) && fs.statSync(full).isFile()) {
        seen.add(joined);
        relFiles.push(joined);
        queue.push(joined);
      }
    }
  }
}

function writeTree(dir, files) {
  for (const [rel, text] of Object.entries(files)) {
    const full = path.join(dir, rel);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, text, 'utf8');
  }
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-xval-ci-'));
const scenariosDir = path.join(tmp, 'scenarios');
fs.mkdirSync(scenariosDir, { recursive: true });

try {
  const cases = [{
    name: 'platform_cfg',
    input: path.resolve(import.meta.dirname, '../../tests/fixtures/rejected/platform_cfg'),
    expectWrite: { strict: false, checked: false, audit: true },
    blockerLocations: ['UR4012 src/platform.rs:5:5', 'UR4013 src/storage.rs:2:5'],
  }];
  const addDir = (name, files, opts = {}) => {
    const dir = path.join(scenariosDir, name);
    writeTree(dir, files);
    cases.push({ name, input: dir, ...opts });
  };
  addDir('scalar_columns_and_controls', {
    'src/lib.rt': '#![dialect(Rust)]\r\n\tpub fn f(){ /*雪😀*/ unsafe {} /* ``<img>\u200b\ufeff\u202e\u2066\u2028\u2029\x1b */ }\r\n',
    'src/a`[x]*&\u200b\u2028.rt': '#[total]\nfn g() {}\n',
  });
  addDir('nested_path_locations', {
    'src/lib.rt': '#![dialect(Rust)]\r\npub fn f(雪: /*😀*/ r#zeta::Value, _: alpha::Value) {}\r\n',
    'vendor/zeta/src/lib.rs': '',
    'vendor/alpha/src/lib.rs': '',
  }, { expectWrite: { strict: false, checked: false, audit: true }, expectMsg: 'a separate crate' });
  const nestedPaths = fs.readFileSync(path.resolve(import.meta.dirname, '../../tests/fixtures/nested-paths.txt'), 'utf8');
  for (const [i, row] of nestedPaths.split(/\r?\n/).entries()) {
    if (!row || row.startsWith('#')) continue;
    addDir('nested_scope_' + i, {
      'src/lib.rt': '#![dialect(Rust)]\n' + row.slice(2) + '\n',
      'vendor/ext/src/lib.rs': '',
    }, { nestedDependency: row.startsWith('+') });
  }
  for (const [i, name] of ['crate', 'self', 'super', 'Self'].entries()) {
    for (const prefix of ['', 'r#']) {
      addDir('reserved_' + i + '_' + prefix + name, {
        'src/lib.rs': 'fn f() { ' + prefix + name + '::run(); }',
        ['vendor/' + name + '/src/lib.rs']: '',
      }, { nestedDependency: false });
    }
  }
  const deep = {};
  for (let depth = 0; depth <= 16; depth++) {
    const file = depth ? 'n/'.repeat(depth - 1) + 'n.rt' : 'lib.rt';
    deep['src/' + file] = depth === 16
      ? 'pub fn 值(x:u8)->u8 requires { x ≡ 7 } { x }\r\n'
      : 'pub mod n;\r\n';
  }
  addDir('deep_crlf_checked', deep, { cargoModes: ['checked'], clippyModes: ['checked'] });
  const wide = {};
  for (let i = 0; i < 256; i++) {
    wide['src/m' + i + '.rt'] = 'pub fn f(){ /*😀*/ unsafe {} }\r\n';
  }
  wide['src/lib.rt'] = Array.from({ length: 256 }, (_, i) => 'pub mod m' + i + ';').join('\r\n');
  addDir('wide_unicode_findings', wide);
  addDir('duplicate_module_same_scope', {
    'src/lib.rs': 'mod x; mod x;',
    'src/x.rs': '',
  }, { expectWrite: { strict: false, checked: false, audit: true }, rule: 'UR4012' });
  addDir('duplicate_matching_cfg', {
    'src/lib.rs': '#[cfg(unix)] mod x;\r\n#[cfg( unix )] mod x;',
    'src/x.rs': '',
  }, { expectWrite: { strict: false, checked: false }, rule: 'UR4012' });
  for (const [name, source, blocked] of [
    ['cfg_attr_path', '#[cfg_attr(unix, path = "x.rs")] mod x; mod x;', true],
    ['unconditional', '#[cfg(unix)] mod x; mod x;', true],
    ['broader_any', '#[cfg(unix)] mod x; #[cfg(any(unix, windows))] mod x;', true],
    ['absorption', '#[cfg(all(unix, any(unix, windows)))] mod x; #[cfg(unix)] mod x;', true],
    ['de_morgan', '#[cfg(not(any(unix, windows)))] mod x; #[cfg(all(not(unix), not(windows)))] mod x;', true],
    ['target_families', '#[cfg(unix)] mod x; #[cfg(windows)] mod x;', false],
    ['dead_target', '#[cfg(all(unix, windows))] mod x; #[cfg(unix)] mod x;', false],
    ['features', '#[cfg(feature = "a")] mod x; #[cfg(feature = "b")] mod x;', false],
    ['different_os', '#[cfg(target_os="linux")] mod x; #[cfg(target_os="macos")] mod x;', false],
    ['dead_os', '#[cfg(all(target_os="linux",target_os="macos"))] mod x; mod x;', false],
    ['empty_any', '#[cfg(any())] mod x; #[cfg(any())] mod x;', false],
    ['exclusive', '#[cfg(unix)] mod x; #[cfg(not(unix))] mod x;', false],
    ['empty_all', 'mod x; #[cfg(all())] mod x;', true],
    ['singleton_all', '#[cfg(unix)] mod x; #[cfg(all(unix))] mod x;', true],
    ['double_negation', '#[cfg(unix)] mod x; #[cfg(not(not(unix)))] mod x;', true],
  ]) {
    addDir('module_cfg_' + name, {
      'src/lib.rs': source,
      'src/x.rs': '',
    }, blocked
      ? { expectWrite: { strict: false, checked: false, audit: true }, rule: 'UR4012' }
      : { expectWrite: { strict: true, checked: true }, unblockedModules: true, cargoModes: ['strict'] });
  }
  const cfgMatrix = fs.readFileSync(new URL('../../tests/fixtures/module-cfg-matrix.txt', import.meta.url), 'utf8');
  for (const [i, row] of cfgMatrix.trimEnd().split(/\r?\n/).entries()) {
    const [expected, source] = row.split('\t');
    if (expected === '!') {
      addDir('malformed_module_cfg_' + i, {
        'src/lib.rs': 'mod child;',
        'src/child.rs': '// header\r\nmod 普通 {} ' + source + ' /*\x1b\u202e*/\n pub(crate) mod x {}\nmod x {}',
      }, { expectWrite: { strict: false, checked: false, audit: true }, rule: 'UR4013',
        cfgErrorFile: 'src/child.rs' });
    } else {
      addDir('platform_module_cfg_' + i, { 'src/lib.rs': source, 'src/x.rs': '' }, expected === '+'
        ? { expectWrite: { strict: false, checked: false, audit: true }, rule: 'UR4012' }
        : { expectWrite: { strict: true, checked: true }, unblockedModules: true });
    }
  }
  addDir('malformed_unicode_module_cfg', {
    'src/lib.rs': '#[path = "普通\u202e.rs"] mod child;',
    'src/普通\u202e.rs': '// header\r\nmod 普通 {} #[cfg(not())] /*\x1b\u202e*/\n pub(crate) mod x {}\nmod x {}',
  }, { expectWrite: { strict: false, checked: false, audit: true }, rule: 'UR4013',
    cfgErrorFile: 'src/普通\\u{202E}.rs' });
  addDir('shared_module_distinct_scopes', {
    'src/lib.rs': 'pub mod a; pub mod b;',
    'src/a.rs': '#[path = "x.rs"] pub mod x;',
    'src/b.rs': '#[path = "x.rs"] pub mod x;',
    'src/x.rs': '',
  }, { expectWrite: { strict: true, checked: true }, rule: 'UR4011', cargoModes: ['strict', 'checked'] });
  const addFile = (name, text, opts = {}) => {
    const file = path.join(scenariosDir, name);
    fs.writeFileSync(file, text, 'utf8');
    cases.push({ name, input: file, ...opts });
  };

  // .rt modules use the dialect frontend; Rust path attributes live in the .rs entry.
  const project = {
    'src/main.rs': '#[cfg_attr(all(), path = "parts/value.in")]\nmod value;\nmod math;\nfn main() { assert_eq!(math::计算(value::X), 7); }\n',
    'src/parts/value.in': 'pub const X: u8 = 7;\n',
    'src/math.rt': '#![dialect(Rust)]\n// 中文注释\nmacro_rules! identity { ($x:expr) => { $x } }\npub fn 计算<T>(x:T)->T { identity!(x) }\n',
  };
  addDir('conditional_local', project, {
    expectWrite: { strict: true, checked: true }, cargoModes: ['strict', 'checked'], denyWarnings: true,
  });
  addDir('conditional_contract', {
    ...project,
    'src/math.rt': '#![dialect(Rust)]\npub fn 计算(x:u8)->u8 requires { x ≡ 7 } { x }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'], denyWarnings: true });
  const unsafe = ['', '   ', '../outside.rs', 'a/../../b.rs', '..\\outside.rs', '/etc/passwd',
    'C:\\foo.rs', '\\\\server\\share', 'a\x00.rs', 'a\t.rs', 'NUL.rs', 'COM1/foo.rs', 'x.rs/'];
  for (const [i, raw] of unsafe.entries()) {
    const literal = JSON.stringify(raw).replace('\\u0000', '\\0');
    for (const attr of [`path = ${literal}`, `cfg_attr(all(), path = "ok.rs", cfg_attr(any(), path = ${literal}))`]) {
      addDir(`invalid_${i}_${attr.startsWith('cfg') ? 'mixed' : 'direct'}`, {
        'src/main.rs': `mod math;\n  #[${attr}]\nmod value;\nfn main() {}\n`,
        'src/math.rt': project['src/math.rt'],
        'src/ok.rs': 'pub const X: u8 = 7;\n',
      }, { expectWrite: { strict: false, checked: false }, pathError: true });
    }
  }

  const engine = {
    'src/main.rt': '#![dialect(Rust)]\nmod engine;\nfn main() { engine::run(); }\n',
    'src/ok.in': 'pub fn f() {}\n',
  };
  const validEngine = { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], denyWarnings: true };
  for (const [name, literal] of [['unicode_escape', String.raw`\u{6f}k.in`], ['hex_escape', String.raw`\x6fk.in`]]) {
    addDir(name, {
      ...engine,
      'src/engine.rs': `#[path = "${literal}"] mod x;\npub fn run() { x::f(); }\n`,
    }, validEngine);
  }
  for (const dir of ['absent', 'existing']) {
    addDir(`parent_${dir}`, {
      'src/main.rs': `fn main() { x::f(); }\n  #[path = "${dir}/../ok.rs"] mod x;\n`,
      'src/ok.rs': 'pub fn f() {}\n',
      ...(dir === 'existing' ? { 'src/existing/marker.rs': '' } : {}),
    }, dir === 'existing' ? validEngine : {
      expectWrite: { strict: false, checked: false }, pathError: true, expectMsg: 'missing intermediate directory',
    });
  }
  for (const [i, device] of ['con .rs', 'COM¹.rs', 'COM².rs', 'COM³.rs', 'LPT¹.rs', 'LPT².rs', 'LPT³.rs'].entries()) {
    addDir(`device_${i}`, {
      'src/main.rs': `fn main() {}\n  #[path = "${device}"] mod x;\n`,
      [`src/${device}`]: '',
    }, { expectWrite: { strict: false, checked: false }, pathError: true, expectMsg: 'reserved device' });
  }

  addDir('duplicate_paths', {
    'src/main.rs': 'mod math;\n  #[cfg_attr(all(), path = "ok.rs", path = "ok.rs")]\nmod value;\nfn main() {}\n',
    'src/math.rt': project['src/math.rt'],
    'src/ok.rs': '',
  }, { expectWrite: { strict: false, checked: false }, pathError: true, expectMsg: 'Duplicate path attributes' });

  for (const [name, decl] of [['inline', 'mod value {}'], ['external', 'mod value;']]) {
    addDir(`mixed_${name}`, {
      'src/main.rs': `#[path = "ok.rs"]\n  #[cfg_attr(any(), path = "../escape.rs")]\n${decl}\nfn main() {}\n`,
      'src/ok.rs': '',
    }, { expectWrite: { strict: false, checked: false }, pathError: true });
  }

  for (const [name, attr, disposition] of [
    ['never', '#[cfg(any())] ', null],
    ['negated', '#[cfg(not(all()))] ', null],
    ['windows', '#[cfg(windows)] ', 'retained'],
    ['unix', '#[cfg(unix)] ', 'retained'],
    ['always', '', 'rejected'],
  ]) {
    const write = disposition !== 'rejected';
    const compile = disposition === null ? ['strict', 'checked'] : [];
    addDir('unicode_subtree_' + name, {
      'src/lib.rt': '#![dialect(Rust)]\n' + attr + 'pub mod 雪;\n',
      'src/雪.rt': 'pub mod next;\n',
      'src/雪/next.rt': 'pub fn f() {}\n',
    }, {
      expectWrite: { strict: write, checked: write, audit: true },
      subtreeDisposition: disposition, cargoModes: compile, clippyModes: compile,
    });
  }

  for (const [name, attr, disposition] of [
    ['never', '#[cfg(any())] ', null],
    ['windows', '#[cfg(windows)] ', 'retained'],
    ['unix', '#[cfg(unix)] ', 'retained'],
    ['feature', '#[cfg(feature = "snow")] ', 'retained'],
    ['true', '#[cfg(all())] ', 'rejected'],
    ['plain', '', 'rejected'],
    ['conflict', '#[cfg(unix)] ', null],
  ]) {
    const write = disposition !== 'rejected';
    const files = {
      'src/lib.rt': '#![dialect(Rust)]\n' + attr + 'pub mod outer;\n',
      'src/outer.rt': (name === 'conflict' ? '#[cfg(windows)] ' : '') + 'pub mod middle;\n',
      'src/outer/middle.rt': 'pub mod layer {\n    pub mod 雪;\n}\n',
      'src/outer/middle/layer/雪.rt': 'pub mod next;\n',
      'src/outer/middle/layer/雪/next.rt': 'pub fn f() {}\n',
    };
    const compile = disposition === null ? ['strict'] : [];
    addDir('inherited_' + name, files, {
      expectWrite: { strict: write, checked: write, audit: true },
      subtreeDisposition: disposition, cargoModes: compile, clippyModes: compile,
    });
    if (name === 'unix') {
      const repaired = { ...files, 'src/outer/middle/layer/雪/mod.rt': 'pub mod next;\n' };
      delete repaired['src/outer/middle/layer/雪.rt'];
      addDir('inherited_repaired', repaired, {
        expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'],
      });
    }
  }

  for (const depth of [7, 8]) for (const direct of ['aa', 'zz']) {
    const files = {
      'src/lib.rs': direct === 'aa' ? 'pub mod aa; pub mod m0;' : 'pub mod m0; pub mod zz;',
      [`src/${direct}.rs`]: '#[path="shared.rs"] pub mod s;',
      'src/shared.rs': '// shared\npub mod 雪;',
      'src/雪.rs': 'pub mod next;',
      'src/雪/next.rs': 'pub fn f() {}',
    };
    for (let i = 0; i < depth; i++) {
      const next = i + 1 === depth ? 'shared' : 'm' + (i + 1);
      files[`src/m${i}.rs`] = ['left', 'right'].map(name =>
        `#[cfg(windows)] #[path="${next}.rs"] pub mod ${name};`).join('\n');
    }
    addDir(`unicode_fanout_${direct}_${depth}`, files, {
      expectWrite: { strict: false, checked: false, audit: true },
      subtreeDisposition: 'rejected',
    });
  }

  addDir('conditional_unicode_after_edits', {
    'src/lib.rt': '\uFEFF#![dialect(Rust)]\r\npub fn seven(x:u8) -> u8 requires { x ≡ 7 } { x }\r\n/// Unix\r\n#[cfg(unix)] pub mod 数学;\r\n#[cfg(not(unix))] pub mod 数学;\r\n#[cfg(any())] mod 缺少;\r\n',
    'src/数学.rt': 'pub fn first<T>(s: &[T]) -> Option<&T> { s.first() }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'], clippyModes: ['checked'] });

  for (const [name, body] of Object.entries({
    no_semi: 'return 0',
    name: 'const OK: u8 = 0; return OK;',
    parens: '(0u8)',
    early: 'if std::env::args().len() > 1 { return 7; } return /* 雪 */ ((0));',
  })) {
    addDir('numeric_tail_' + name, {
      'src/main.rt': '#![dialect(Rust)]\nfn main() -> u8 { ' + body + ' }\n',
    }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] });
  }

  addDir('unicode_mod_combo', {
    'BUILD.bazel': 'program_test(name = "unicode_mod_combo", deps = ["//library/core", "//library/std"])\n',
    'src/main.rt': '\u{feff}#![dialect(Rust)]\r\nmod 数学;\r\nmod sub;\r\nfn main() -> u8 {\r\n    if 数学::计算(3, 4) + sub::ten() == 17 { return 0; }\r\n    1\r\n}\r\n',
    'src/数学.rt': 'pub fn 计算<T: Copy + std::ops::Add<Output = T>>(a: T, b: T) -> T { a + b }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn ok() { assert_eq!(计算(3u32, 4u32), 7); }\n}\n',
    'src/sub.rt': 'mod 辅助;\npub fn ten() -> u32 { 辅助::VAL }\n',
    'src/sub/辅助.rt': 'pub const VAL: u32 = 10;\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });

  addDir('spaced_inner_contract_docs', {
    'src/main.rt': '#![dialect(Rust)]\nfn f(x:u8)->u8 requires { x ≡ 7 } { # ![doc = "雪"] x }\nfn g(x:u8)->u8 requires { x ≡ 7 } { # /* 東京 */ ! // 雪\r\n [doc = "[雪]"] x }\nfn main() { assert_eq!(f(7), g(7)); }',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'], clippyModes: ['checked'] });

  addDir('checked_contracts', {
    'src/main.rt': '#![dialect(Rust)]\nfn seven(x: u8) -> u8\n    ensures { result ≡ 7 }\n    requires { x ≡ 7 }\n{ x }\nfn main() { assert_eq!(seven(7), 7); }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'] });

  addDir('中文 项目 路径', {
    'src/主程序 入口.rt': '#![dialect(Rust)]\nfn main() { println!("你好 世界"); }\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });

  addDir('中文 多文件 测试', {
    'src/main.rt': '#![dialect(Rust)]\nmod helper;\nfn main() { assert_eq!(helper::msg(), "中文路径正常"); }\n',
    'src/helper.rt': 'pub fn msg() -> &\'static str { "中文路径正常" }\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });

  addDir('non_rs_path', {
    'src/main.rs': '#[path = "parts/table.in"]\nmod table;\nfn main() { assert_eq!(table::N, 42); }\n',
    'src/parts/table.in': 'pub const N: u32 = 42;\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });

  addDir('mixed_unsupported', {
    'src/main.rt': '#![dialect(Rust)]\n#[total]\nfn f(x: u32) -> u32\n    requires { x > 0 }\n{\n    let _ = unsafe { 1u32 };\n    x\n}\n#[derive(Drop)]\nstruct S;\nfn g(x: &pin mut S) { let _ = x; }\nfn main() { let _ = f(1); }\n',
    'specs/proof.antt': 'theorem t : True\n',
  }, { expectWrite: { strict: false, checked: false } });

  addDir('missing_entry', {
    'a.rt': '#![dialect(Rust)]\npub fn a() {}\n',
    'b.rt': '#![dialect(Rust)]\npub fn b() {}\n',
  }, { expectWrite: { strict: false, checked: false } });

  addDir('unicode_mod_with_child', {
    'src/main.rt': '#![dialect(Rust)]\nmod 父模块;\nfn main() {}\n',
    'src/父模块.rt': 'pub mod child;\n',
    'src/父模块/child.rt': 'pub const X: u8 = 1;\n',
  }, { expectWrite: { strict: false, checked: false } });

  addFile('empty.rt', '', { expectWrite: { strict: false, checked: false } });
  addFile('comments_only.rt', '// comment\n/* block */\n', { expectWrite: { strict: false, checked: false } });
  addFile('unclosed_attr.rt', '#![dialect(Rust\nfn main() {}\n', { expectWrite: { strict: false, checked: false } });
  addFile('unclosed_brace.rt', '#![dialect(Rust)]\nfn main() {\n    let x = 1;\n', { expectWrite: { strict: false, checked: false } });
  addFile('pin_param.rt', '#![dialect(Rust)]\nstruct X;\nimpl X { fn f(pin self) {} }\n', { expectWrite: { strict: false, checked: false } });
  addFile('named_impl.rt', '#![dialect(Rust)]\ntrait T {}\nstruct X;\nimpl T for X as MyImpl {}\n', { expectWrite: { strict: false, checked: false } });
  addFile('single_pkg_stem.rt', '#![dialect(Rust)]\nfn main() { println!("stem ok"); }\n', { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addDir('ascii_ambiguous_mod', {
    'src/main.rt': '#![dialect(Rust)]\nmod dup;\nfn main() { let _ = dup::X; }\n',
    'src/dup.rt': 'pub const X: u8 = 1;\n',
    'src/dup/mod.rt': 'pub const X: u8 = 2;\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('circular_path_mod', {
    'src/main.rs': 'mod a;\nfn main() { let _ = a::X; }\n',
    'src/a.rs': '#[path = "b.rs"]\npub mod b;\npub const X: u8 = 1;\n',
    'src/b.rs': '#[path = "a.rs"]\npub mod a;\npub const Y: u8 = 2;\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('checked_u128_contract', {
    'src/main.rt': '#![dialect(Rust)]\nfn exact(x: u128) -> u128\n    requires { x ≡ 7 }\n    ensures { result ≡ 7 }\n{ x }\nfn main() { assert_eq!(exact(7), 7); }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'] });
  addDir('nested_rt_subcrate', {
    'BUILD.bazel': 'program_test(name = "nested_rt_subcrate", deps = ["//library/std", "//tests/sub_lib"])\n',
    'src/main.rt': '#![dialect(Rust)]\nfn main() { assert_eq!(sub_lib::v(), 5); }\n',
    'sub_lib/BUILD.bazel': 'rattle_library(name = "sub_lib", deps = ["//library/std"])\n',
    'sub_lib/src/lib.rt': '#![dialect(Rust)]\npub fn v() -> u8 { 5 }\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addDir('match', {
    'src/main.rt': '#![dialect(Rust)]\nmod r#match;\n#[cfg(test)]\nmod テスト;\n/// Doc comment on checked fn.\nfn seven(x: u8) -> u8\n    requires { x ≡ 7 }\n    ensures { result ≡ 7 }\n{ x }\nfn main() { assert_eq!(seven(7) + r#match::val(), 10); }\n',
    'src/match.rt': 'pub fn val() -> u8 { 3 }\n',
    'src/テスト.rt': '#[test]\nfn ok() { assert_eq!(super::seven(7), 7); }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'] });
  addDir('missing_cfg_test', {
    'src/main.rt': '#![dialect(Rust)]\n#[cfg(test)]\nmod missing_tests;\nfn main() {}\n',
  }, { expectWrite: { strict: false, checked: false } });
  addFile(
    'deep_nesting_blocks.rt',
    `#![dialect(Rust)]\nfn main() ${'{'.repeat(350)}1;${'}'.repeat(350)}\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'deep_nesting_generics.rt',
    `#![dialect(Rust)]\ntype T = ${'Option<'.repeat(350)}u8${'>'.repeat(350)};\nfn main() {}\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'usize_over_u32_parity.rt',
    '#![dialect(Rust)]\nfn big(n: usize) -> usize requires { n ≡ 5000000000 } { n }\nfn main() { let _ = big(0); }\n',
    { expectWrite: { strict: false, checked: false } },
  );
  addDir('checked_inner_doc_and_unicode', {
    'src/main.rt': '#![dialect(Rust)]\nfn 核验(数量: u8) -> u8\n    requires { 数量 ≡ 7 }\n    ensures { result ≡ 7 }\n{\n    //! Inner doc comment.\n    数量\n}\nfn main() { assert_eq!(核验(7), 7); }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'] });
  addDir('nested_async_fn_send', {
    'src/main.rs': 'use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    async fn inner() { ready().await; }\n    x = Rc::new(2u8);\n    let _ = (x, inner);\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addDir('diamond_path_dag', {
    'src/main.rs': 'mod left;\nmod right;\nfn main() { assert_eq!(left::shared::V + right::shared::V, 2); }\n',
    'src/left.rs': '#[path = "shared.rs"]\npub mod shared;\n',
    'src/right.rs': '#[path = "shared.rs"]\npub mod shared;\n',
    'src/shared.rs': 'pub const V: u8 = 1;\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addFile(
    'alt_chain_and_mut_500.rt',
    `#![dialect(Rust)]\nfn f(mut x: i32) { let _ = ${'&mut '.repeat(500)}x; }\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'alt_chain_fn_arrow_500.rt',
    `#![dialect(Rust)]\ntype T = ${'fn() -> '.repeat(500)}();\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'alt_chain_closure_500.rt',
    `#![dialect(Rust)]\nfn f() { let _ = ${'|| '.repeat(500)}1; }\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'alt_chain_assign_500.rt',
    `#![dialect(Rust)]\nfn f(mut a: i32) { ${'a = '.repeat(500)}1; }\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'flat_rust_closures_shifts_cmp.rt',
    `#![dialect(Rust)]\nstruct S { f: u32 }\nfn sink(_: &[bool]) {}\nfn main() {\n    let fs: [fn(i32) -> bool; 130] = [\n${'        |x: i32| x < 0,\n'.repeat(130)}    ];\n    assert!(fs[0](-1));\n    let x: u32 = 1;\n    let y = (x as u64)${' << 0'.repeat(70)};\n    assert_eq!(y, 1);\n    let s = S { f: ${Array(70).fill('(x << 0)').join(' + ')} };\n    assert_eq!(s.f, 70);\n    let z: i32 = 1;\n    sink(&[\n${Array.from({ length: 130 }, (_, i) => `        (z as u32) < ${i},`).join('\n')}\n    ]);\n}\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] },
  );
  addDir('shebang_utf8_unicode_mod', {
    'src/main.rt': '#!/usr/bin/env 编程工具\n#![dialect(Rust)]\n// padding\nmod 数学;\nfn main() { assert_eq!(数学::val(), 42); }\n',
    'src/数学.rt': 'pub fn val() -> u32 { 42 }\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addDir('checked_inner_and_outer_docs', {
    'src/main.rt': '#![dialect(Rust)]\nfn f(x: u8) -> u8\n    requires { x ≡ 7 }\n{\n    //! Inner doc\n    /// Outer line doc\n    fn helper(v: u8) -> u8 { v }\n    helper(x)\n}\nfn g(x: u8) -> u8\n    requires { x ≡ 7 }\n{\n    /*! Inner block doc */\n    /** Outer block doc */\n    const K: u8 = 0;\n    x + K\n}\nfn main() { assert_eq!(f(7) + g(7), 14); }\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'] });
  addDir('async_expr_closure_send', {
    'src/main.rs': 'use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn hold<F>(_: F) {}\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    hold(async || ready().await);\n    x = Rc::new(2u8);\n    let _ = x;\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addDir('async_let_init_await_reject', {
    'src/main.rs': 'use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() -> u8 { 1 }\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    let _v = ready().await;\n    x = Rc::new(2u8);\n    let _ = x;\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n',
  }, { expectWrite: { strict: false, checked: false } });
  addFile(
    'pipe_always_chain_2k.rt',
    `#![dialect(Rust)]\nfn main() { let always = 1u32; let x = ${'1 | '.repeat(2000)}always; assert_eq!(x, 1); }\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] },
  );
  addFile(
    'alt_chain_else_if_5000.rt',
    `#![dialect(Rust)]\nfn main() { if true {}${' else if true {}'.repeat(5000)} }\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'flat_match_range_or_150.rt',
    `#![dialect(Rust)]\nfn f(x: u32) -> u8 {\n    match x {\n        ${Array.from({ length: 150 }, (_, i) => `${i * 2}..=${i * 2 + 1}`).join(' | ')} => 1,\n        _ => 0,\n    }\n}\nfn main() { assert_eq!(f(10), 1); }\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] },
  );
  addFile(
    'flat_if_let_chain_140.rt',
    `#![dialect(Rust)]\nfn f(x: Option<u8>) -> bool {\n    if ${Array(140).fill('let Some(v) = x').join(' && ')} { v == 1 } else { false }\n}\nfn main() { assert!(f(Some(1))); }\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] },
  );
  addFile(
    'flat_qself_const_lt_130.rt',
    `#![dialect(Rust)]\ntrait Val { const N: u32 = 1; }\nimpl Val for u32 {}\nfn f() -> [bool; 130] {\n    [${Array.from({ length: 130 }, (_, i) => `<u32 as Val>::N < ${i}`).join(', ')}]\n}\nfn main() { assert!(f()[2]); }\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] },
  );
  addDir('multi_file_readiness_order', {
    'BUILD.bazel': 'program_test(name = "multi", debug_assertions = False)\n',
    'src/main.rt': '#![dialect(Rust)]\nmod clean;\nmod bad;\nfn main() { let _ = clean::val(); bad::run(); }\n',
    'src/clean.rs': 'pub fn val() -> u8 { 7 }\n',
    'src/bad.rt': '#[total]\npub fn run() { let _ = unsafe { 1u8 }; }\n',
    'specs/spec.antt': 'theorem t : True\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('bazel_quotes_and_blocked_subcrate', {
    'BUILD.bazel': 'program_test(name = "debug_assertions = False", crate_edition = "2021", deps = ["//library/std"])\n',
    'src/main.rs': 'fn main() { below::here(); }\n',
    'below/src/lib.rs': 'pub fn here() {}\n',
    'below/BUILD.bazel': 'rattle_library(name = "foo#bar", debug_assertions = False)\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('path_backtick_readiness', {
    'src/main.rs': '#[path = "missing`mod.rs"]\nmod a;\n#[path = "`triple```edge.rs`"]\nmod b;\nfn main() {}\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('adv_raw_lt_cstr_cfg_main_bazel', {
    'BUILD.bazel': 'program_test(\n    name = "adv_combo",\n    deps = [\n        # standard library\n        "//library/std",\n    ])\nerrors_test(name = "neg", deps = [":missing"], debug_assertions = False)\n',
    'src/main.rt': '#![dialect(Rust)]\n/* outer /* nested */ comment */\nmod sub;\nmod 数学;\nmacro_rules! pair_vals { ($a:expr, $b:expr) => { [$a, $b] }; }\nstruct Buf<const N: usize>([u8; N]);\nfn take_raw<\'r#unsafe, \'r#ghost, \'r#async, \'r#type>(a: &\'r#unsafe str, b: &\'r#ghost str, c: &\'r#async str, d: &\'r#type str) -> (&\'r#unsafe str, &\'r#ghost str, &\'r#async str, &\'r#type str) { (a, b, c, d) }\nfn checked_doc(x: u8) -> u8 requires { x ≡ 7 } ensures { result ≡ 7 } {\n    #![doc = r#"a" [ b"#]\n    x\n}\n#[cfg(unix)]\nfn main() -> u8 {\n    let cs = c"unsafe ghost requires";\n    let rcs = cr#"&pin mut #[total]"#;\n    let rbs = br#"unsafe { 1 }"#;\n    let chars = [\'{\', \'}\', \'\\\'\', \'"\'];\n    let buf = Buf::<2>([1, 2]);\n    let p = (pair_vals!(1u32, 2u32)[0] + pair_vals![3u32, 4u32][0] + pair_vals! { 5u32, 6u32 }[0]) as usize;\n    let (ra, rb, rc, rd) = take_raw("a", "b", "c", "d");\n    let total = ra.len() + rb.len() + rc.len() + rd.len() + cs.to_bytes().len() + rcs.to_bytes().len() + rbs.len() + chars.len() + buf.0.len() + p + usize::from(checked_doc(7)) + usize::from(sub::val()) + usize::from(数学::VAL);\n    assert!(total > 0);\n    0\n}\n#[cfg(not(unix))]\nfn main() -> u8 { let _ = (take_raw("a", "b", "c", "d"), checked_doc(7), sub::val(), 数学::VAL); 0 }\n',
    'src/数学.rt': 'pub const VAL: u8 = 5;\n',
    'src/sub/mod.rs': '#[path = "../子目录"]\nmod inline_box {\n    #[path = "模块 名称.rs"]\n    pub mod unicode_space;\n}\n#[path = r#"../shared/table.in"#]\npub mod table;\npub fn val() -> u8 { inline_box::unicode_space::U + table::T }\n',
    'src/子目录/模块 名称.rs': 'pub const U: u8 = 2;\n',
    'src/shared/table.in': 'pub const T: u8 = 3;\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'], clippyModes: ['checked'] });
  addFile(
    'flat_as_binary_ops_lt_140.rt',
    `#![dialect(Rust)]\nfn check_all(x: i32, y: u32) -> [bool; 140] {\n    [${Array(140).fill('x as u32 - y < 20 && x as u32 * y < 20 && (x as u32 & y) < 20').join(', ')}]\n}\nfn main() { assert!(check_all(10, 1)[0]); }\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] },
  );
  addDir('async_closure_send_reject', {
    'src/main.rs': 'use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() {\n    let f = async || {\n        let mut x = Rc::new(1u8);\n        drop(x);\n        ready().await;\n        x = Rc::new(2u8);\n        let _ = x;\n    };\n    need_send(f());\n}\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('windows_path_sep_and_escape_reject', {
    'src/main.rs': 'mod sub;\n#[path = "sub\\\\win.rs"]\nmod win1;\n#[path = r"sub\\win.rs"]\nmod win2;\nfn main() {}\n',
    'src/sub/mod.rs': '#[path = "../../outside.rs"]\nmod esc;\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('cfg_attr_depth_9_escape_and_win_reject', {
    'src/main.rs': `#[${'cfg_attr(all(), '.repeat(9)}path = "../../outside.rs"${')'.repeat(9)}]\nmod escaped {}\n#[cfg(unix)]\n#[${'cfg_attr(all(), '.repeat(9)}path = r"C:\\evil.rs"${')'.repeat(9)}]\nmod evil;\nfn main() {}\n`,
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'Conditional #[cfg_attr(..., path = ...)] requires a string literal path.' });
  addFile(
    'at_pattern_chain_2000_reject.rt',
    `#![dialect(Rust)]\nfn main() { let ${'a @ '.repeat(2000)}b = 1; let _ = b; }\n`,
    { expectWrite: { strict: false, checked: false } },
  );
  addFile(
    'flat_at_patterns_140_ok.rt',
    `#![dialect(Rust)]\nfn check_match(x: u32) -> u32 {\n    match x {\n        ${Array.from({ length: 140 }, (_, i) => `a @ ${i} => a,`).join('\n        ')}\n        _ => 0,\n    }\n}\nfn main() {\n    ${Array.from({ length: 140 }, (_, i) => `let v${i} @ (x${i}, _) = (${i}u32, 0u8); assert_eq!(v${i}.0, x${i});`).join('\n    ')}\n    assert_eq!(check_match(42), 42);\n}\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] },
  );
  addFile(
    'flat_as_generic_ops_140_ok.rt',
    `#![dialect(Rust)]\ntype Alias<T> = T;\nfn check_ops(x: u16, y: u8, p: *const (), q: *const Vec<u8>) -> [bool; 140] {\n    [${Array(140).fill('x as Alias<u8> * y < 100 && (x as Alias<u8> & y) < 100 && (x as Alias<u8> | y) < 100 && p as *const Vec<u8> < q').join(', ')}]\n}\nfn main() {\n    let vs = [Vec::<u8>::new(), Vec::<u8>::new()];\n    let p: *const Vec<u8> = &vs[0];\n    let q: *const Vec<u8> = &vs[1];\n    assert!(check_ops(2, 3, p.cast(), q)[0]);\n}\n`,
    { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] },
  );
  addDir('bazel_multiline_deps_trailing_attr', {
    'BUILD.bazel': 'rattle_library(\n    name = "f2",\n    deps = [\n        "//library/std",\n    ], debug_assertions = False,\n)\n',
    'src/lib.rs': 'pub fn ok() {}\n',
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'debug_assertions' });
  addDir('bazel_deps_concat_single_line', {
    'BUILD.bazel': 'rattle_library(\n    name = "c1",\n    deps = ["//library/std"] + [":external_dep"],\n)\n',
    'src/lib.rs': 'pub fn ok() {}\n',
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'Bazel deps require manual' });
  addDir('bazel_deps_concat_multiline', {
    'BUILD.bazel': 'rattle_library(\n    name = "c2",\n    deps = [\n        "//library/std",\n    ] + [":external_dep"],\n)\n',
    'src/lib.rs': 'pub fn ok() {}\n',
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'Bazel deps require manual' });
  addDir('bazel_deps_concat_next_line_select', {
    'BUILD.bazel': 'rattle_library(\n    name = "c3",\n    deps =\n        ["//library/std"] + select({"//conditions:default": [":ext"]}),\n)\n',
    'src/lib.rs': 'pub fn ok() {}\n',
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'Bazel deps require manual' });
  addDir('expr_async_closure_send_reject', {
    'src/main.rs': 'use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() {\n    let f = async || if true {\n        let mut x = Rc::new(1u8);\n        drop(x);\n        ready().await;\n        x = Rc::new(2u8);\n        let _ = x;\n    };\n    need_send(f());\n}\n',
  }, { expectWrite: { strict: false, checked: false } });
  addDir('expr_async_closure_send_ok', {
    'src/main.rs': 'use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() {\n    let f = async || if true {\n        { let mut x = Rc::new(1u8); drop(x); x = Rc::new(2u8); drop(x); }\n        ready().await;\n        let x = Rc::new(3u8);\n        let _ = x;\n    };\n    need_send(f());\n}\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] });
  addDir('inline_mod_non_rs_path', {
    'src/main.rs': 'mod inline_box {\n    #[path = r#"nested.in"#]\n    pub mod table;\n}\nfn main() { assert_eq!(inline_box::table::N, 9); }\n',
    'src/inline_box/nested.in': 'pub const N: u8 = 9;\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] });
  addDir('checked_digit_sep_double_ensures_raw_param', {
    'src/main.rt': '#![dialect(Rust)]\r\nfn exact(r#match: u32) -> u32\r\n    requires { r#match ≡ 1_000 }\r\n    ensures { result ≡ 1_000 }\r\n{ r#match }\r\nfn dup(x: u8) -> u8\r\n    ensures { result ≡ 7 }\r\n    ensures { result ≡ 7 }\r\n{x}\r\nfn main() -> u8 {\r\n    assert_eq!(exact(1_000), 1000);\r\n    assert_eq!(dup(7), 7);\r\n    0\r\n}\r\n',
  }, { expectWrite: { strict: false, checked: true }, cargoModes: ['checked'], clippyModes: ['checked'] });
  addDir('non_ascii_nested_submod_and_dir_mod', {
    'src/main.rt': '#![dialect(Rust)]\nmod sub;\nmod 数学;\nmod inline_wrap {\n    mod 工具;\n    pub fn v() -> u8 { 工具::VAL }\n}\nfn main() { assert_eq!(sub::get() + 数学::get() + inline_wrap::v(), 10); }\n',
    'src/sub.rt': 'mod 辅助;\npub fn get() -> u8 { 辅助::VAL }\n',
    'src/sub/辅助.rt': 'pub const VAL: u8 = 2;\n',
    'src/数学/mod.rt': 'mod child;\npub fn get() -> u8 { child::VAL }\n',
    'src/数学/child.rt': 'pub const VAL: u8 = 3;\n',
    'src/inline_wrap/工具.rt': 'pub const VAL: u8 = 5;\n',
  }, { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'], clippyModes: ['strict'] });
  {
    const multiFiles = {};
    const modDecls = [];
    const mainCalls = [];
    for (let i = 0; i < 199; i++) {
      const m = `mod_${String(i).padStart(2, '0')}`;
      modDecls.push(`mod ${m};`);
      mainCalls.push(`    total += ${m}::eval(${i + 1}) + ${m}::extra();`);
      multiFiles[`src/${m}.rt`] = `//! Module ${m} (Unicode: αβγ 数学)\n#[derive(Debug, Clone, Copy)]\npub struct Pair<const N: usize>([u32; N]);\npub fn eval(x: u32) -> u32\n    requires { x ≡ ${i + 1} }\n    ensures { result ≡ ${i + 1} }\n{\n    x\n}\npub fn extra() -> u32 {\n    let p = Pair::<2>([1, ${i + 1}]);\n    let s = c"unsafe ghost";\n    p.0[0] + p.0[1] + (s.to_bytes().len() as u32)\n}\n`;
    }
    multiFiles['src/main.rt'] = `#![dialect(Rust)]\n${modDecls.join('\n')}\nfn main() -> u8 {\n    let mut total = 0u32;\n${mainCalls.join('\n')}\n    assert!(total > 0);\n    0\n}\n`;
    addDir('large_multi_module_checked_parity', multiFiles, {
      expectWrite: { strict: false, checked: true },
      cargoModes: ['checked'],
      clippyModes: ['checked'],
    });
  }
  addDir('unicode_deep_recovery', {
    'src/main.rt': '#![dialect(Rust)]\r\nmod helper;\r\nfn main() { helper::東京(); }',
    'src/helper.rt': `// π\r\npub fn 東京() { let _ = "雪"; ${'{'.repeat(48)}broken(]${'}'.repeat(48)} }`,
  }, { expectWrite: { strict: false, checked: false } });
  addDir('attr_use_main_ref_reject', {
    'src/main.rt': '#![dialect(Rust)]\n#[doc = main]\nuse core::fmt;\nfn main() -> u8 { 0 }\n',
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'numeric main exit status' });
  addDir('attr_extern_crate_dyn_async_reject', {
    'src/main.rt': '#![dialect(Rust)]\ntrait AsyncT { async fn go(&self); }\n#[doc = |x: &dyn AsyncT| x]\nextern crate core;\nfn main() {}\n',
  }, { expectWrite: { strict: false, checked: false }, expectMsg: 'dyn AsyncT is not dyn-compatible' });
  // Shared with the native rustc oracle. Reject each gated operand even
  // if the CLI and WASM agree on an incorrect success result.
  const positions = fs.readFileSync(new URL('../../tests/expression_positions.txt', import.meta.url), 'utf8');
  for (const [index, row] of positions.split(/\r?\n/).entries()) {
    if (!row || row.startsWith('#')) continue;
    const gated = row.startsWith('G ');
    // Unsafe is separately blocked by the converter even in legal positions.
    const write = !gated && !row.includes('unsafe ');
    const body = row.slice(2).replace('@', '{\n  # /* gap */ ![allow(unused)] ');
    addFile(`expression_pos_${index}.rt`, `#![dialect(Rust)]\nfn main() { ${body} }\n`, {
      expectWrite: { strict: write, checked: write },
      expressionGate: gated,
    });
  }

  addFile('async_block_attribute_reject.rt', '#![dialect(Rust)]\nfn main() { let _ = async move { #![allow(unused)] }; }\n', {
    expectWrite: { strict: false, checked: false },
    expectMsg: 'Inner attributes on block expressions',
  });
  addFile('block_inner_attribute_reject.rt', '#![dialect(Rust)]\nfn main() { let _ = { # ![allow(unused)] 1 }; match 1 { _ => { #![allow(unused)] } }; }\n', {
    expectWrite: { strict: false, checked: false },
    expectMsg: 'Inner attributes on block expressions',
  });
  addFile('stable_block_attributes.rt', '#![dialect(Rust)]\nfn main() { #![allow(unused)] async move { #![allow(unused)] }; const { #![allow(unused)] }; loop { #![allow(unused)] break; } }\n', { expectWrite: { strict: true, checked: true }, cargoModes: ['strict'] });
  addFile('closure_inner_attribute_reject.rt', '#![dialect(Rust)]\r\nfn main() {\r\n    let f = |значение: u8| {\r\n        // comment before the unstable attribute\r\n        # ![allow(dead_code)]\r\n        значение\r\n    };\r\n    let _ = f(1);\r\n}\r\n', {
    expectWrite: { strict: false, checked: false },
    expectMsg: 'Inner attributes inside closure bodies are unstable',
  });
  addFile('closure_const_generic_return_inner_attribute_reject.rt', '#![dialect(Rust)]\nstruct Foo<const N: usize>;\nfn main() {\n    let f = || -> Foo<{3}> {\n        #![allow(dead_code)]\n        Foo\n    };\n    let _ = f();\n    fn ok() {\n        #![allow(dead_code)]\n    }\n    ok();\n}\n', {
    expectWrite: { strict: false, checked: false },
    expectMsg: 'Inner attributes inside closure bodies are unstable',
  });
  addFile('closure_nested_return_type_closure_inner_attribute_reject.rt', '#![dialect(Rust)]\nfn main() {\n    let f = || -> [u8; { let _g = || { #![allow(dead_code)] 1 }; 3 }] {\n        #![allow(dead_code)]\n        [0; 3]\n    };\n    let _ = f();\n}\n', {
    expectWrite: { strict: false, checked: false },
    expectMsg: 'Inner attributes inside closure bodies are unstable',
  });
  addFile('closure_brace_type_macro_return_inner_attribute_reject.rt', '#![dialect(Rust)]\nmacro_rules! ty { ($t:ty) => {$t} }\nfn main() {\n    let f = || -> ty!{u8} {\n        #![allow(dead_code)]\n        1\n    };\n    let _ = f();\n}\n', {
    expectWrite: { strict: false, checked: false },
    expectMsg: 'Inner attributes inside closure bodies are unstable',
  });

  for (const name of ['config_pipeline', 'telemetry']) {
    cases.push({
      name,
      input: path.resolve(import.meta.dirname, '../../tests/fixtures/samples', name),
      expectWrite: { strict: true, checked: true },
      cargoModes: ['strict', 'checked'],
      clippyModes: ['strict', 'checked'],
    });
  }

  let runs = 0;
  let parityFailures = 0;
  let cargoRuns = 0;
  let clippyRuns = 0;
  let clippySkipped = 0;
  const failures = [];

  // Leading VT (\x0b) and FF (\x0c) whitespace must align `output_targets` identically to trim_start().
  for (const ws of ['\x0c', '\x0b']) {
    const res = JSON.parse(bindings.migrate([
      'src/main.rt',
      `#![dialect(Rust)]\nfn f(x: u8) -> u8 requires { x ≡ 7 } {\n    //! inner\n${ws}#[allow(dead_code)]\n    fn h() {}\n    x\n}\nfn main() { let _ = f(7); }\n`,
    ], true, 'ws_anchor', undefined, 'checked'));
    const idx = res.entries.findIndex((e) => e.message.includes('#[allow(dead_code)]'));
    if (!res.write || idx < 0 || res.output_targets[idx]?.[0] !== 'main.rs' || res.output_targets[idx]?.[1] !== 6) {
      throw Error(`Incorrect output_targets for leading whitespace ${JSON.stringify(ws)}: ${JSON.stringify(res.output_targets[idx])}`);
    }
  }

  // A path attribute inserts two lines at a line start, and none after
  // another declaration. Each file has its own independent line mapping.
  for (const [separator, expected] of [['\n', 8], [' ', 5]]) {
    const result = JSON.parse(bindings.migrate([
      'src/main.rt', '#![dialect(Rust)]\nmod 数学;' + separator + 'mod 工具;\nfn main() -> u8 { 0 }\n',
      'src/数学.rt', 'pub fn x() {}\n',
      'src/工具.rt', 'pub fn y() {}\n',
    ], true, 'paths', undefined, 'checked'));
    const targets = result.entries.map((entry, i) => [entry, result.output_targets[i]]);
    const exit = targets.find(([entry]) => entry.message.includes('numeric main exit status'));
    const paths = targets.filter(([entry]) => entry.code === 'UR4004');
    if (!result.write || exit[0].line !== (separator === ' ' ? 3 : 4)
        || exit[1][0] !== 'main.rs' || exit[1][1] !== expected
        || paths.length !== 2 || paths[0][1][1] !== 2 || paths[1][1][1] !== (separator === ' ' ? 4 : 5)) {
      throw Error('Incorrect generated output targets for ' + JSON.stringify(targets));
    }
  }

  for (const tc of cases) {
    const directory = fs.statSync(tc.input).isDirectory();
    const rel = directory ? walk(tc.input) : [path.basename(tc.input)];
    if (directory) discoverPathExtras(tc.input, rel);
    // Reconstruct import metadata from the paths omitted from the WASM payload.
    const included = new Set([...rel, 'BUILD.bazel']);
    const skipped = directory ? walk(tc.input, tc.input, [], true)
      .filter(file => !included.has(file)).map(file => file.split(path.sep).join('/')) : [];
    rel.sort();
    const files = rel.flatMap((r) => [
      r.split(path.sep).join('/'),
      fs.readFileSync(directory ? path.join(tc.input, r) : tc.input, 'utf8'),
    ]);
    const bazel = directory && fs.existsSync(path.join(tc.input, 'BUILD.bazel'))
      ? fs.readFileSync(path.join(tc.input, 'BUILD.bazel'), 'utf8')
      : undefined;
    const pkgName = directory
      ? path.basename(fs.realpathSync(tc.input))
      : path.basename(tc.input, path.extname(tc.input));

    for (const mode of ['strict', 'checked', 'audit']) {
      runs++;
      const out = path.join(tmp, `out-${runs}`);
      const args = ['convert', tc.input, '--out', out, ...(mode === 'strict' ? [] : [`--${mode}`])];
      const run = spawnSync(cli, args, { encoding: 'utf8' });
      const wasmJson = bindings.migrate(files, directory, pkgName, bazel, mode);
      const result = JSON.parse(wasmJson);
      result.report = withSkippedFiles(result.report, skipped);
      // The CLI also prints excluded report rows as actionable notices.
      const notices = result.report.split('\n').filter(line => line.includes('[excluded]'))
        .map(line => `Ignored ${line}. Next: use the selected source root or add a module declaration so the file is reachable.\n`).join('');
      const problems = [];

      if ((run.status === 0) !== result.write) problems.push(`exit ${run.status} vs write ${result.write}`);
      if (tc.nestedDependency !== undefined && result.entries.some(e => e.code === 'UR4010') !== tc.nestedDependency) {
        problems.push('wrong nested dependency classification');
      }
      if (tc.unblockedModules && (!result.readiness.ready_to_compile || result.entries.some(e => e.code === 'UR4012'))) {
        problems.push('inactive or mutually exclusive declarations blocked compilation');
      }
      if (tc.rule) {
        const blocked = tc.rule === 'UR4012' || tc.rule === 'UR4013';
        if (result.readiness.ready_to_compile !== !blocked
            || !result.entries.some(e => e.code === tc.rule && e.label === (blocked ? 'rejected' : 'retained'))) {
          problems.push('incorrect module readiness or disposition for ' + tc.rule);
        }
      }
      if (tc.blockerLocations) {
        const locations = result.entries.filter(e => e.severity === 'blocker')
          .map(e => `${e.code} ${e.file}:${e.line}:${e.col}`);
        if (JSON.stringify(locations) !== JSON.stringify(tc.blockerLocations)
            || result.readiness.convertible_files !== 1 || result.readiness.review_items !== 2) {
          problems.push('incorrect Playground readiness or blocker locations: ' + locations);
        }
      }
      if (tc.subtreeDisposition !== undefined) {
        if (tc.subtreeDisposition === 'rejected' && mode !== 'audit' && run.status !== 1) {
          problems.push('expected CLI rejection with exit 1, got ' + run.status);
        }
        const hits = result.entries.filter(e => e.code === 'UR4005');
        if (hits.length !== Number(tc.subtreeDisposition !== null)
            || hits.some(e => e.label !== tc.subtreeDisposition || e.line !== 2
              || !e.suggestion?.includes('雪/mod.rs') || !e.suggestion.includes('mod.rt'))
            || result.entries.some(e => e.code === 'UR4004')) {
          problems.push('incorrect Unicode subtree guard or path rewrite');
        }
      }
      if (tc.cfgErrorFile) {
        const blockers = result.entries.filter(entry => entry.severity === 'blocker');
        const [entry] = blockers;
        if (blockers.length !== 1 || entry.code !== 'UR4013' || entry.file !== tc.cfgErrorFile
            || entry.line !== 2 || entry.col !== 11 || !entry.snippet?.includes('\\u{1B}\\u{202E}')
            || !entry.suggestion?.includes('#[cfg(any(unix, windows))]')) {
          problems.push('incorrect malformed cfg location, snippet, or repair');
        }
      }
      if (tc.expectWrite?.[mode] !== undefined && result.write !== tc.expectWrite[mode]) {
        problems.push(`expected write=${tc.expectWrite[mode]}, got ${result.write}`);
      }
      if (tc.pathError && !result.entries.some(e => e.code === 'UR4006' && e.severity === 'blocker'
          && e.line === 2 && e.col === 3 && e.suggestion)) {
        problems.push('missing actionable UR4006 at 2:3');
      }
      if (tc.expressionGate !== undefined) {
        const hits = result.entries.filter((entry) => entry.code === 'UR5102');
        if (hits.length !== Number(tc.expressionGate) || hits.some(e => e.line !== 3 || e.col !== 3)) {
          problems.push(`unexpected UR5102 source locations: ${JSON.stringify(hits)}`);
        }
      }
      if (tc.expectMsg && !result.entries.some((e) => e.message.includes(tc.expectMsg))) {
        problems.push(`expected entry containing ${JSON.stringify(tc.expectMsg)}`);
      }
      if (result.write) {
        const expected = new Map([['MIGRATION.md', result.report]]);
        if (mode !== 'audit') {
          expected.set('Cargo.toml', result.manifest);
          for (const [file, body] of result.files) expected.set(`src/${file}`, body);
          for (const [file, body] of result.extra_files ?? []) expected.set(file, body);
        }
        const actual = walk(out, out, [], true).map(p => p.split(path.sep).join('/')).sort();
        if (JSON.stringify(actual) !== JSON.stringify([...expected.keys()].sort())) {
          problems.push(`output tree differs: ${actual} vs ${[...expected.keys()]}`);
        }
        for (const [file, body] of expected) {
          if (!actual.includes(file) || !fs.readFileSync(path.join(out, file)).equals(Buffer.from(body))) problems.push(`${file} differs`);
        }
      } else if (run.stderr !== `${notices}${result.report}\nNo project written.\nNext: fix the [rejected] file:line items above and retry, or pass --audit to write MIGRATION.md.\n`) {
        problems.push('stderr report differs');
      }

      const reportRejected = result.report.split('\n').filter((line) => line.startsWith('    ') && line.endsWith('[rejected]')).length;
      const entryRejected = result.entries.filter((entry) => entry.label === 'rejected').length;
      if (reportRejected !== entryRejected) {
        problems.push(`rejected entries ${entryRejected} vs MIGRATION.md ${reportRejected}`);
      }
      const jsonOut = path.join(tmp, `json-${runs}`);
      const jsonArgs = ['convert', tc.input, '--out', jsonOut, '--json', ...(mode === 'strict' ? [] : [`--${mode}`])];
      const jsonRun = spawnSync(cli, jsonArgs, { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 });
      if ((jsonRun.status === 0) !== result.write) {
        problems.push(`--json exit ${jsonRun.status} vs write ${result.write}`);
      } else {
        // Compare the original JSON fields, including escaping and key order.
        // The CLI and WASM wrap these shared fields in different envelopes.
        const rawField = (json, field, next) => {
          const prefix = ',"' + field + '":';
          const end = next ? json.lastIndexOf(',"' + next + '":') : json.trimEnd().length - 1;
          return json.slice(json.indexOf(prefix) + prefix.length, end);
        };
        if (rawField(jsonRun.stdout, 'entries') !== rawField(wasmJson, 'entries', 'output_targets')) {
          problems.push('--json entries differ from WASM');
        }
        if (rawField(jsonRun.stdout, 'readiness', 'files') !== rawField(wasmJson, 'readiness')) {
          problems.push('--json readiness differs from WASM');
        }
      }
      fs.rmSync(jsonOut, { recursive: true, force: true });

      if (problems.length) parityFailures++;

      if (result.write && tc.cargoModes?.includes(mode)) {
        // A fresh target directory makes Cargo compile this exact fixture.
        const env = { ...process.env, CARGO_TARGET_DIR: path.join(out, 'target') };
        if (tc.denyWarnings) env.RUSTFLAGS = '-Dwarnings';
        const chk = spawnSync('cargo', ['check', '--offline', '--all-targets'], { cwd: out, env, encoding: 'utf8' });
        if (chk.status !== 0) problems.push(`cargo check failed: ${chk.stderr.slice(0, 300)}`);
        if (tc.clippyModes?.includes(mode)) {
          if (hasClippy) {
            const clp = spawnSync('cargo', ['clippy', '--offline', '--all-targets', '--', '-D', 'warnings'], { cwd: out, env, encoding: 'utf8' });
            if (clp.status === 0) clippyRuns++;
            else problems.push(`cargo clippy failed: ${clp.stderr.slice(0, 300)}`);
          } else if (process.env.UNRATTLE_REQUIRE_CLIPPY === '1') {
            problems.push('cargo-clippy is required (UNRATTLE_REQUIRE_CLIPPY=1) but not installed');
          } else {
            clippySkipped++;
          }
        }
        const tst = spawnSync('cargo', ['test', '--offline'], { cwd: out, env, encoding: 'utf8' });
        if (tst.status !== 0) problems.push(`cargo test failed: ${tst.stderr.slice(0, 300)}`);
        if (chk.status === 0 && tst.status === 0) cargoRuns++;
      }

      fs.rmSync(out, { recursive: true, force: true });
      if (problems.length) failures.push(`${tc.name} [${mode}]: ${problems.join('; ')}`);
    }
  }

  const clippyNote = clippySkipped > 0
    ? `, ${clippySkipped} clippy run(s) skipped (cargo-clippy not installed)`
    : `, ${clippyRuns} clippy runs passed`;
  console.log(`cross-validate: ${runs - parityFailures}/${runs} parity runs identical, ${cargoRuns} Cargo check+test runs passed${clippyNote}`);
  if (failures.length) {
    console.error(failures.join('\n'));
    process.exitCode = 1;
  }
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
