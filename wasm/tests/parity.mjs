// Byte-for-byte parity between the WebAssembly build and the CLI.
//   node wasm/tests/parity.mjs <pkg-dir> <unrattle-binary> <input>...
// For each input and each mode, it runs `unrattle convert` into a temp dir and
// calls the wasm `migrate` with the same files, then compares exit status,
// MIGRATION.md / stderr report, Cargo.toml, and every generated source file.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { local, withSkippedFiles } from '../../site/playground/import.js';
import { discoverPathTargets } from '../../site/playground/archive.js';

const [pkg, cli, ...inputs] = process.argv.slice(2);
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

let runs = 0;
const failures = [];
for (const input of inputs) {
  const directory = fs.statSync(input).isDirectory();
  const rel = directory ? walk(input) : [path.basename(input)];
  if (directory) discoverPathExtras(input, rel);
  // Use the actual folder importer so an extension or path-rule divergence
  // fails parity even when the core receives identical source text.
  const skipped = directory ? (await local(walk(input, input, [], true).map(file => [
    'project/' + file.split(path.sep).join('/'), fs.readFileSync(path.join(input, file)),
  ]))).importSummary.skippedPaths : [];
  rel.sort();
  const files = rel.flatMap((r) => [r.split(path.sep).join('/'), fs.readFileSync(directory ? path.join(input, r) : input, 'utf8')]);
  const bazel = directory && fs.existsSync(path.join(input, 'BUILD.bazel')) ? fs.readFileSync(path.join(input, 'BUILD.bazel'), 'utf8') : undefined;
  const pkgName = directory ? path.basename(fs.realpathSync(input)) : path.basename(input, path.extname(input));
  for (const mode of ['strict', 'checked', 'audit']) {
    runs++;
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-parity-'));
    const out = path.join(tmp, 'out');
    const args = ['convert', input, '--out', out, ...(mode === 'strict' ? [] : [`--${mode}`])];
    const run = spawnSync(cli, args, { encoding: 'utf8' });
    const result = JSON.parse(bindings.migrate(files, directory, pkgName, bazel, mode));
    result.report = withSkippedFiles(result.report, skipped);
    const problems = [];
    if ((run.status === 0) !== result.write) problems.push(`exit ${run.status} vs write ${result.write}`);
    if (result.write) {
      if (fs.readFileSync(path.join(out, 'MIGRATION.md'), 'utf8') !== result.report) problems.push('MIGRATION.md differs');
      if (mode !== 'audit') {
        if (fs.readFileSync(path.join(out, 'Cargo.toml'), 'utf8') !== result.manifest) problems.push('Cargo.toml differs');
        const written = walk(path.join(out, 'src'), path.join(out, 'src'), [], true).sort().map((p) => p.split(path.sep).join('/'));
        const generated = result.files.map(([p]) => p).sort();
        if (JSON.stringify(written) !== JSON.stringify(generated)) problems.push(`files ${written} vs ${generated}`);
        for (const [p, rust] of result.files) {
          if (fs.readFileSync(path.join(out, 'src', p), 'utf8') !== rust) problems.push(`src/${p} differs`);
        }
        const cratesDir = path.join(out, 'crates');
        const writtenExtra = fs.existsSync(cratesDir)
          ? walk(cratesDir, out, [], true).sort().map((p) => p.split(path.sep).join('/'))
          : [];
        const generatedExtra = (result.extra_files ?? []).map(([p]) => p).sort();
        if (JSON.stringify(writtenExtra) !== JSON.stringify(generatedExtra)) {
          problems.push(`extra_files ${writtenExtra} vs ${generatedExtra}`);
        }
        for (const [p, text] of result.extra_files ?? []) {
          if (fs.readFileSync(path.join(out, p), 'utf8') !== text) problems.push(`${p} differs`);
        }
      }
    } else if (run.stderr !== `${result.report}\nNo project written.\nNext: fix the [rejected] file:line items above and retry, or pass --audit to write MIGRATION.md.\n`) {
      problems.push('stderr report differs');
    }
    const reportRejected = result.report.split('\n').filter((line) => line.startsWith('    ') && line.endsWith('[rejected]')).length;
    const entryRejected = result.entries.filter((entry) => entry.label === 'rejected').length;
    if (reportRejected !== entryRejected) {
      problems.push(`rejected entries ${entryRejected} vs MIGRATION.md ${reportRejected}`);
    }
    // Verify CLI --json entries and readiness match WASM byte-for-byte (including col, snippet, suggestion).
    const jsonOut = path.join(tmp, 'json-out');
    const jsonArgs = ['convert', input, '--out', jsonOut, '--json', ...(mode === 'strict' ? [] : [`--${mode}`])];
    const jsonRun = spawnSync(cli, jsonArgs, { encoding: 'utf8' });
    if ((jsonRun.status === 0) !== result.write) {
      problems.push(`--json exit ${jsonRun.status} vs write ${result.write}`);
    } else if (jsonRun.stderr.length > 0) {
      problems.push(`--json wrote unexpected stderr: ${jsonRun.stderr.slice(0, 120)}`);
    } else {
      const cliJson = JSON.parse(jsonRun.stdout);
      const actual = cliJson.ignored_files.filter(item => item.reason === 'non-source').map(item => item.path);
      if (JSON.stringify(actual.sort()) !== JSON.stringify([...skipped].sort())) problems.push('skipped paths differ');
      if (JSON.stringify(cliJson.entries) !== JSON.stringify(result.entries)) {
        problems.push('--json entries differ from WASM');
      }
      if (JSON.stringify(cliJson.readiness) !== JSON.stringify(result.readiness)) {
        problems.push('--json readiness differs from WASM');
      }
    }
    fs.rmSync(tmp, { recursive: true, force: true });
    if (problems.length) failures.push(`${input} [${mode}]: ${problems.join('; ')}`);
  }
}
console.log(`wasm/CLI parity: ${runs - failures.length}/${runs} runs identical over ${inputs.length} inputs`);
if (failures.length) { console.error(failures.join('\n')); process.exit(1); }
