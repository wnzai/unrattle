// Exercise the actual command, including stderr, exit status and output safety.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { zip } from '../zip.js';
import { MiB } from '../archive.js';

const pack = fileURLToPath(new URL('../pack.mjs', import.meta.url));
const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-pack-'));
const output = path.join(cwd, 'out.zip');
function reject(source, location, hint) {
  const { status, signal, stdout, stderr } = spawnSync(process.execPath, [pack, source, output], {
    cwd, encoding: 'utf8', timeout: 15000,
  });
  assert.equal(signal, null);
  assert.equal(status, 1, source);
  assert.equal(stdout, '');
  assert.match(stderr, /^[^\r\n\u2028\u2029]+\r?\n$/u);
  assert.doesNotMatch(stderr, /ImportError|Node\.js|file:\/\/|\bat async\b|\{ key:/);
  assert.ok(stderr.includes(location), stderr);
  assert.match(stderr, hint);
  assert.equal(fs.existsSync(output), false);
}
function archive(name, bytes, location, hint) {
  fs.writeFileSync(path.join(cwd, name), bytes);
  reject(name, location, hint);
}

try {
  const entry = 'demo/src/main.rt';
  const file = [entry, 'fn main() {}'];
  archive('slip.zip', zip([['demo/../../evil.rt', '']]), 'demo/../../evil.rt', /Fix or remove/);
  archive('control.zip', zip([['demo/\n\u202ert.rt', '']]), 'demo/\\u{A}\\u{202E}rt.rt', /unsafe path/);
  const link = zip([file]);
  link[new DataView(link.buffer).getUint32(link.length - 6, true) + 41] = 0xa0;
  archive('symlink.zip', link, entry, /Replace it with a regular file/);
  archive('duplicate.zip', zip([file, file]), entry, /Remove or rename/);
  archive('truncated.zip', zip([file]).slice(0, -12), 'truncated.zip', /Re-create/);
  archive('empty.zip', zip([]), 'empty.zip', /Choose/);
  archive('large.zip', Buffer.alloc(16 * MiB + 1), 'large.zip', /16 MiB.*split/);
  fs.mkdirSync(path.join(cwd, 'empty'));
  reject('empty', 'empty', /Choose a folder/);
  fs.mkdirSync(path.join(cwd, 'linked'));
  fs.symlinkSync('../empty', path.join(cwd, 'linked/link'), 'dir');
  reject('linked', path.join('linked', 'link'), /regular file/);
  fs.writeFileSync(path.join(cwd, 'binary.rt'), Buffer.from([0xff]));
  reject('binary.rt', 'binary.rt:1', /Re-save/);
  fs.writeFileSync(path.join(cwd, 'linked/large.rt'), Buffer.alloc(16 * MiB + 1));
  reject('linked', 'large.rt', /16 MiB.*reduce/);
  const deep = path.join('deep', ...Array(6).fill('x'.repeat(90)));
  fs.mkdirSync(path.join(cwd, deep), { recursive: true });
  reject('deep', deep, /512 characters.*Shorten/);
  fs.mkdirSync(path.join(cwd, 'many'));
  for (let i = 0; i < 4096; i++) fs.writeFileSync(path.join(cwd, 'many', String(i).padStart(4, '0')), '');
  reject('many', path.join('many', '4095'), /4096 entries.*reduce/);
  reject('missing.rt', 'missing.rt', /ENOENT/);
  console.log('pack: invalid inputs leave no output and print one actionable diagnostic');
} finally {
  fs.rmSync(cwd, { recursive: true, force: true });
}
