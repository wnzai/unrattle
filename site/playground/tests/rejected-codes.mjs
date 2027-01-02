// Find every diagnostic code that the converter can emit as rejected.
//   node site/playground/tests/rejected-codes.mjs             # list codes
//   node site/playground/tests/rejected-codes.mjs --self-test # guard self-test
// messages-sanity.mjs uses scanRejectedCodes() to require a translated
// Playground message for each code. The scan lexes Rust, so braces and
// `#[cfg(test)]` inside strings, chars and comments do not change structure.
// It skips each item, statement or out-of-line module marked test-only and
// keeps the production code after it.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DISPOSITIONS = new Set(['Rejected', 'Lowered', 'Retained']);
const LABELS = new Set(['rejected', 'lowered', 'retained']);
const ITEM_KEYWORDS = new Set(['fn', 'impl', 'struct', 'enum', 'union', 'trait', 'type', 'mod', 'use',
  'const', 'static', 'pub', 'unsafe', 'async', 'extern', 'macro_rules']);
// Calls that read codes from existing findings instead of creating one.
const READERS = new Set(['remove_rejected_attribute_notes']);
const CODE = /^UR\d{4}$/;

// Tokens: { k: 'id' | 'str' | 'p' | 'other', v, line }.
export function lex(src) {
  const out = [];
  let i = 0;
  let line = 1;
  const n = src.length;
  const advance = to => {
    for (; i < to; i++) if (src[i] === '\n') line++;
  };
  const isIdStart = c => /[\p{L}_]/u.test(c);
  const isId = c => /[\p{L}\p{N}_]/u.test(c);
  const quoted = start => {
    // A normal string starting at the opening quote. Returns the body.
    let j = start + 1;
    let body = '';
    while (j < n && src[j] !== '"') {
      if (src[j] === '\\') { body += src[j] + (src[j + 1] ?? ''); j += 2; } else body += src[j++];
    }
    if (j >= n) throw new Error(`unterminated string at line ${line}`);
    return [body, j + 1];
  };
  const raw = start => {
    // start points at `r`. Returns [body, end] or null if not a raw string.
    let j = start + 1;
    let hashes = 0;
    while (src[j] === '#') { hashes++; j++; }
    if (src[j] !== '"') return null;
    const close = '"' + '#'.repeat(hashes);
    const end = src.indexOf(close, j + 1);
    if (end === -1) throw new Error(`unterminated raw string at line ${line}`);
    return [src.slice(j + 1, end), end + close.length];
  };
  while (i < n) {
    const c = src[i];
    if (/\s/.test(c)) { advance(i + 1); continue; }
    if (c === '/' && src[i + 1] === '/') {
      const end = src.indexOf('\n', i);
      advance(end === -1 ? n : end);
      continue;
    }
    if (c === '/' && src[i + 1] === '*') {
      let depth = 0;
      let j = i;
      do {
        if (src.startsWith('/*', j)) { depth++; j += 2; } else if (src.startsWith('*/', j)) { depth--; j += 2; } else j++;
      } while (depth > 0 && j < n);
      if (depth > 0) throw new Error(`unterminated block comment at line ${line}`);
      advance(j);
      continue;
    }
    const startLine = line;
    // String prefixes: b"", c"", r"", br"", cr"", r#""#.
    const prefix = /^(br|cr|b|c|r)?/.exec(src.slice(i, i + 2))[0];
    if (prefix.endsWith('r') && (src[i + prefix.length] === '"' || src[i + prefix.length] === '#')) {
      const r = raw(i + prefix.length - 1);
      if (r) { out.push({ k: 'str', v: r[0], line: startLine }); advance(r[1]); continue; }
    }
    if ((prefix === 'b' || prefix === 'c') && src[i + 1] === '"') {
      const [body, end] = quoted(i + 1);
      out.push({ k: 'str', v: body, line: startLine });
      advance(end);
      continue;
    }
    if (c === '"') {
      const [body, end] = quoted(i);
      out.push({ k: 'str', v: body, line: startLine });
      advance(end);
      continue;
    }
    if (c === "'" || (c === 'b' && src[i + 1] === "'")) {
      const q = c === 'b' ? i + 1 : i;
      if (src[q + 1] === '\\') {
        const end = src.indexOf("'", q + 3);
        out.push({ k: 'other', v: src.slice(q, end + 1), line: startLine });
        advance(end + 1);
        continue;
      }
      const cp = src.codePointAt(q + 1);
      const width = cp > 0xffff ? 2 : 1;
      if (src[q + 1 + width] === "'") {
        out.push({ k: 'other', v: src.slice(q, q + 2 + width), line: startLine });
        advance(q + 2 + width);
        continue;
      }
      // Lifetime or label.
      let j = q + 1;
      while (j < n && isId(src[j])) j++;
      out.push({ k: 'other', v: src.slice(q, j), line: startLine });
      advance(j);
      continue;
    }
    if (c === 'r' && src[i + 1] === '#' && isIdStart(src[i + 2] ?? '')) {
      let j = i + 2;
      while (j < n && isId(src[j])) j++;
      out.push({ k: 'id', v: src.slice(i + 2, j), line: startLine });
      advance(j);
      continue;
    }
    if (isIdStart(c)) {
      let j = i;
      while (j < n && isId(src[j])) j++;
      out.push({ k: 'id', v: src.slice(i, j), line: startLine });
      advance(j);
      continue;
    }
    if (/[0-9]/.test(c)) {
      let j = i;
      while (j < n && /[0-9a-zA-Z_]/.test(src[j])) j++;
      out.push({ k: 'other', v: src.slice(i, j), line: startLine });
      advance(j);
      continue;
    }
    out.push({ k: 'p', v: c, line: startLine });
    advance(i + 1);
  }
  return out;
}

