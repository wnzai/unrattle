// Find every fix suggestion the converter can attach to a diagnostic.
//   node site/playground/tests/suggestion-templates.mjs   # list templates
// messages-sanity.mjs requires a SUGGESTIONS entry in messages.js for each
// template, so the Playground can show the fix in every interface language.
//
// Templates use {0}, {1}, ... for format! arguments in order. The scan reads
// the suggestion argument of each known emitter: a string literal, a
// format! call, or a local binding (`let x = ...`, a tuple pattern, or a
// `for (..) in table` pattern). Anything else fails the scan.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { SRC, groups, parseFile, split } from './rejected-codes.mjs';

const CODE = /^UR\d{4}$/;
// Argument position of the suggestion for each emitter.
const SUGGESTION_ARG = { finding: 6, finding_owned: 6, push_finding: 6, at_line: 7, located: 7, located_owned: 7 };
const CONVERSIONS = new Set(['into', 'clone', 'to_owned', 'to_string']);
const is = (tok, v) => tok?.k === 'p' && tok.v === v;
const id = (tok, v) => tok?.k === 'id' && (v === undefined || tok.v === v);

// Rust format string -> template with numbered placeholders.
export function formatTemplate(fmt) {
  let out = '';
  let n = 0;
  for (let i = 0; i < fmt.length; i++) {
    const c = fmt[i];
    if (c === '{' && fmt[i + 1] === '{') { out += '{'; i++; continue; }
    if (c === '}' && fmt[i + 1] === '}') { out += '}'; i++; continue; }
    if (c === '{') {
      const end = fmt.indexOf('}', i);
      if (end === -1) throw new Error(`bad format string: ${fmt}`);
      out += `{${n++}}`;
      i = end;
      continue;
    }
    if (c === '}') throw new Error(`bad format string: ${fmt}`);
    out += c;
  }
  return out;
}

