// node site/playground/tests/contract-parity.mjs <wasm-pkg> <release-cli>
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [pkg, cli] = process.argv.slice(2);
const { initSync, migrate } = await import(pathToFileURL(path.resolve(pkg, 'unrattle_wasm.js')));
initSync({ module: fs.readFileSync(path.join(pkg, 'unrattle_wasm_bg.wasm')) });

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'contract-parity-'));
try {
  const input = path.join(tmp, 'matrix');
  const out = path.join(tmp, 'out');
  const files = [];
  let root = '\uFEFF#![dialect(Rust)]\r\n';
  for (let i = 0; i < 199; i++) {
    root += `pub mod m${i};\r\n`;
    files.push([`src/m${i}.rt`, [
      'pub mod inner {',
      'pub use std::fmt::{self as formatting, Debug as DisplayDebug};',
      '#[cfg(',
      '    any(unix, windows)',
      ')]',
      'pub const LABEL: &str = stringify!(r#type);',
      'pub const VALUE: u32 = 7;',
      'use self::VALUE as value;',
      '/// 雪',
      'pub fn f(r#type: u32) -> u32 ensures { result ≡ 7 } requires { r#type ≡ 7 } {r#type}',
      'pub fn g() -> u32 ensures { result ≡ 7 } {value}',
      '}',
    ].join('\r\n')]);
  }
  files.push(['src/lib.rt', root]);
  fs.mkdirSync(path.join(input, 'src'), { recursive: true });
  for (const [name, source] of files) fs.writeFileSync(path.join(input, name), source);
  const wasm = JSON.parse(migrate(files.reverse().flat(), true, 'matrix', undefined, 'checked'));
  const native = JSON.parse(execFileSync(cli, ['convert', input, '--checked', '--json', '--out', out],
    { encoding: 'utf8', maxBuffer: 16 << 20 }));
  assert.equal(wasm.write, true);
  assert.equal(wasm.files.length, 200);
  assert.equal(wasm.entries.filter(e => e.code === 'UR2102').length, 597);
  for (const key of ['write', 'summary', 'counts', 'entries', 'readiness', 'ignored_files', 'extra_files']) {
    assert.deepEqual(wasm[key], native[key], key);
  }
  const first = wasm.entries.findIndex(e => e.file === 'src/m0.rt' && e.code === 'UR2102');
  assert.equal(wasm.entries[first].line, 10);
  assert.deepEqual(wasm.output_targets[first], ['m0.rs', 10]);
  assert.deepEqual(wasm.output_targets[first + 2], ['m0.rs', 13]);
  assert.deepEqual(wasm.files.map(([name]) => name), native.files);
  for (const [name, text] of wasm.files) {
    assert.equal(text, fs.readFileSync(path.join(out, 'src', name), 'utf8'), name);
  }
  assert.equal(wasm.manifest, fs.readFileSync(path.join(out, 'Cargo.toml'), 'utf8'));
  assert.equal(wasm.report, fs.readFileSync(path.join(out, 'MIGRATION.md'), 'utf8'));
  console.log('ok - CLI/WASM checked contracts, 200 files');
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