const OPEN = { '(': ')', '[': ']', '{': '}' };
const CLOSE = new Set([')', ']', '}']);
const is = (tok, v) => tok?.k === 'p' && tok.v === v;

function matchClose(toks, open) {
  let depth = 0;
  for (let j = open; j < toks.length; j++) {
    if (toks[j].k !== 'p') continue;
    if (OPEN[toks[j].v]) depth++;
    else if (CLOSE.has(toks[j].v) && --depth === 0) return j;
  }
  throw new Error(`unbalanced ${toks[open].v} at line ${toks[open].line}`);
}

// Attribute at i (`#` or `#!`). Returns { end, testOnly, path } or null.
function attribute(toks, i) {
  if (!is(toks[i], '#')) return null;
  const inner = is(toks[i + 1], '!');
  const open = i + (inner ? 2 : 1);
  if (!is(toks[open], '[')) return null;
  const close = matchClose(toks, open);
  const body = toks.slice(open + 1, close);
  let testOnly = false;
  if (body[0]?.k === 'id' && body[0].v === 'cfg' && is(body[1], '(')) {
    const arg = body.slice(2, -1);
    // cfg(test) and cfg(all(test, ...)) compile only under test.
    testOnly = (arg.length === 1 && arg[0].v === 'test' && arg[0].k === 'id') ||
      (arg[0]?.v === 'all' && is(arg[1], '(') && (() => {
        let depth = 0;
        for (const tok of arg.slice(2, -1)) {
          if (tok.k === 'p' && OPEN[tok.v]) depth++;
          else if (tok.k === 'p' && CLOSE.has(tok.v)) depth--;
          else if (depth === 0 && tok.k === 'id' && tok.v === 'test') return true;
        }
        return false;
      })());
  }
  const pathAttr = body[0]?.k === 'id' && body[0].v === 'path' && is(body[1], '=') && body[2]?.k === 'str'
    ? body[2].v : null;
  return { end: close + 1, inner, testOnly, path: pathAttr };
}