function scanFile(toks, file) {
  const { parent, close } = groups(toks, file);
  const fail = (i, why) => { throw new Error(`${file}:${toks[i].line}: ${why}`); };
  const found = [];

  // Values an expression can evaluate to: string literals and format! calls
  // outside conditions and call arguments.
  const values = (start, end, at) => {
    const out = [];
    for (let j = start; j < end; j++) {
      const tok = toks[j];
      if (id(tok, 'format') && is(toks[j + 1], '!') && is(toks[j + 2], '(')) {
        const first = toks[j + 3];
        if (first?.k !== 'str') fail(j, 'format! without a literal format string');
        out.push(formatTemplate(first.v));
        j = close.get(j + 2);
        continue;
      }
      if (tok.k === 'p' && tok.v === '(' && (id(toks[j - 1]) || is(toks[j - 1], '!'))) { j = close.get(j); continue; }
      if (tok.k === 'str') {
        // Comparisons and match patterns read strings; they are not values.
        const prev = toks[j - 1];
        const next = toks[j + 1];
        const cmp = (is(prev, '=') && (is(toks[j - 2], '=') || is(toks[j - 2], '!')))
          || (is(next, '=') && (is(toks[j + 2], '=') || is(toks[j + 2], '>')))
          || (is(next, '!') && is(toks[j + 2], '=')) || is(next, '|') || is(prev, '|');
        if (cmp) continue;
        if (/\{\d+\}/.test(tok.v)) fail(j, 'literal suggestion text looks like a {n} placeholder');
        out.push(tok.v);
      }
    }
    if (!out.length) fail(at, 'suggestion has no literal text');
    return out;
  };
  // Element k of every arity-n tuple expression in [start, end).
  const tupleValues = (start, end, arity, k, at) => {
    const out = [];
    for (let j = start; j < end; j++) {
      if (!is(toks[j], '(') || id(toks[j - 1]) || is(toks[j - 1], '!')) continue;
      const parts = split(toks, j + 1, close.get(j), close);
      if (parts.length === arity) out.push(...values(...parts[k], at));
    }
    if (!out.length) fail(at, `no ${arity}-tuples in the binding`);
    return out;
  };
  // Nearest earlier binding of `name`: returns its templates.
  const binding = (name, at) => {
    for (let j = at - 1; j >= 0; j--) {
      const isLet = id(toks[j], 'let');
      const isFor = id(toks[j], 'for');
      if (!isLet && !isFor) continue;
      let p = j + 1;
      if (id(toks[p], 'mut')) p++;
      let arity = 0;
      let k = -1;
      let after;
      if (id(toks[p], name)) { after = p + 1; }
      else if (is(toks[p], '(')) {
        const parts = split(toks, p + 1, close.get(p), close);
        k = parts.findIndex(([a, b]) => b - a === 1 && id(toks[a], name) || b - a === 2 && id(toks[a], 'mut') && id(toks[a + 1], name));
        if (k === -1) continue;
        arity = parts.length;
        after = close.get(p) + 1;
      } else continue;
      if (isFor) {
        if (!id(toks[after], 'in') || !id(toks[after + 1])) fail(j, `for loop over ${name} without a named table`);
        const table = tableRange(toks[after + 1].v, j);
        return k === -1 ? values(...table, at) : tupleValues(...table, arity, k, at);
      }
      // Skip a type annotation up to the `=` at this depth.
      let eq = after;
      while (eq < toks.length && !(is(toks[eq], '=') && !is(toks[eq + 1], '='))) {
        if (toks[eq].k === 'p' && '([{'.includes(toks[eq].v)) eq = close.get(eq);
        eq++;
      }
      const end = initEnd(eq + 1);
      return k === -1 ? values(eq + 1, end, at) : tupleValues(eq + 1, end, arity, k, at);
    }
    fail(at, `cannot find the binding of ${name}`);
  };
  const initEnd = start => {
    let j = start;
    while (j < toks.length && !is(toks[j], ';')) {
      if (toks[j].k === 'p' && '([{'.includes(toks[j].v)) j = close.get(j);
      j++;
    }
    return j;
  };
  const tableRange = (name, at) => {
    for (let j = at - 1; j >= 0; j--) {
      if (!id(toks[j], 'let') || !(id(toks[j + 1], name) || id(toks[j + 1], 'mut') && id(toks[j + 2], name))) continue;
      let eq = j + 2;
      while (!(is(toks[eq], '=') && !is(toks[eq + 1], '='))) {
        if (toks[eq].k === 'p' && '([{'.includes(toks[eq].v)) eq = close.get(eq);
        eq++;
      }
      return [eq + 1, initEnd(eq + 1)];
    }
    fail(at, `cannot find table ${name}`);
  };
  const resolve = (start, end) => {
    let b = end;
    while (b > start && is(toks[b - 1], ',')) b--;
    while (b - start >= 4 && is(toks[b - 1], ')') && is(toks[b - 2], '(') && id(toks[b - 3]) && CONVERSIONS.has(toks[b - 3].v) && is(toks[b - 4], '.')) b -= 4;
    if (id(toks[start], 'None') && b - start === 1) return [];
    if (id(toks[start], 'Some') && is(toks[start + 1], '(') && close.get(start + 1) === b - 1) return resolve(start + 2, b - 1);
    if (id(toks[start], 'Some')) fail(start, 'Some(..) with trailing tokens');
    if (b - start === 1 && toks[start].k === 'str') return values(start, b, start);
    if (id(toks[start], 'format') && is(toks[start + 1], '!') && close.get(start + 2) === b - 1) return values(start, b, start);
    if (b - start === 1 && id(toks[start])) return binding(toks[start].v, start);
    fail(start, 'suggestion is not a literal, format!, or local binding');
  };

  toks.forEach((tok, i) => {
    if (tok.k !== 'str' || !CODE.test(tok.v)) return;
    const open = parent[i];
    if (open === -1 || !is(toks[open], '(')) return;
    const callee = toks[open - 1];
    const args = split(toks, open + 1, close.get(open), close);
    let at;
    if (id(callee) && callee.v in SUGGESTION_ARG) at = SUGGESTION_ARG[callee.v];
    else if (!id(callee) && args.length === 6) at = 5;
    else return;
    const argIndex = args.findIndex(([a, b]) => a <= i && i < b);
    if (argIndex !== at - 2 || args.length <= at) return;
    for (const template of resolve(...args[at])) found.push({ code: tok.v, template, file, line: tok.line });
  });
  return found;
}

export function scanSuggestionTemplates(srcDir = SRC) {
  const out = [];
  for (const name of fs.readdirSync(srcDir).filter(f => f.endsWith('.rs')).sort()) {
    const { toks } = parseFile(fs.readFileSync(path.join(srcDir, name), 'utf8'), name);
    out.push(...scanFile(toks, name));
  }
  return out;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const sites = scanSuggestionTemplates();
  const unique = new Map();
  for (const s of sites) unique.set(s.template, [...(unique.get(s.template) ?? []), s.code]);
  for (const [template, codes] of unique) console.log(`${[...new Set(codes)].join(',')}\t${template}`);
  console.log(`${unique.size} suggestion templates at ${sites.length} sites`);
}
