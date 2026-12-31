// pages.yml deploys and ci.yml tests the same artifact: both stage it with
// scripts/stage-site.sh, and neither hashes or stamps the site on its own.
//   node site/playground/tests/pages-parity.mjs
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../../..');
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const pages = read('.github/workflows/pages.yml');
const ci = read('.github/workflows/ci.yml');
const stage = read('scripts/stage-site.sh');

assert.match(pages, /run: sh scripts\/stage-site\.sh _site\n/, 'pages.yml stages _site with stage-site.sh');
assert.match(ci, /sh scripts\/stage-site\.sh "\$hashed"\n/, 'ci.yml stages its hashed site with stage-site.sh');
// Shell commands only (trigger path lists may name the scripts).
const commands = (text) => text.split('\n').filter((line) => !/^\s*- '/.test(line) && !/^\s*#/.test(line)).join('\n');
for (const [name, text] of [['pages.yml', commands(pages)], ['ci.yml', commands(ci)]]) {
  assert.doesNotMatch(text, /hash-site-assets\.py/, `${name} must hash only through stage-site.sh`);
  assert.doesNotMatch(text, /cp -R site "\$hashed"/, `${name} must not test an ad-hoc copy of site/`);
}
assert.match(pages, /path: _site\n/, 'pages.yml uploads the staged _site');
assert.match(pages, /- 'scripts\/stage-site\.sh'/, 'pages.yml redeploys when stage-site.sh changes');
// The WASM inputs are built the same way in both workflows.
for (const [name, text] of [['pages.yml', pages], ['ci.yml', ci]]) {
  assert.match(text, /UNRATTLE_REQUIRE_WASM_OPT: '1'/, `${name} requires wasm-opt`);
  assert.match(text, /wasm-bindgen-cli --version 0\.2\.130/, `${name} pins wasm-bindgen`);
  assert.match(text, /sh scripts\/build-wasm\.sh/, `${name} builds WASM with build-wasm.sh`);
  assert.ok(text.includes('cp -R tests/fixtures/official/first_programs/word_frequency/src "$RUNNER_TEMP/word_frequency/"'), `${name} stages the bundled source tree`);
  assert.match(text, /pack\.mjs "\$RUNNER_TEMP\/word_frequency" site\/playground\/pkg\/word_frequency-rs\.zip/, `${name} packs the same example`);
}
for (const step of ['site/404.html', 'site/_headers', 'hash-site-assets.py', 'sw-cache.py', 'headers.mjs', 'repository.json']) {
  assert.ok(stage.includes(step), `stage-site.sh includes ${step}`);
}
// Every file the published pages need from site/ is staged.
for (const file of ['404.html', 'index.html', 'home.css', 'home.js', 'stage.js', 'language.js']) {
  assert.ok(stage.includes(`site/${file}`), `stage-site.sh copies site/${file}`);
}
console.log('ok - pages.yml and ci.yml build the Pages artifact with the same stage-site.sh');