// End (exclusive) of the item or statement starting at i.
function itemEnd(toks, i) {
  const first = toks[i];
  const itemLike = first?.k === 'id' && ITEM_KEYWORDS.has(first.v);
  const isLet = first?.k === 'id' && first.v === 'let';
  let j = i;
  while (j < toks.length) {
    const tok = toks[j];
    if (tok.k === 'p' && CLOSE.has(tok.v)) return j; // end of the enclosing group
    if (tok.k === 'p' && OPEN[tok.v]) {
      const close = matchClose(toks, j);
      j = close + 1;
      if (tok.v === '{' && !isLet) {
        if (toks[j]?.k === 'id' && toks[j].v === 'else') continue;
        return is(toks[j], ';') ? j + 1 : j;
      }
      continue;
    }
    if (is(tok, ';')) return j + 1;
    if (is(tok, ',') && !itemLike) return j + 1;
    j++;
  }
  return j;
}

// Remove test-only items. Returns { toks, testModules: [{ name, path }] }.
export function stripTestOnly(toks) {
  const keep = [];
  const testModules = [];
  let i = 0;
  while (i < toks.length) {
    const attr = attribute(toks, i);
    if (!attr) { keep.push(toks[i++]); continue; }
    if (attr.inner) {
      if (attr.testOnly) {
        // `#![cfg(test)]` makes the rest of the enclosing module test-only.
        let depth = 0;
        let j = attr.end;
        for (; j < toks.length; j++) {
          if (toks[j].k !== 'p') continue;
          if (OPEN[toks[j].v]) depth++;
          else if (CLOSE.has(toks[j].v) && depth-- === 0) break;
        }
        i = j;
        continue;
      }
      keep.push(...toks.slice(i, attr.end));
      i = attr.end;
      continue;
    }
    // Collect the whole attribute list of the next item.
    const attrs = [attr];
    let j = attr.end;
    for (let next; (next = attribute(toks, j)) && !next.inner; j = next.end) attrs.push(next);
    if (!attrs.some(a => a.testOnly)) {
      keep.push(...toks.slice(i, j));
      i = j;
      continue;
    }
    const end = itemEnd(toks, j);
    const item = toks.slice(j, end);
    const modAt = item.findIndex(tok => tok.k === 'id' && tok.v === 'mod');
    if (modAt !== -1 && item[modAt + 1]?.k === 'id' && is(item[modAt + 2], ';')) {
      testModules.push({ name: item[modAt + 1].v, path: attrs.find(a => a.path)?.path ?? null });
    }
    i = end;
  }
  return { toks: keep, testModules };
}

// Out-of-line `mod name;` declarations in production tokens.
function modules(toks) {
  const found = [];
  for (let i = 0; i < toks.length; i++) {
    if (toks[i].k === 'id' && toks[i].v === 'mod' && toks[i + 1]?.k === 'id' && is(toks[i + 2], ';')) {
      let pathAttr = null;
      // Look back over `pub`, `pub(crate)` and attributes for #[path].
      for (let j = i - 1; j >= 0 && j > i - 40; j--) {
        if (is(toks[j], ';') || is(toks[j], '}') || is(toks[j], '{')) break;
        if (toks[j].k === 'id' && toks[j].v === 'path' && is(toks[j + 1], '=') && toks[j + 2]?.k === 'str') pathAttr = toks[j + 2].v;
      }
      found.push({ name: toks[i + 1].v, path: pathAttr });
    }
  }
  return found;
}

