// Byte-for-byte parity between the WebAssembly build and the CLI.
//   node wasm/tests/parity.mjs <pkg-dir> <unrattle-binary> <input>...
// For each input and each mode, it runs `unrattle convert` into a temp dir and
// calls the wasm `migrate` with the same files, then compares exit status,
// MIGRATION.md / stderr report, Cargo.toml, and every generated source file.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [pkg, cli, ...inputs] = process.argv.slice(2);
const bindings = await import(path.resolve(pkg, 'unrattle_wasm.js'));
await bindings.default({ module_or_path: fs.readFileSync(path.resolve(pkg, 'unrattle_wasm_bg.wasm')) });

function walk(dir, base = dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('.') || entry.name === 'target') continue;
    const full = path.join(dir, entry.name);
    if (fs.statSync(full).isDirectory()) walk(full, base, out);
    else if (/\.(rt|rs|antt)$/.test(entry.name)) out.push(path.relative(base, full));
  }
  return out;
}

let runs = 0;
const failures = [];
for (const input of inputs) {
  const directory = fs.statSync(input).isDirectory();
  const rel = directory ? walk(input).sort() : [path.basename(input)];
  const files = rel.flatMap((r) => [r.split(path.sep).join('/'), fs.readFileSync(directory ? path.join(input, r) : input, 'utf8')]);
  const bazel = directory && fs.existsSync(path.join(input, 'BUILD.bazel')) ? fs.readFileSync(path.join(input, 'BUILD.bazel'), 'utf8') : undefined;
  const pkgName = directory ? path.basename(fs.realpathSync(input)) : '';
  for (const mode of ['strict', 'checked', 'audit']) {
    runs++;
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-parity-'));
    const out = path.join(tmp, 'out');
    const args = ['convert', input, '--out', out, ...(mode === 'strict' ? [] : [`--${mode}`])];
    const run = spawnSync(cli, args, { encoding: 'utf8' });
    const result = JSON.parse(bindings.migrate(files, directory, pkgName, bazel, mode));
    const problems = [];
    if ((run.status === 0) !== result.write) problems.push(`exit ${run.status} vs write ${result.write}`);
    if (result.write) {
      if (fs.readFileSync(path.join(out, 'MIGRATION.md'), 'utf8') !== result.report) problems.push('MIGRATION.md differs');
      if (mode !== 'audit') {
        if (fs.readFileSync(path.join(out, 'Cargo.toml'), 'utf8') !== result.manifest) problems.push('Cargo.toml differs');
        const written = walk(path.join(out, 'src')).sort().map((p) => p.split(path.sep).join('/'));
        const generated = result.files.map(([p]) => p).sort();
        if (JSON.stringify(written) !== JSON.stringify(generated)) problems.push(`files ${written} vs ${generated}`);
        for (const [p, rust] of result.files) {
          if (fs.readFileSync(path.join(out, 'src', p), 'utf8') !== rust) problems.push(`src/${p} differs`);
        }
      }
    } else if (run.stderr !== `${result.report}\nNo project written.\n`) {
      problems.push('stderr report differs');
    }
    fs.rmSync(tmp, { recursive: true, force: true });
    if (problems.length) failures.push(`${input} [${mode}]: ${problems.join('; ')}`);
  }
}
console.log(`wasm/CLI parity: ${runs - failures.length}/${runs} runs identical over ${inputs.length} inputs`);
if (failures.length) { console.error(failures.join('\n')); process.exit(1); }
