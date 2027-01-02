// Find every diagnostic code that the converter can emit as rejected.
//   node site/playground/tests/rejected-codes.mjs             # list codes
//   node site/playground/tests/rejected-codes.mjs --self-test # guard self-test
// messages-sanity.mjs uses this to require a translated Playground message
// (CODE_MESSAGES in messages.js) for each code.
//
// The scan follows Rust's module tree from src/lib.rs and src/main.rs,
// including explicit #[path] targets of any extension. It lexes Rust and
// decodes string escapes, so text in strings, chars and comments never
// changes structure. cfg predicates are evaluated with test = false and
// every other predicate unknown; an item is dropped only when it cannot
// compile outside tests. A code counts only when it is the code argument of
// a known emitter whose disposition is a literal Disposition variant (or a
// literal label for Entry::located). Anything else fails the scan.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const CODE = /^UR\d{4}$/;
const DISPOSITIONS = new Set(['Rejected', 'Lowered', 'Retained']);
const LABELS = new Set(['rejected', 'lowered', 'retained']);
const PATH_PREFIXES = new Set(['crate', 'self', 'super', 'convert', 'Disposition']);
// Emitters: argument positions of the disposition (or label) and the code.
const SIGNATURES = {
  finding: { disp: 3, code: 4 },
  finding_owned: { disp: 3, code: 4 },
  push_finding: { disp: 3, code: 4 },
  at_line: { qualifiers: ['Finding'], disp: 4, code: 5 },
  located: { qualifiers: ['Entry', 'Self'], label: 4, code: 5 },
  located_owned: { qualifiers: ['Entry', 'Self'], label: 4, code: 5 },
};
// project.rs BuildFinding tuples pushed onto `findings`.
const TUPLE = { disp: 2, code: 3, arity: 6 };
// Struct literals that carry a disposition field.
const STRUCTS = { Finding: 'disposition' };
// Calls that only read codes from existing findings.
const READERS = new Set(['remove_rejected_attribute_notes']);

// ---------- lexer ----------
const SIMPLE_ESCAPES = { n: '\n', r: '\r', t: '\t', '\\': '\\', '0': '\0', "'": "'", '"': '"' };