// Codes emitted in one file's production tokens.
export function emittedCodes(toks, file = '<input>') {
  const parents = new Array(toks.length).fill(-1);
  const closes = new Map();
  const stack = [];
  toks.forEach((tok, i) => {
    parents[i] = stack.at(-1) ?? -1;
    if (tok.k === 'p' && OPEN[tok.v]) stack.push(i);
    else if (tok.k === 'p' && CLOSE.has(tok.v)) {
      const open = stack.pop();
      if (open === undefined) throw new Error(`${file}:${tok.line}: unbalanced ${tok.v}`);
      closes.set(open, i);
    }
  });
  if (stack.length) throw new Error(`${file}: unclosed ${toks[stack.at(-1)].v} at line ${toks[stack.at(-1)].line}`);
  const sites = [];
  toks.forEach((tok, i) => {
    if (tok.k !== 'str' || !CODE.test(tok.v)) return;
    const prev = toks[i - 1];
    const next = toks[i + 1];
    // Comparisons and match patterns read codes.
    if (is(prev, '=') && (is(toks[i - 2], '=') || is(toks[i - 2], '!'))) return;
    if ((is(next, '=') && (is(toks[i + 2], '=') || is(toks[i + 2], '>'))) || (is(next, '!') && is(toks[i + 2], '='))) return;
    if (is(next, '|') || is(prev, '|')) return;
    const open = parents[i];
    if (open === -1) return sites.push({ code: tok.v, line: tok.line, kind: 'unresolved', file });
    const caller = toks[open - 1];
    if (is(toks[open], '(') && caller?.k === 'id' && READERS.has(caller.v)) return;
    const close = closes.get(open);
    // Dispositions among this group's tokens, skipping nested groups that
    // carry their own code.
    const found = new Set();
    for (let j = open + 1; j < close; j++) {
      const t = toks[j];
      if (t.k === 'p' && OPEN[t.v]) {
        const end = closes.get(j);
        if (toks.slice(j + 1, end).some(x => x.k === 'str' && CODE.test(x.v))) { j = end; continue; }
      }
      if (t.k === 'id' && DISPOSITIONS.has(t.v)) found.add(t.v.toLowerCase());
      if (t.k === 'str' && LABELS.has(t.v)) found.add(t.v);
    }
    sites.push({ code: tok.v, line: tok.line, file, kind: found.has('rejected') ? 'rejected' : found.size ? 'advisory' : 'unresolved' });
  });
  return sites;
}

const walk = dir => fs.readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
  const full = path.join(dir, entry.name);
  return entry.isDirectory() ? walk(full) : entry.name.endsWith('.rs') ? [full] : [];
});

// Scan a crate's src/ directory recursively.
export function scanRejectedCodes(srcDir) {
  const files = walk(srcDir).sort();
  const parsed = new Map(files.map(file => [file, stripTestOnly(lex(fs.readFileSync(file, 'utf8')))]));
  // Files reached only through a test-only `mod` are test code too.
  const excluded = new Set();
  const moduleFile = (decl, parent, name) => {
    const base = path.basename(parent);
    const dir = ['lib.rs', 'main.rs', 'mod.rs'].includes(base)
      ? path.dirname(parent) : path.join(path.dirname(parent), base.replace(/\.rs$/, ''));
    if (decl.path) return [path.resolve(path.dirname(parent), decl.path)];
    return [path.join(dir, name + '.rs'), path.join(dir, name, 'mod.rs')];
  };
  const testRoots = [];
  for (const [file, { testModules }] of parsed) {
    for (const decl of testModules) testRoots.push(...moduleFile(decl, file, decl.name));
  }
  const exclude = file => {
    if (excluded.has(file) || !parsed.has(file)) return;
    excluded.add(file);
    for (const decl of modules(parsed.get(file).toks)) moduleFile(decl, file, decl.name).forEach(exclude);
    for (const decl of parsed.get(file).testModules) moduleFile(decl, file, decl.name).forEach(exclude);
  };
  testRoots.forEach(exclude);
  const sites = [];
  for (const [file, { toks }] of parsed) {
    if (!excluded.has(file)) sites.push(...emittedCodes(toks, path.relative(srcDir, file)));
  }
  const unresolved = sites.filter(site => site.kind === 'unresolved');
  if (unresolved.length) {
    throw new Error('Cannot tell whether these codes are emitted as rejected; pass a literal disposition or add the reader to READERS:\n' +
      unresolved.map(site => `  ${site.file}:${site.line} ${site.code}`).join('\n'));
  }
  return {
    rejected: new Set(sites.filter(site => site.kind === 'rejected').map(site => site.code)),
    sites,
    files: files.filter(file => !excluded.has(file)).map(file => path.relative(srcDir, file)),
    excluded: [...excluded].map(file => path.relative(srcDir, file)),
  };
}

