// Node 22+, using the exact WASM module shipped in the offline kit.
import fs from 'node:fs';
import path from 'node:path';
import init, { migrate } from './pkg/unrattle_wasm.js';
import { github, local } from './import.js';
import { zip } from './zip.js';
import { MiB, relevant } from './archive.js';

function disk(source) {
  const items = [];
  let count = 0;
  function visit(file, relative) {
    if (++count > 4096 || relative.length > 512) throw Error('Folder too large');
    const stat = fs.lstatSync(file);
    if (stat.isSymbolicLink()) throw Error('Symlinks are unsupported');
    if (stat.isDirectory()) {
      for (const name of fs.readdirSync(file)) {
        if (!name.startsWith('.') && name !== 'target')
          visit(path.join(file, name), relative ? relative + '/' + name : name);
      }
    } else if (stat.isFile() && (!relative || relevant(relative))) {
      const name = relative ? 'project/' + relative : path.basename(file);
      if (stat.size > 16 * MiB) throw Error('Input too large');
      items.push([name, { size: stat.size, arrayBuffer: async () => (await fs.openAsBlob(file)).arrayBuffer() }]);
    }
  }
  visit(source, '');
  return local(items);
}

const [, , source, output, extra] = process.argv;
if (!source || !output || extra) throw Error('Usage: node pack.mjs <folder|zip|github-url> <new.zip>');
const data = await (source.startsWith('https://') ? github(source) : disk(source));
await init({ module_or_path: fs.readFileSync(new URL('./pkg/unrattle_wasm_bg.wasm', import.meta.url)) });
const result = JSON.parse(migrate(Object.entries(data.files).flat(), data.directory, data.name, data.build ?? undefined, 'strict'));
const files = [['MIGRATION.md', result.report]];
if (result.write) {
  files.push(
    ['Cargo.toml', result.manifest],
    ...result.files.map(([p, text]) => ['src/' + p, text]),
    ...(result.extra_files ?? []).map(([p, text]) => [p, text]),
  );
} else {
  console.error(result.report);
  process.exitCode = 1;
}
fs.writeFileSync(output, zip(files), { flag: 'wx' });
console.log(result.summary);
