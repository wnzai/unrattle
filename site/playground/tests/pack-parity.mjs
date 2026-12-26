// Regression test verifying that a pre-packaged sample ZIP produced by pack.mjs
// matches the CLI's converted output in outer directory structure, file list,
// package name, and per-file SHA-256 digests.
//   node site/playground/tests/pack-parity.mjs <packaged.zip> <fixture-dir> <cli-binary>
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [zipFile, fixtureDir, cli] = process.argv.slice(2);
if (!zipFile || !fixtureDir || !cli) {
  throw new Error('Usage: node site/playground/tests/pack-parity.mjs <packaged.zip> <fixture-dir> <cli-binary>');
}

function walkFiles(dir, base = dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkFiles(full, base, out);
    else if (entry.isFile()) out.push(path.relative(base, full).split(path.sep).join('/'));
  }
  return out;
}

function sha256(file) {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'unrattle-pack-parity-'));
try {
  const fixtureName = path.basename(path.resolve(fixtureDir));
  const expectedRoot = `${fixtureName}-rs`;
  const unpacked = path.join(tmp, 'unpacked');
  const cliOut = path.join(tmp, 'cli-out');
  fs.mkdirSync(unpacked);

  execFileSync('unzip', ['-q', path.resolve(zipFile), '-d', unpacked]);
  const topEntries = fs.readdirSync(unpacked).sort();
  assert.deepEqual(
    topEntries,
    [expectedRoot],
    `expected ZIP to contain only top-level directory ${expectedRoot}/, got: ${topEntries.join(', ')}`,
  );

  const cliRun = spawnSync(path.resolve(cli), ['convert', path.resolve(fixtureDir), '--out', cliOut], {
    encoding: 'utf8',
  });
  assert.equal(cliRun.status, 0, `CLI convert failed: ${cliRun.stderr}`);

  const zipProjectDir = path.join(unpacked, expectedRoot);
  const zipFiles = walkFiles(zipProjectDir);
  const cliFiles = walkFiles(cliOut);
  assert.deepEqual(zipFiles, cliFiles, `file manifest mismatch: ZIP=${zipFiles} CLI=${cliFiles}`);

  for (const rel of cliFiles) {
    const zipHash = sha256(path.join(zipProjectDir, rel));
    const cliHash = sha256(path.join(cliOut, rel));
    assert.equal(zipHash, cliHash, `SHA-256 mismatch for ${rel}: ZIP=${zipHash} CLI=${cliHash}`);
  }

  const cargoToml = fs.readFileSync(path.join(zipProjectDir, 'Cargo.toml'), 'utf8');
  assert.ok(
    cargoToml.includes(`name = "${fixtureName}"`),
    `expected Cargo.toml package/bin name "${fixtureName}", got:\n${cargoToml}`,
  );
  assert.ok(
    !cargoToml.includes('name = "project"'),
    `unexpected hardcoded package name "project" in Cargo.toml:\n${cargoToml}`,
  );

  console.log(`ok - ${path.basename(zipFile)} matches CLI (${cliFiles.length} files, outer ${expectedRoot}/, SHA-256 identical)`);
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