// Codes in CODE_MESSAGES, read from playground.js source text.
export function codeMessagesFrom(playgroundSource) {
  const table = playgroundSource.match(/const CODE_MESSAGES = \{([\s\S]*?)\n\};/)?.[1];
  if (!table) throw new Error('CODE_MESSAGES table not found in playground.js');
  return Object.fromEntries([...table.matchAll(/(UR\d{4}): '(\w+)'/g)].map(([, code, key]) => [code, key]));
}

export function unmappedCodes(rejected, codeMessages) {
  return [...rejected].filter(code => !codeMessages[code]).sort();
}

const here = path.dirname(fileURLToPath(import.meta.url));
export const SRC = path.resolve(here, '../../../src');
export const PLAYGROUND = path.resolve(here, '../playground.js');

async function selfTest() {
  const assert = (await import('node:assert/strict')).default;
  const os = await import('node:os');
  let checks = 0;
  const ok = (cond, message) => { assert.ok(cond, message); checks++; };

  // 1. The real tree: every code emitted as rejected is found, including the
  // ones after convert.rs's `#[cfg(test)] thread_local!`.
  const real = scanRejectedCodes(SRC);
  const rejected = [...real.rejected].sort();
  ok(rejected.includes('UR4012') && rejected.includes('UR4013'), 'UR4012/UR4013 after a test-only item');
  ok(rejected.length >= 34, `only ${rejected.length} rejected codes found`);
  ok(!real.sites.some(site => site.file === 'convert.rs' && site.line > 5454), 'convert.rs tests module was scanned');
  // A code referenced only by tests or comparisons is not a site.
  ok(!real.sites.some(site => site.code === 'UR4004' && site.file === 'convert.rs' && site.line === 6305), 'test-module struct literal was scanned');

  // 2. Dropping any rejected code from the real table must fail the guard.
  const table = codeMessagesFrom(fs.readFileSync(PLAYGROUND, 'utf8'));
  assert.deepEqual(unmappedCodes(real.rejected, table), [], 'real table is incomplete');
  for (const code of rejected) {
    const reduced = { ...table };
    delete reduced[code];
    ok(unmappedCodes(real.rejected, reduced).join() === code, `removing ${code} was not detected`);
  }

  // 3. Lexing: braces, attributes and codes inside strings, chars and comments.
  const codesIn = src => [...new Set(emittedCodes(stripTestOnly(lex(src)).toks)
    .filter(site => site.kind === 'rejected').map(site => site.code))].sort();
  ok(codesIn(`
    #[cfg(test)]
    std::thread_local! { static X: u8 = 0; }
    fn prod() { finding(src, lines, 0, Rejected, "UR9001", "m", None); }
  `).join() === 'UR9001', 'production fn after test-only macro item');
  ok(codesIn(`
    const NOTE: &str = "#[cfg(test)] mod t { }";
    // #[cfg(test)] fn hidden() {
    /* nested /* } */ { */
    const RAW: &str = r#"}"# ;
    const C: char = '}'; const D: char = '{';
    fn life<'a>(x: &'a str) -> &'a str { x }
    fn prod() { push(Disposition::Rejected, "UR9002"); }
  `).join() === 'UR9002', 'structure-looking text in literals and comments');
  ok(codesIn(`
    fn prod() {
        #[cfg(test)]
        let before = snapshot();
        #[cfg(test)]
        assert_eq!(x, { y });
        out.push(Finding { line: 1, disposition: Disposition::Rejected, code: "UR9003", message: m });
        #[cfg(test)]
        out.push(Finding { disposition: Disposition::Rejected, code: "UR9999" });
    }
    #[cfg(all(test, unix))]
    fn only_test() { push(Rejected, "UR9998"); }
    #[cfg(any(test, unix))]
    fn also_prod() { push(Rejected, "UR9004"); }
    #[cfg(test)]
    mod tests { fn t() { push(Rejected, "UR9997"); } }
    fn tail() { Entry::located(file, None, "rejected", "UR9005", msg) }
  `).join() === 'UR9003,UR9004,UR9005', 'test-only statements, items and modules');
  // Advisory codes, comparisons and readers are not rejected emissions.
  ok(codesIn(`
    fn f() {
        push(Lowered, "UR9006");
        push(Retained, "UR9007");
        if finding.code == "UR9008" || "UR9009" != code {}
        remove_rejected_attribute_notes(&mut findings, "UR9010");
        match code { "UR9011" | "UR9012" => {}, _ => {} }
        push(Rejected, "UR9013", vec![note(Lowered, "UR9014")]);
    }
  `).join() === 'UR9013', 'advisory codes, comparisons, readers and nested findings');
  assert.throws(() => emittedCodes(lex('fn f() { let code = "UR9015"; }')).forEach(site => {
    if (site.kind === 'unresolved') throw new Error('unresolved');
  }), /unresolved/);
  checks++;

  // 4. Directory layout: nested files, test-only out-of-line modules.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'orca-unrattle-rejected-codes-'));
  try {
    const write = (rel, text) => {
      fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      fs.writeFileSync(path.join(dir, rel), text);
    };
    write('lib.rs', 'pub mod deep;\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\n#[path = "fixtures/extra.rs"]\nmod extra;\nfn a() { push(Rejected, "UR9101"); }\n');
    write('deep/mod.rs', 'pub mod inner;\n');
    write('deep/inner/leaf.rs', 'fn b() { push(Disposition::Rejected, "UR9102"); }\n');
    write('deep/inner.rs', 'mod leaf;\n#[cfg(test)]\nstatic T: u8 = 0;\nfn c() { push(Rejected, "UR9103"); }\n');
    write('tests.rs', 'mod helpers;\nfn t() { push(Rejected, "UR9901"); }\n');
    write('tests/helpers.rs', 'fn h() { push(Rejected, "UR9902"); }\n');
    write('fixtures/extra.rs', 'fn e() { push(Rejected, "UR9903"); }\n');
    write('testonly.rs', '#![cfg(test)]\nfn x() { push(Rejected, "UR9904"); }\n');
    const scan = scanRejectedCodes(dir);
    ok([...scan.rejected].sort().join() === 'UR9101,UR9102,UR9103', `nested scan found ${[...scan.rejected].sort()}`);
    ok(['fixtures/extra.rs', 'tests.rs', 'tests/helpers.rs'].every(file => scan.excluded.includes(file)), `excluded ${scan.excluded}`);
    for (const code of ['UR9101', 'UR9102', 'UR9103']) {
      const table = { UR9101: 'a', UR9102: 'b', UR9103: 'c' };
      delete table[code];
      ok(unmappedCodes(scan.rejected, table).join() === code, `nested ${code} removal not detected`);
    }
    write('deep/inner/unknown.rs', 'fn u(d: Disposition) { finding(src, lines, 0, d, "UR9105", "m", None); }\n');
    assert.throws(() => scanRejectedCodes(dir), /unknown\.rs:1 UR9105/);
    checks++;
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  ok(!fs.existsSync(dir), 'temporary directory left behind');
  console.log(`rejected-codes self-test: ${checks} checks passed; ${rejected.length} rejected codes in ${real.files.length} files`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes('--self-test')) await selfTest();
  else {
    const { rejected, files } = scanRejectedCodes(SRC);
    console.log(`${rejected.size} rejected codes in ${files.length} files: ${[...rejected].sort().join(' ')}`);
  }
}