// Decode the body of a non-raw Rust string literal.
export function decodeRustString(body, line = 0) {
  let out = '';
  for (let i = 0; i < body.length; i++) {
    if (body[i] !== '\\') { out += body[i]; continue; }
    const c = body[++i];
    if (c in SIMPLE_ESCAPES) { out += SIMPLE_ESCAPES[c]; continue; }
    if (c === '\n' || (c === '\r' && body[i + 1] === '\n')) {
      // Line continuation skips the newline and following whitespace.
      if (c === '\r') i++;
      while (/[ \t\n\r]/.test(body[i + 1] ?? '')) i++;
      continue;
    }
    if (c === 'x') {
      const hex = body.slice(i + 1, i + 3);
      if (!/^[0-9a-fA-F]{2}$/.test(hex)) throw new Error(`line ${line}: bad \\x escape`);
      out += String.fromCharCode(parseInt(hex, 16));
      i += 2;
      continue;
    }
    if (c === 'u') {
      const m = /^\{([0-9a-fA-F_]{1,8})\}/.exec(body.slice(i + 1));
      if (!m) throw new Error(`line ${line}: bad \\u escape`);
      out += String.fromCodePoint(parseInt(m[1].replace(/_/g, ''), 16));
      i += m[0].length;
      continue;
    }
    throw new Error(`line ${line}: unknown string escape \\${c}`);
  }
  return out;
}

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
    let j = start + 1;
    while (j < n && src[j] !== '"') j += src[j] === '\\' ? 2 : 1;
    if (j >= n) throw new Error(`unterminated string at line ${line}`);
    return [decodeRustString(src.slice(start + 1, j), line), j + 1];
  };
  const raw = start => {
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
        if (end === -1) throw new Error(`unterminated char at line ${line}`);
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
const id = (tok, v) => tok?.k === 'id' && (v === undefined || tok.v === v);

export function groups(toks, file) {
  const parent = new Array(toks.length).fill(-1);
  const close = new Map();
  const stack = [];
  toks.forEach((tok, i) => {
    parent[i] = stack.at(-1) ?? -1;
    if (tok.k === 'p' && OPEN[tok.v]) stack.push(i);
    else if (tok.k === 'p' && CLOSE.has(tok.v)) {
      const open = stack.pop();
      if (open === undefined || OPEN[toks[open].v] !== tok.v) throw new Error(`${file}:${tok.line}: unbalanced ${tok.v}`);
      close.set(open, i);
    }
  });
  if (stack.length) throw new Error(`${file}: unclosed ${toks[stack.at(-1)].v} at line ${toks[stack.at(-1)].line}`);
  return { parent, close };
}

// Split [start, end) at top-level commas. Empty trailing parts are dropped.
export function split(toks, start, end, close) {
  const parts = [];
  let from = start;
  for (let j = start; j < end; j++) {
    if (toks[j].k === 'p' && OPEN[toks[j].v]) { j = close.get(j); continue; }
    if (is(toks[j], ',')) { parts.push([from, j]); from = j + 1; }
  }
  if (from < end) parts.push([from, end]);
  return parts;
}

// ---------- cfg ----------
// Three-valued: true, false, or 'u' (unknown). Only `test` is known (false).
const and = values => values.includes(false) ? false : values.every(v => v === true) ? true : 'u';
const or = values => values.includes(true) ? true : values.every(v => v === false) ? false : 'u';

export function evalCfg(toks, start, end, close) {
  if (start >= end) throw new Error(`line ${toks[start - 1]?.line}: empty cfg predicate`);
  const head = toks[start];
  if (!id(head)) throw new Error(`line ${head.line}: unsupported cfg predicate ${head.v}`);
  if (start + 1 === end) return head.v === 'test' ? false : 'u';
  if (is(toks[start + 1], '=') && toks[start + 2]?.k === 'str' && start + 3 === end) return 'u';
  if (is(toks[start + 1], '(') && close.get(start + 1) === end - 1) {
    const args = split(toks, start + 2, end - 1, close).map(([a, b]) => evalCfg(toks, a, b, close));
    if (head.v === 'all') return and(args);
    if (head.v === 'any') return or(args);
    if (head.v === 'not') {
      if (args.length !== 1) throw new Error(`line ${head.line}: not() takes one predicate`);
      return args[0] === 'u' ? 'u' : !args[0];
    }
    return 'u';
  }
  throw new Error(`line ${head.line}: unsupported cfg predicate`);
}

// Effect of the meta items in [start, end) under `active` (true or 'u').
function metaEffect(toks, start, end, close, active, effect) {
  for (const [a, b] of split(toks, start, end, close)) {
    const name = toks[a];
    if (id(name, 'cfg') && is(toks[a + 1], '(') && close.get(a + 1) === b - 1) {
      const preds = split(toks, a + 2, b - 1, close);
      if (preds.length !== 1) throw new Error(`line ${name.line}: cfg() takes one predicate`);
      const value = evalCfg(toks, preds[0][0], preds[0][1], close);
      effect.cfg.push(active === true ? value : value === false ? 'u' : value === true ? true : 'u');
    } else if (id(name, 'cfg_attr') && is(toks[a + 1], '(') && close.get(a + 1) === b - 1) {
      const parts = split(toks, a + 2, b - 1, close);
      if (parts.length < 2) throw new Error(`line ${name.line}: cfg_attr needs a predicate and attributes`);
      const pred = evalCfg(toks, parts[0][0], parts[0][1], close);
      if (pred === false) continue;
      const inner = active === true && pred === true ? true : 'u';
      metaEffect(toks, parts[1][0], parts.at(-1)[1], close, inner, effect);
    } else if (id(name, 'path')) {
      if (!is(toks[a + 1], '=') || toks[a + 2]?.k !== 'str' || a + 3 !== b) {
        throw new Error(`line ${name.line}: unsupported #[path] form`);
      }
      effect.paths.push({ path: toks[a + 2].v, certain: active === true });
    }
  }
}

// Attribute at i (`#[..]` or `#![..]`). Returns { end, inner, cfg, paths } or null.
function attribute(toks, i, close) {
  if (!is(toks[i], '#')) return null;
  const inner = is(toks[i + 1], '!');
  const open = i + (inner ? 2 : 1);
  if (!is(toks[open], '[')) return null;
  const end = close.get(open);
  const effect = { cfg: [], paths: [] };
  metaEffect(toks, open + 1, end, close, true, effect);
  return { end: end + 1, inner, cfg: and(effect.cfg), paths: effect.paths };
}

const ITEM_KEYWORDS = new Set(['fn', 'impl', 'struct', 'enum', 'union', 'trait', 'type', 'mod', 'use',
  'const', 'static', 'pub', 'unsafe', 'async', 'extern', 'macro_rules']);

// End (exclusive) of the item or statement starting at i.
function itemEnd(toks, i, close) {
  const itemLike = id(toks[i]) && ITEM_KEYWORDS.has(toks[i].v);
  const isLet = id(toks[i], 'let');
  for (let j = i; j < toks.length;) {
    const tok = toks[j];
    if (tok.k === 'p' && CLOSE.has(tok.v)) return j;
    if (tok.k === 'p' && OPEN[tok.v]) {
      j = close.get(j) + 1;
      if (tok.v === '{' && !isLet) {
        if (id(toks[j], 'else')) continue;
        return is(toks[j], ';') ? j + 1 : j;
      }
      continue;
    }
    if (is(tok, ';')) return j + 1;
    if (is(tok, ',') && !itemLike) return j + 1;
    j++;
  }
  return toks.length;
}

// `[pub[(..)]] mod name` at i: returns { name, semi, open } or null.
function modItem(toks, i, close) {
  let j = i;
  if (id(toks[j], 'pub')) {
    j++;
    if (is(toks[j], '(')) j = close.get(j) + 1;
  }
  if (!id(toks[j], 'mod') || !id(toks[j + 1])) return null;
  if (is(toks[j + 2], ';')) return { name: toks[j + 1].v, semi: true, at: j };
  if (is(toks[j + 2], '{')) return { name: toks[j + 1].v, semi: false, at: j, open: j + 2 };
  return null;
}

// Drop items that cannot compile outside tests and collect `mod` decls.
// Returns { toks, mods: [{ name, inline, paths, production }] }.
export function parseFile(src, file = '<input>') {
  const toks = lex(src);
  const { close } = groups(toks, file);
  const keep = [];
  const mods = [];
  const inline = [];
  const handled = new Set();
  const record = (i, attrs, production) => {
    const item = modItem(toks, i, close);
    if (!item || handled.has(item.at)) return;
    handled.add(item.at);
    const paths = attrs.flatMap(a => a.paths);
    if (item.semi) mods.push({ name: item.name, inline: inline.map(m => m.name), paths, production, line: toks[item.at].line });
    else {
      if (paths.length) throw new Error(`${file}:${toks[item.at].line}: #[path] on an inline module is not supported`);
      if (production) inline.push({ name: item.name, close: close.get(item.open) });
    }
  };
  let pending = [];
  for (let i = 0; i < toks.length;) {
    while (inline.length && inline.at(-1).close < i) inline.pop();
    const attr = attribute(toks, i, close);
    if (attr?.inner) {
      if (attr.cfg === false) {
        // `#![cfg(test)]` drops the rest of the enclosing module or file.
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
    if (attr) {
      const attrs = [attr];
      let j = attr.end;
      for (let next; (next = attribute(toks, j, close)) && !next.inner; j = next.end) attrs.push(next);
      if (and(attrs.map(a => a.cfg)) === false) {
        record(j, attrs, false);
        i = itemEnd(toks, j, close);
        continue;
      }
      keep.push(...toks.slice(i, j));
      pending = attrs;
      i = j;
      continue;
    }
    record(i, pending, true);
    pending = [];
    keep.push(toks[i++]);
  }
  for (const tok of keep) {
    if (tok.k === 'str' && /^UR\d{0,3}$/.test(tok.v)) throw new Error(`${file}:${tok.line}: partial code literal "${tok.v}"`);
  }
  for (let i = 0; i + 1 < keep.length; i++) {
    if (id(keep[i], 'include') && is(keep[i + 1], '!')) throw new Error(`${file}:${keep[i].line}: include! is not supported by the scan`);
  }
  return { toks: keep, mods };
}

// ---------- code sites ----------
// A literal variant path, or `if <cond> { A } else { B }` whose branches are
// literal variants (possibly nested). Returns a Set of dispositions or null.
function dispositionOf(toks, [start, end], label, close) {
  if (id(toks[start], 'if')) {
    const found = new Set();
    let j = start;
    for (;;) {
      if (!id(toks[j], 'if')) return null;
      let open = j + 1;
      while (open < end && !is(toks[open], '{')) open = toks[open].k === 'p' && OPEN[toks[open].v] ? close.get(open) + 1 : open + 1;
      if (open >= end) return null;
      const branch = dispositionOf(toks, [open + 1, close.get(open)], label, close);
      if (!branch) return null;
      branch.forEach(d => found.add(d));
      j = close.get(open) + 1;
      if (!id(toks[j], 'else')) return null;
      j++;
      if (is(toks[j], '{')) {
        const last = dispositionOf(toks, [j + 1, close.get(j)], label, close);
        if (!last || close.get(j) + 1 !== end) return null;
        last.forEach(d => found.add(d));
        return found;
      }
    }
  }
  const single = literalDisposition(toks, start, end, label);
  return single ? new Set([single]) : null;
}

function literalDisposition(toks, start, end, label) {
  const part = toks.slice(start, end);
  if (label) {
    if (part.length === 1 && part[0].k === 'str' && LABELS.has(part[0].v)) return part[0].v;
    return null;
  }
  const ids = part.filter(tok => tok.k === 'id');
  const puncts = part.filter(tok => tok.k !== 'id');
  if (!ids.length || puncts.some(tok => !is(tok, ':')) || puncts.length !== 2 * (ids.length - 1)) return null;
  for (let j = 0; j < part.length; j++) {
    if ((j % 3 === 0) !== (part[j].k === 'id')) return null;
  }
  const last = ids.at(-1).v;
  if (!DISPOSITIONS.has(last) || ids.slice(0, -1).some(tok => !PATH_PREFIXES.has(tok.v))) return null;
  return last.toLowerCase();
}

export function codeSites(toks, file = '<input>') {
  const { parent, close } = groups(toks, file);
  const sites = [];
  const fail = (i, why) => { throw new Error(`${file}:${toks[i].line}: ${toks[i].v}: ${why}`); };
  toks.forEach((tok, i) => {
    if (tok.k !== 'str' || !CODE.test(tok.v)) return;
    const prev = toks[i - 1];
    const next = toks[i + 1];
    // Comparisons and match patterns read codes.
    if (is(prev, '=') && (is(toks[i - 2], '=') || is(toks[i - 2], '!'))) return;
    if (is(next, '=') && (is(toks[i + 2], '=') || is(toks[i + 2], '>'))) return;
    if (is(next, '!') && is(toks[i + 2], '=')) return;
    if (is(next, '|') || is(prev, '|')) return;
    const open = parent[i];
    if (open === -1) fail(i, 'code outside any call');
    const end = close.get(open);
    const args = split(toks, open + 1, end, close);
    const argIndex = args.findIndex(([a, b]) => a <= i && i < b);
    const single = args[argIndex][1] - args[argIndex][0] === 1;
    if (is(toks[open], '(')) {
      const callee = toks[open - 1];
      if (id(callee) && READERS.has(callee.v)) return;
      let sig = null;
      let label = false;
      if (id(callee)) {
        sig = SIGNATURES[callee.v];
        if (!sig) fail(i, `unknown emitter ${callee.v}()`);
        const qualifier = is(toks[open - 2], ':') && is(toks[open - 3], ':') && id(toks[open - 4]) ? toks[open - 4].v : null;
        if (sig.qualifiers && !sig.qualifiers.includes(qualifier)) fail(i, `unknown emitter ${qualifier}::${callee.v}()`);
        label = 'label' in sig;
      } else {
        // A tuple pushed onto findings: (line, col, disposition, code, message, suggestion).
        const outer = parent[open];
        const pushCall = outer !== -1 && is(toks[outer], '(') && id(toks[outer - 1], 'push') && is(toks[outer - 2], '.') && id(toks[outer - 3], 'findings');
        if (!pushCall || args.length !== TUPLE.arity) fail(i, 'code in a tuple that is not a BuildFinding pushed onto findings');
        sig = TUPLE;
      }
      if (argIndex !== sig.code || !single) fail(i, 'code is not the code argument');
      const disposition = dispositionOf(toks, args[label ? sig.label : sig.disp], label, close);
      if (!disposition) fail(i, 'disposition is not a literal Disposition variant');
      for (const d of disposition) sites.push({ code: tok.v, line: tok.line, file, disposition: d });
      return;
    }
    if (is(toks[open], '{') && id(toks[open - 1]) && STRUCTS[toks[open - 1].v]) {
      const field = STRUCTS[toks[open - 1].v];
      const [a, b] = args[argIndex];
      if (!(id(toks[a], 'code') && is(toks[a + 1], ':') && a + 3 === b)) fail(i, 'code is not the `code:` field');
      const dispField = args.find(([x]) => id(toks[x], field));
      if (!dispField || !is(toks[dispField[0] + 1], ':')) fail(i, `struct literal without a literal ${field} field`);
      const disposition = dispositionOf(toks, [dispField[0] + 2, dispField[1]], false, close);
      if (!disposition) fail(i, 'disposition is not a literal Disposition variant');
      for (const d of disposition) sites.push({ code: tok.v, line: tok.line, file, disposition: d });
      return;
    }
    fail(i, 'code in an unknown construct');
  });
  return sites;
}

// ---------- module tree ----------
const walk = dir => fs.readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
  const full = path.join(dir, entry.name);
  return entry.isDirectory() ? walk(full) : [full];
});

export function scanRejectedCodes(srcDir) {
  srcDir = path.resolve(srcDir);
  const roots = ['lib.rs', 'main.rs'].map(name => path.join(srcDir, name)).filter(file => fs.existsSync(file));
  if (!roots.length) throw new Error(`${srcDir}: no lib.rs or main.rs`);
  const parsed = new Map();
  const parse = file => {
    if (!parsed.has(file)) parsed.set(file, parseFile(fs.readFileSync(file, 'utf8'), path.relative(srcDir, file)));
    return parsed.get(file);
  };
  // modRs: lib.rs, main.rs, mod.rs and #[path] targets own their directory.
  const targets = (file, modRs, decl) => {
    const rel = path.relative(srcDir, file);
    const base = path.join(modRs ? path.dirname(file) : path.join(path.dirname(file), path.basename(file, '.rs')), ...decl.inline);
    const pathBase = decl.inline.length ? base : path.dirname(file);
    const certain = decl.paths.filter(p => p.certain);
    if (certain.length > 1) throw new Error(`${rel}:${decl.line}: mod ${decl.name} has several #[path] attributes`);
    const out = [];
    const explicit = certain.length ? certain : decl.paths;
    for (const p of explicit) {
      const target = path.resolve(pathBase, p.path);
      if (!fs.existsSync(target)) {
        if (p.certain) throw new Error(`${rel}:${decl.line}: #[path = "${p.path}"] does not exist`);
        continue;
      }
      out.push({ file: target, modRs: true });
    }
    if (!certain.length) {
      const found = [path.join(base, decl.name + '.rs'), path.join(base, decl.name, 'mod.rs')].filter(f => fs.existsSync(f));
      if (found.length > 1) throw new Error(`${rel}:${decl.line}: both ${decl.name}.rs and ${decl.name}/mod.rs exist`);
      out.push(...found.map(f => ({ file: f, modRs: path.basename(f) === 'mod.rs' })));
    }
    if (!out.length) throw new Error(`${rel}:${decl.line}: cannot find the file for mod ${decl.name}`);
    return out;
  };
  const visit = (start, followTest) => {
    const seen = new Map();
    const queue = [...start];
    while (queue.length) {
      const { file, modRs } = queue.shift();
      if (seen.has(file)) continue;
      seen.set(file, modRs);
      for (const decl of parse(file).mods) {
        if (decl.production || followTest) queue.push(...targets(file, modRs, decl));
      }
    }
    return seen;
  };
  const production = visit(roots.map(file => ({ file, modRs: true })), false);
  const testStarts = [...production].flatMap(([file, modRs]) =>
    parse(file).mods.filter(decl => !decl.production).flatMap(decl => {
      try { return targets(file, modRs, decl); } catch { return []; }
    }));
  const testOnly = new Set([...visit(testStarts, true).keys()].filter(file => !production.has(file)));
  const orphans = walk(srcDir).filter(file => file.endsWith('.rs') && !production.has(file) && !testOnly.has(file));
  if (orphans.length) {
    throw new Error('Rust files outside the module tree; declare them or remove them:\n' +
      orphans.map(file => '  ' + path.relative(srcDir, file)).join('\n'));
  }
  const sites = [...production.keys()].flatMap(file => codeSites(parse(file).toks, path.relative(srcDir, file)));
  return {
    rejected: new Set(sites.filter(site => site.disposition === 'rejected').map(site => site.code)),
    sites,
    files: [...production.keys()].map(file => path.relative(srcDir, file)).sort(),
    excluded: [...testOnly].map(file => path.relative(srcDir, file)).sort(),
  };
}

// ---------- Playground table ----------
const here = path.dirname(fileURLToPath(import.meta.url));
export const SRC = path.resolve(here, '../../../src');
export const MESSAGES = path.resolve(here, '../messages.js');
export const PLAYGROUND = path.resolve(here, '../playground.js');

// CODE_MESSAGES as evaluated by the JavaScript engine, so commented or
// quoted entries never count.
export async function loadCodeMessages(file = MESSAGES) {
  const url = new URL('file://' + path.resolve(file));
  url.searchParams.set('v', String(fs.statSync(file).mtimeMs) + Math.random());
  const { CODE_MESSAGES } = await import(url.href);
  if (!CODE_MESSAGES || typeof CODE_MESSAGES !== 'object') throw new Error(`${file}: no CODE_MESSAGES export`);
  for (const [code, key] of Object.entries(CODE_MESSAGES)) {
    if (!CODE.test(code) || typeof key !== 'string') throw new Error(`${file}: bad CODE_MESSAGES entry ${code}`);
  }
  return CODE_MESSAGES;
}

// playground.js must use the exported table, not a copy of its own.
export function checkPlaygroundImport(source) {
  if (/\bCODE_MESSAGES\s*(=|:)/.test(source)) throw new Error('playground.js defines its own CODE_MESSAGES');
  const m = /^import \{[^}]*\bCODE_MESSAGES\b[^}]*\} from '\.\/messages\.js';$/m.exec(source);
  if (!m) throw new Error('playground.js does not import CODE_MESSAGES from messages.js');
  const before = source.slice(0, m.index);
  if (before.lastIndexOf('/*') > before.lastIndexOf('*/')) throw new Error('CODE_MESSAGES import is inside a comment');
}

