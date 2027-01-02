// Node 22+, using the exact WASM module shipped in the offline kit.
import fs from 'node:fs';
import path from 'node:path';
import init, { migrate } from './pkg/unrattle_wasm.js';
import { displayPath, github, local, safePath, withSkippedFiles } from './import.js';
import { zip } from './zip.js';
import { TEXT } from './messages.js';
import { ImportError, MiB, relevant, isIgnoredPath } from './archive.js';

function safeArchiveRoot(name) {
  const cleaned = String(name ?? '')
    .replace(/[/\\:*?"<>|\x00-\x1f]/g, '_')
    .trim()
    .replace(/^[. ]+|[. ]+$/g, '');
  if (!cleaned || /^_+$/.test(cleaned) || /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(cleaned)) {
    return 'migrated-rattle';
  }
  return cleaned;
}

function disk(source) {
  const items = [];
  let count = 0;
  const base = path.basename(path.resolve(source));
  const dirPrefix = base && base !== 'src' && safePath(base) ? base + '/' : 'project/';
  function visit(file, relative) {
    if (++count > 4096) throw new ImportError('diskLimit', file, '4096 entries');
    if (relative.length > 512) throw new ImportError('diskLimit', file, '512 characters');
    const stat = fs.lstatSync(file);
    if (stat.isSymbolicLink()) throw new ImportError('diskSymlink', file);
    if (stat.isDirectory()) {
      for (const name of fs.readdirSync(file).sort()) {
        if (!isIgnoredPath(name))
          visit(path.join(file, name), relative ? relative + '/' + name : name);
      }
    } else if (stat.isFile()) {
      const name = relative ? dirPrefix + relative : path.basename(file);
      if (relevant(relative) && stat.size > 16 * MiB) throw new ImportError('diskLimit', file, '16 MiB');
      items.push([name, { size: stat.size, arrayBuffer: async () => (await fs.openAsBlob(file)).arrayBuffer() }]);
    }
  }
  visit(source, '');
  if (!items.length) throw new ImportError('noSourceFiles', source, '0');
  return local(items);
}

async function main() {
  const [, , source, output, extra] = process.argv;
  if (!source || !output || extra) throw Error('Usage: node pack.mjs <folder|zip|github-url> <new.zip>');
  const data = await (source.startsWith('https://') ? github(source) : disk(source));
  await init({ module_or_path: fs.readFileSync(new URL('./pkg/unrattle_wasm_bg.wasm', import.meta.url)) });
  const result = JSON.parse(migrate(Object.entries(data.files).flat(), data.directory, data.name, data.build ?? undefined, 'strict'));
  const root = `${safeArchiveRoot(data.name)}-rs`;
  const files = [[`${root}/MIGRATION.md`, withSkippedFiles(result.report, data.importSummary?.skippedPaths)]];
  if (result.write) {
    files.push(
      [`${root}/Cargo.toml`, result.manifest],
      ...result.files.map(([p, text]) => [`${root}/src/${p}`, text]),
      ...(result.extra_files ?? []).map(([p, text]) => [`${root}/${p}`, text]),
    );
  } else {
    console.error(result.report);
    process.exitCode = 1;
  }
  fs.writeFileSync(output, zip(files), { flag: 'wx' });
  console.log(result.summary);
}

try {
  await main();
} catch (error) {
  const template = error instanceof ImportError && TEXT.en[error.key];
  const message = template
    ? template.replace(/\{(\d+)\}/g, (_, i) => error.args[i])
    : error?.message || String(error);
  console.error(displayPath(message).replace(/[\u2028\u2029]/g, c => '\\u{' + c.codePointAt(0).toString(16) + '}'));
  process.exitCode = 1;
}
