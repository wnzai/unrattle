import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../../..');
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const cn = read('README.zh-CN.md');
const tw = read('README.zh-TW.md');
const home = read('site/home.js');
const homepage = read('site/index.html');
const playground = read('site/playground/index.html');
for (const [name, text] of [['README.zh-CN.md', cn], ['README.zh-TW.md', tw]]) {
  const playgroundIntro = text.split('\n').find((line) => line.includes('立即浏览器试用') || line.includes('立即瀏覽器試用'));
  assert.ok(playgroundIntro && !playgroundIntro.includes('unrattle.github.io/unrattle/playground/)**'), `${name} has no stray bold marker after the fallback link`);
  assert.match(text, /https:\/\/unrattle\.pages\.dev\/playground\//, `${name} has pages.dev Playground entry`);
  assert.match(text, /https:\/\/unrattle\.online\/playground\//, `${name} keeps online fallback`);
  assert.match(text, /https:\/\/wnzai\.github\.io\/unrattle\/playground\//, `${name} keeps GitHub Pages fallback`);
}
assert.match(home, /lang === 'zh-CN' \|\| lang === 'zh-TW' \? 'https:\/\/unrattle\.pages\.dev'/, 'Chinese homepage links use pages.dev');
assert.match(homepage, /unrattle\.pages\.dev\/playground\//, 'homepage lists pages.dev mirror');
assert.match(playground, /canonical" href="https:\/\/unrattle\.online\/playground\//, 'Playground canonical stays unrattle.online');
assert.match(playground, /og:url" content="https:\/\/unrattle\.online\/playground\//, 'Playground og:url stays unrattle.online');
console.log('ok - Playground entry links and canonical URLs are consistent');