export function unmappedCodes(rejected, codeMessages) {
  return [...rejected].filter(code => !Object.hasOwn(codeMessages, code)).sort();
}

// ---------- self-test ----------
async function selfTest() {
  const assert = (await import('node:assert/strict')).default;
  const os = await import('node:os');
  let checks = 0;
  const ok = (cond, message) => { assert.ok(cond, message); checks++; };
  const throws = (fn, pattern, message) => { assert.throws(fn, pattern, message); checks++; };
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'orca-unrattle-rejected-codes-'));
  let dirs = 0;
  const tree = files => {
    const dir = path.join(root, String(dirs++));
    for (const [rel, text] of Object.entries(files)) {
      fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      fs.writeFileSync(path.join(dir, rel), text);
    }
    return dir;
  };
  const codes = files => [...scanRejectedCodes(tree(files)).rejected].sort().join();
  const emit = (code, disp = 'Rejected') => `fn f() { out.push(finding(s, l, 0, ${disp}, "${code}", "m", None)); }\n`;
  try {
    // Real tree: all 34 rejected codes, UR4012/UR4013 after a test-only item.
    const real = scanRejectedCodes(SRC);
    const rejected = [...real.rejected].sort();
    ok(rejected.length === 34, `expected 34 rejected codes, found ${rejected.length}: ${rejected}`);
    ok(rejected.includes('UR4012') && rejected.includes('UR4013'), 'UR4012/UR4013 after #[cfg(test)] thread_local!');
    ok(!real.sites.some(site => site.file === 'convert.rs' && site.line >= 5454), 'convert.rs tests module was scanned');

    // Real table: removing any rejected code fails; so does commenting one out.
    const table = await loadCodeMessages();
    assert.deepEqual(unmappedCodes(real.rejected, table), [], 'real table is incomplete');
    for (const code of rejected) {
      const reduced = { ...table };
      delete reduced[code];
      ok(unmappedCodes(real.rejected, reduced).join() === code, `removing ${code} was not detected`);
    }
    const messages = fs.readFileSync(MESSAGES, 'utf8');
    for (const code of ['UR4012', 'UR4013']) {
      const entry = new RegExp(`\\b${code}: '\\w+',`);
      for (const [name, wrap] of [['block', m => `/* ${m} */`], ['string', m => `UR0000: "${m}",`]]) {
        assert.match(messages, entry);
        const copy = path.join(tree({}), 'messages.js');
        fs.mkdirSync(path.dirname(copy), { recursive: true });
        fs.writeFileSync(copy, messages.replace(entry, m => wrap(m)));
        ok(unmappedCodes(real.rejected, await loadCodeMessages(copy)).join() === code, `${name}-disabled ${code} still counted`);
      }
      const copy = path.join(tree({}), 'messages.js');
      fs.mkdirSync(path.dirname(copy), { recursive: true });
      fs.writeFileSync(copy, messages.replace(entry, m => `// ${m}\n`));
      ok(unmappedCodes(real.rejected, await loadCodeMessages(copy)).join() === code, `line-commented ${code} still counted`);
    }
    const playground = fs.readFileSync(PLAYGROUND, 'utf8');
    checkPlaygroundImport(playground);
    throws(() => checkPlaygroundImport(playground + '\nconst CODE_MESSAGES = { UR4012: "x" };\n'), /defines its own/);
    throws(() => checkPlaygroundImport(playground.replace(/^import \{ CODE_MESSAGES, /m, '/*\nimport { CODE_MESSAGES, ') + '*/'), /inside a comment|does not import/);

    // String escapes decode before matching.
    ok(codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, "UR92\\x30\\x30", "m", None)); }\n' }) === 'UR9200', '\\x escape');
    ok(codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, "UR92\\u{30}\\u{0030}", "m", None)); }\n' }) === 'UR9200', '\\u escape');
    ok(codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, "UR\\\n     9201", "m", None)); }\n' }) === 'UR9201', 'line continuation');
    ok(codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, r#"UR9202"#, "m", None)); }\n' }) === 'UR9202', 'raw string');
    throws(() => codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, "UR\\q9203", "m", None)); }\n' }), /unknown string escape/);
    throws(() => codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, concat!("UR92", "04"), "m", None)); }\n' }), /partial code literal/);

    // Disposition comes only from a known emitter's disposition argument.
    throws(() => codes({ 'lib.rs': 'fn f(d: Disposition) { helper(d, "UR9210", "lowered"); }\n' }), /unknown emitter helper/);
    throws(() => codes({ 'lib.rs': 'fn f(d: Disposition) { out.push(finding(s, l, 0, d, "UR9211", "lowered", None)); }\n' }), /not a literal Disposition/);
    ok(codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, if x { Retained } else if y { Lowered } else { Disposition::Rejected }, "UR9212", "m", None)); }\n' }) === 'UR9212', 'if/else literal branches');
    ok(codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, if x { Retained } else { Lowered }, "UR9218", "m", None)); }\n' }) === '', 'advisory-only if/else');
    throws(() => codes({ 'lib.rs': 'fn f(d: Disposition) { out.push(finding(s, l, 0, if x { d } else { Lowered }, "UR9219", "m", None)); }\n' }), /not a literal Disposition/);
    throws(() => codes({ 'lib.rs': 'fn f() { let code = "UR9213"; }\n' }), /unknown construct/);
    throws(() => codes({ 'lib.rs': 'fn f() { out.push(finding(s, l, 0, Rejected, "m", "UR9214", None)); }\n' }), /not the code argument/);
    throws(() => codes({ 'lib.rs': 'fn f() { Entry::located(f, None, None, None, label, "UR9215", m, None); }\n' }), /not a literal Disposition/);
    throws(() => codes({ 'lib.rs': 'fn f() { Other::at_line(a, b, 1, None, Rejected, "UR9216", m, None); }\n' }), /unknown emitter Other::at_line/);
    throws(() => codes({ 'lib.rs': 'fn f() { v.push(Finding { disposition, code: "UR9217", message }); }\n' }), /literal disposition field/);
    ok(codes({ 'lib.rs': [
      'fn f() {',
      '  out.push(finding(s, l, 0, Lowered, "UR9220", "rejected", None));',
      '  out.push(finding(s, l, 0, convert::Disposition::Rejected, "UR9221", "lowered", Some("retained".into())));',
      '  push_finding(&mut fs, 1, None, Disposition::Retained, "UR9222", m, None);',
      '  Entry::located(f, None, None, None, "rejected", "UR9223", "lowered", None);',
      '  Self::located(f, None, None, None, "lowered", "UR9224", "rejected", None);',
      '  analysis.findings.push((1, None, Disposition::Rejected, "UR9225", m, s));',
      '  v.push(Finding { line: 1, disposition: Disposition::Rejected, code: "UR9226", message: m });',
      '  convert::Finding::at_line(None, None, 1, None, Disposition::Rejected, "UR9227", m, None);',
      '  if f.code == "UR9228" || "UR9229" != c { }',
      '  remove_rejected_attribute_notes(&mut fs, "UR9230");',
      '  match c { "UR9231" | "UR9232" => {} _ => {} }',
      '}',
    ].join('\n') }) === 'UR9221,UR9223,UR9225,UR9226,UR9227', 'emitter argument positions');

    // cfg evaluation with test = false.
    const cfgCase = attr => codes({ 'lib.rs': `${attr}\n${emit('UR9240')}${emit('UR9241').replace('fn f', 'fn g')}` });
    for (const attr of ['#[cfg(test)]', '#[cfg(test,)]', '#[cfg(all(test, unix))]', '#[cfg(all(unix, all(test, unix)))]',
      '#[cfg(not(not(test)))]', '#[cfg(any(test, all(test, windows)))]', '#[cfg_attr(not(test), cfg(test))]',
      '#[cfg_attr(all(), cfg(all(test)))]', '#[cfg_attr(not(test), cfg_attr(not(test), cfg(test)), cfg(unix))]',
      '#[cfg(unix)]\n#[cfg_attr(not(test), cfg(test),)]']) {
      ok(cfgCase(attr) === 'UR9241', `${attr} should be test-only`);
    }
    for (const attr of ['#[cfg(not(test))]', '#[cfg(any(test, unix))]', '#[cfg(unix)]', '#[cfg(feature = "x")]',
      '#[cfg_attr(test, cfg(unix))]', '#[cfg_attr(unix, cfg(test))]', '#[cfg(not(all(test, unix)))]', '#[cfg(all())]',
      '#[cfg_attr(not(test), cfg_attr(unix, cfg(test)), cfg(unix))]']) {
      ok(cfgCase(attr) === 'UR9240,UR9241', `${attr} may compile outside tests`);
    }
    throws(() => cfgCase('#[cfg(not(unix, windows))]'), /not\(\) takes one/);

    // Structure-looking text in literals and comments, test-only statements.
    ok(codes({ 'lib.rs': [
      '#[cfg(test)]',
      'std::thread_local! { static X: u8 = 0; }',
      'const NOTE: &str = "#[cfg(test)] mod t { }";',
      '// #[cfg(test)] fn hidden() {',
      '/* nested /* } */ { */',
      'const RAW: &str = r#"}"#; const C: char = \'}\'; const D: char = \'{\';',
      'fn life<\'a>(x: &\'a str) -> &\'a str { x }',
      'fn prod() {',
      '    #[cfg(test)]',
      '    let before = snapshot();',
      '    #[cfg(test)]',
      '    assert_eq!(x, { y });',
      '    out.push(finding(s, l, 0, Rejected, "UR9250", "m", None));',
      '    #[cfg(test)]',
      '    out.push(finding(s, l, 0, Rejected, "UR9251", "m", None));',
      '}',
      '#[cfg(test)]',
      'mod tests { fn t() { out.push(finding(s, l, 0, Rejected, "UR9252", "m", None)); } }',
      emit('UR9253').replace('fn f', 'fn tail'),
    ].join('\n') }) === 'UR9250,UR9253', 'test-only items and literals');

    // Module tree: nested dirs, inline modules, #[path] of any extension.
    const nested = {
      'lib.rs': 'pub mod deep;\nmod inline { pub mod leaf; }\n#[cfg(not(test))]\n#[path = "same.rs"]\nmod prod_same;\n#[cfg(test)]\n#[path = "same.rs"]\nmod test_same;\n#[path = "gen/extra.in"]\nmod extra;\n#[cfg_attr(unix, path = "alt.in")]\nmod maybe;\n#[cfg(test)]\nmod tests;\n' + emit('UR9260'),
      'deep/mod.rs': 'pub mod inner;\n',
      'deep/inner.rs': 'mod leaf;\n' + emit('UR9261'),
      'deep/inner/leaf.rs': emit('UR9262'),
      'inline/leaf.rs': emit('UR9263'),
      'same.rs': emit('UR9264'),
      'gen/extra.in': 'mod sub;\n' + emit('UR9265'),
      'gen/sub.rs': emit('UR9266'),
      'alt.in': emit('UR9267'),
      'maybe.rs': emit('UR9268'),
      'tests.rs': 'mod helpers;\n' + emit('UR9901'),
      'tests/helpers.rs': emit('UR9902'),
    };
    const nestedDir = tree(nested);
    const scan = scanRejectedCodes(nestedDir);
    ok([...scan.rejected].sort().join() === 'UR9260,UR9261,UR9262,UR9263,UR9264,UR9265,UR9266,UR9267,UR9268', `module tree found ${[...scan.rejected].sort()}`);
    ok(scan.excluded.join() === 'tests.rs,tests/helpers.rs', `excluded ${scan.excluded}`);
    for (const code of [...scan.rejected]) {
      const reduced = Object.fromEntries([...scan.rejected].map(c => [c, 'x']));
      delete reduced[code];
      ok(unmappedCodes(scan.rejected, reduced).join() === code, `nested ${code} removal not detected`);
    }
    ok(codes({ 'lib.rs': '#[cfg(test)]\n#[path = "same.rs"]\nmod a;\n#[cfg(not(test))]\n#[path = "same.rs"]\nmod b;\n', 'same.rs': emit('UR9270') }) === 'UR9270', 'test path first, production path second');
    ok(codes({ 'main.rs': 'mod a;\n', 'lib.rs': '', 'a.rs': '#![cfg(test)]\n' + emit('UR9271') }) === '', '#![cfg(test)] file body');
    throws(() => codes({ 'lib.rs': '', 'stray.rs': emit('UR9272') }), /outside the module tree/);
    throws(() => codes({ 'lib.rs': 'mod gone;\n' }), /cannot find the file for mod gone/);
    throws(() => codes({ 'lib.rs': '#[path = "nope.in"]\nmod gone;\n' }), /does not exist/);
    throws(() => codes({ 'lib.rs': 'include!("x.rs");\n' }), /include! is not supported/);
    throws(() => codes({ 'lib.rs': 'mod m { fn f(d: Disposition) { out.push(finding(s, l, 0, d, "UR9273", "m", None)); } }\n' }), /not a literal Disposition/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
  ok(!fs.existsSync(root), 'temporary directory left behind');
  const real = scanRejectedCodes(SRC);
  console.log(`rejected-codes self-test: ${checks} checks passed; ${real.rejected.size} rejected codes in ${real.files.length} files`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes('--self-test')) await selfTest();
  else {
    const { rejected, files } = scanRejectedCodes(SRC);
    console.log(`${rejected.size} rejected codes in ${files.length} files: ${[...rejected].sort().join(' ')}`);
  }
}
