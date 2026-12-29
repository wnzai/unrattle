// Verify Pages cache policy against a staged artifact.
import fs from 'node:fs';
import path from 'node:path';

const [root = '_site'] = process.argv.slice(2);
const headers = fs.readFileSync(path.join(root, '_headers'), 'utf8');
if (!headers.includes('max-age=31536000, immutable') || !headers.includes('max-age=0, must-revalidate')) throw new Error('missing cache policies');
const hashed = /\.[0-9a-f]{12}\.(?:js|css|wasm)$/;
const assets = [];
function walk(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full);
    else if (/\.(?:js|css|wasm)$/.test(entry.name) && entry.name !== 'sw.js') assets.push(full);
  }
}
walk(root);
if (assets.length && assets.some((file) => !hashed.test(path.basename(file)))) throw new Error('unhashed static asset in immutable artifact');
for (const html of ['index.html', path.join('playground', 'index.html')]) {
  if (fs.existsSync(path.join(root, html)) && !headers.includes(`/${html.replaceAll(path.sep, '/')}`)) throw new Error(`missing revalidation rule for ${html}`);
}
console.log(`headers: ${assets.length} hashed assets verified`);
