use proc_macro2::Span;
use rustc_lexer::TokenKind;
use std::ops::Range;
use syn::visit::{self, Visit};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Strict,
    Checked,
    Audit,
}

pub struct Finding {
    pub(crate) output_line: Option<usize>,
    pub line: usize,
    pub col: Option<usize>,
    pub snippet: Option<String>,
    pub disposition: Disposition,
    pub message: String,
    pub suggestion: Option<String>,
}

impl Finding {
    pub(crate) fn at_line(
        source: Option<&str>,
        lines: Option<&LineIndex>,
        line: usize,
        col: Option<usize>,
        disposition: Disposition,
        message: impl Into<String>,
        suggestion: impl Into<Option<String>>,
    ) -> Self {
        let resolved_col = col.or_else(|| {
            source
                .zip(lines)
                .and_then(|(s, idx)| idx.first_non_ws_col(s, line))
        });
        let snippet = source
            .zip(lines)
            .and_then(|(s, idx)| idx.snippet_at(s, line));
        Self {
            output_line: None,
            line,
            col: resolved_col,
            snippet,
            disposition,
            message: message.into(),
            suggestion: suggestion.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Disposition {
    Retained,
    Lowered,
    Rejected,
}

impl Disposition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Retained => "retained",
            Self::Lowered => "lowered",
            Self::Rejected => "rejected",
        }
    }
}

use Disposition::{Lowered, Rejected, Retained};

/// Collect facts from the masked source so diagnostics keep original line numbers.
#[derive(Default)]
pub(crate) struct TraitUses {
    pub definitions: Vec<String>,
    pub objects: Vec<(usize, usize, String)>,
    pub send_bound: bool,
    pub async_send_issues: Vec<AsyncSendIssue>,
}

pub(crate) struct AsyncSendIssue {
    pub await_line: usize,
    pub await_col: usize,
    pub name: String,
    pub assign_line: usize,
    pub non_send_type: &'static str,
}

struct Functions<'a>(Vec<&'a syn::ItemFn>, TraitUses);
impl<'a> Visit<'a> for Functions<'a> {
    fn visit_item_fn(&mut self, function: &'a syn::ItemFn) {
        self.0.push(function);
        visit::visit_item_fn(self, function);
    }

    fn visit_item_trait(&mut self, item: &'a syn::ItemTrait) {
        if item.items.iter().any(|member| {
            let syn::TraitItem::Fn(method) = member else {
                return false;
            };
            if method.sig.asyncness.is_none() { return false; }
            // A method excluded from the vtable cannot break dyn compatibility.
            let self_sized = method.sig.generics.where_clause.iter()
                .flat_map(|clause| &clause.predicates)
                .any(|predicate| {
                    let syn::WherePredicate::Type(ty) = predicate else {
                        return false;
                    };
                    matches!(&ty.bounded_ty, syn::Type::Path(p) if p.path.is_ident("Self"))
                        && ty.bounds.iter().any(|bound| {
                            matches!(bound, syn::TypeParamBound::Trait(t) if t.path.is_ident("Sized"))
                        })
                });
            !self_sized
        }) {
            self.1.definitions.push(item.ident.to_string());
        }
        visit::visit_item_trait(self, item);
    }

    fn visit_type_trait_object(&mut self, object: &'a syn::TypeTraitObject) {
        if let Some(ref token) = object.dyn_token {
            for bound in &object.bounds {
                if let syn::TypeParamBound::Trait(t) = bound {
                    let start = token.span.start();
                    self.1.objects.push((
                        start.line,
                        start.column + 1,
                        t.path.segments.last().unwrap().ident.to_string(),
                    ));
                }
            }
        }
        visit::visit_type_trait_object(self, object);
    }
}

#[derive(Clone, Debug)]
pub(crate) enum DirStep {
    InlineMod(String),
    InlinePath(String),
}

#[derive(Clone, Debug)]
pub(crate) enum ModuleRef {
    Standard {
        line: usize,
        col: usize,
        steps: Vec<DirStep>,
        name: String,
        display_path: Vec<String>,
    },
    ExplicitPath {
        line: usize,
        col: usize,
        attr_line: usize,
        attr_col: usize,
        steps: Vec<DirStep>,
        raw_path: String,
        display_path: Vec<String>,
    },
    ConditionalPaths {
        line: usize,
        col: usize,
        steps: Vec<DirStep>,
        raw_paths: Vec<(usize, usize, String)>,
        name: String,
        display_path: Vec<String>,
        cfg_gated: bool,
    },
    InlinePathDir {
        line: usize,
        col: usize,
        steps: Vec<DirStep>,
        raw_path: String,
    },
}

pub struct Conversion {
    pub(crate) traits: TraitUses,
    pub rust: String,
    /// One-based output lines indexed by zero-based source line. Empty for identity.
    pub(crate) output_lines: Vec<usize>,
    pub main: bool,
    pub findings: Vec<Finding>,
    /// Out-of-line `mod name;` declarations: line and module path below this file.
    pub modules: Vec<(usize, Vec<String>)>,
    pub(crate) module_refs: Vec<ModuleRef>,
}

struct Token<'a> {
    text: &'a str,
    range: Range<usize>,
}

struct Clause<'a> {
    kind: &'a str,
    qualifier: &'a str,
    proposition: &'a str,
    range: Range<usize>,
}

impl Clause<'_> {
    fn name(&self) -> String {
        if self.qualifier.starts_with('*') || self.qualifier.is_empty() {
            format!("{}{}", self.kind, self.qualifier)
        } else {
            format!("{} {}", self.kind, self.qualifier)
        }
    }
}

fn tokens(source: &str) -> Vec<Token<'_>> {
    let mut offset = 0;
    if let Some(rest) = source.strip_prefix("#!") {
        let first = rustc_lexer::tokenize(rest).find(|token| !trivia(token.kind));
        if first.is_none_or(|token| token.kind != TokenKind::OpenBracket) {
            offset = source.find('\n').unwrap_or(source.len());
        }
    }
    let mut tokens = Vec::with_capacity((source.len() / 4).max(16));
    while offset < source.len() {
        let rest = &source[offset..];
        // rustc_lexer 0.1 predates raw C strings. Their interior uses the
        // same delimiter rules as Rust raw strings.
        let c_prefix = usize::from(rest.starts_with("cr\"") || rest.starts_with("cr#"));
        let token = rustc_lexer::first_token(&rest[c_prefix..]);
        let range = offset..offset + token.len + c_prefix;
        offset = range.end;
        if !trivia(token.kind) {
            tokens.push(Token {
                text: &source[range.clone()],
                range,
            });
        }
    }
    tokens
}

fn trivia(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Whitespace | TokenKind::LineComment | TokenKind::BlockComment { .. }
    )
}

fn follows_contract_signature(source: &str, preceding: &[Token<'_>], end: usize) -> bool {
    preceding
        .iter()
        .rev()
        .take_while(|token| token.text != ";")
        .any(|token| {
            let prefix = &source[token.range.start..end];
            match token.text {
                "fn" => syn::parse_str::<syn::Signature>(prefix).is_ok(),
                "|" => syn::parse_str::<syn::ExprClosure>(&format!("{prefix} {{}}"))
                    .is_ok_and(|closure| matches!(closure.output, syn::ReturnType::Type(..))),
                _ => false,
            }
        })
}

fn find_close(tokens: &[Token<'_>], start: usize, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        if token.text == open {
            depth += 1;
        } else if token.text == close {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// Precomputed byte offsets of each line start, enabling O(log L) line/column
/// lookups and O(1) source-line snippet extraction for diagnostics.
pub(crate) struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub(crate) fn new(source: &str) -> Self {
        let mut starts = Vec::with_capacity((source.len() / 32).max(8));
        starts.push(0);
        for (i, &b) in source.as_bytes().iter().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        Self { starts }
    }

    pub(crate) fn line_at(&self, offset: usize) -> usize {
        self.starts.partition_point(|&start| start <= offset).max(1)
    }

    pub(crate) fn line_col_at(&self, source: &str, offset: usize) -> (usize, usize) {
        let line = self.line_at(offset);
        let line_start = self.starts[line - 1];
        let clamped = offset.min(source.len());
        let prefix = if source.is_char_boundary(clamped) && clamped >= line_start {
            &source[line_start..clamped]
        } else {
            ""
        };
        let col = prefix.chars().count() + 1;
        (line, col)
    }

    pub(crate) fn first_non_ws_col(&self, source: &str, line: usize) -> Option<usize> {
        let start = *self.starts.get(line.checked_sub(1)?)?;
        let end = self
            .starts
            .get(line)
            .copied()
            .unwrap_or(source.len())
            .min(source.len());
        let raw = source.get(start..end)?.trim_end_matches(['\r', '\n']);
        let lead = raw.chars().take_while(|c| c.is_whitespace()).count();
        Some(lead + 1)
    }

    pub(crate) fn snippet_at(&self, source: &str, line: usize) -> Option<String> {
        let start = *self.starts.get(line.checked_sub(1)?)?;
        let end = self
            .starts
            .get(line)
            .copied()
            .unwrap_or(source.len())
            .min(source.len());
        let raw = source.get(start..end)?.trim_end_matches(['\r', '\n']);
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        const MAX_CHARS: usize = 120;
        let mut chars = trimmed.chars();
        let taken: String = chars.by_ref().take(MAX_CHARS).collect();
        if chars.next().is_some() {
            Some(format!("{taken}…"))
        } else {
            Some(taken)
        }
    }
}

fn finding(
    source: &str,
    lines: &LineIndex,
    offset: usize,
    disposition: Disposition,
    message: impl Into<String>,
    suggestion: impl Into<Option<String>>,
) -> Finding {
    let (line, col) = lines.line_col_at(source, offset);
    Finding {
        output_line: None,
        line,
        col: Some(col),
        snippet: lines.snippet_at(source, line),
        disposition,
        message: message.into(),
        suggestion: suggestion.into(),
    }
}

fn line_at(source: &str, offset: usize) -> usize {
    1 + source.as_bytes()[..offset.min(source.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

fn mask_lazy(masked: &mut Option<Vec<u8>>, source: &str, range: Range<usize>) {
    let bytes = masked.get_or_insert_with(|| source.as_bytes().to_vec());
    for byte in &mut bytes[range] {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}

fn edit(
    source: &str,
    changes: &mut [(Range<usize>, String)],
    output_lines: &mut Vec<usize>,
) -> String {
    if changes.is_empty() {
        return source.to_owned();
    }
    changes.sort_by_key(|(range, _)| range.start);
    // Anchor each line at its first token. Insertions at that position precede
    // the token, while a multiline replacement maps its covered lines to its start.
    if changes.iter().any(|(range, replacement)| {
        replacement.contains('\n') || source[range.clone()].contains('\n')
    }) {
        let index = LineIndex::new(source);
        let mut mapped = Vec::with_capacity(index.starts.len());
        let mut offset = 0;
        let mut shift = 0;
        let mut edits = changes.iter().peekable();
        for (line, text) in source.split('\n').enumerate() {
            let anchor = offset + text.len() - text.trim_start().len();
            while let Some((range, replacement)) = edits.peek() {
                if range.end > anchor {
                    break;
                }
                shift += replacement.matches('\n').count() as isize
                    - source[range.clone()].matches('\n').count() as isize;
                edits.next();
            }
            let original = edits
                .peek()
                .filter(|(range, _)| range.start < anchor)
                .map_or(line + 1, |(range, _)| index.line_at(range.start));
            mapped.push(original.saturating_add_signed(shift));
            offset += text.len() + 1;
        }
        if output_lines.is_empty() {
            *output_lines = mapped;
        } else {
            for line in output_lines {
                *line = mapped[*line - 1];
            }
        }
    }
    let extra: isize = changes
        .iter()
        .map(|(r, s)| s.len() as isize - (r.end - r.start) as isize)
        .sum();
    let cap = (source.len() as isize + extra).max(0) as usize;
    let mut output = String::with_capacity(cap);
    let mut cursor = 0;
    for (range, replacement) in changes {
        output.push_str(&source[cursor..range.start]);
        output.push_str(replacement);
        cursor = range.end;
    }
    output.push_str(&source[cursor..]);
    output
}

const RATTLE_ATTRIBUTES: &[&str] = &[
    "total",
    "partial",
    "never_panics",
    "unconfined",
    "confined",
    "verify",
    "trusted",
    "proof",
    "ghost",
    "const_eval",
    "targets",
];

pub fn convert(source: &str, is_rt: bool, entry: bool, mode: Mode) -> Conversion {
    convert_with_dialect(source, is_rt, entry, mode, false)
}

/// Returns true if a `.rt` crate root explicitly starts with `#![dialect(Rust)]`.
/// Streams only the leading inner attributes without lexing the rest of the file.
pub(crate) fn has_rust_dialect(source: &str) -> bool {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut offset = 0;
    if let Some(rest) = source.strip_prefix("#!") {
        let first = rustc_lexer::tokenize(rest).find(|token| !trivia(token.kind));
        if first.is_none_or(|token| token.kind != TokenKind::OpenBracket) {
            offset = source.find('\n').unwrap_or(source.len());
        }
    }
    let next_tok = |off: &mut usize| -> Option<&str> {
        while *off < source.len() {
            let rest = &source[*off..];
            let c_prefix = usize::from(rest.starts_with("cr\"") || rest.starts_with("cr#"));
            let tok = rustc_lexer::first_token(&rest[c_prefix..]);
            let end = *off + tok.len + c_prefix;
            let text = &source[*off..end];
            *off = end;
            if !trivia(tok.kind) {
                return Some(text);
            }
        }
        None
    };
    while let Some(first) = next_tok(&mut offset) {
        if first != "#" {
            break;
        }
        if next_tok(&mut offset) != Some("!") || next_tok(&mut offset) != Some("[") {
            break;
        }
        let mut depth = 1usize;
        let mut names = Vec::new();
        while let Some(tok) = next_tok(&mut offset) {
            match tok {
                "[" => {
                    depth += 1;
                    names.push(tok);
                }
                "]" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    names.push(tok);
                }
                _ => names.push(tok),
            }
        }
        if depth != 0 {
            break;
        }
        if names == ["dialect", "(", "Rust", ")"] {
            return true;
        }
    }
    false
}

pub(crate) fn convert_with_dialect(
    source: &str,
    is_rt: bool,
    entry: bool,
    mode: Mode,
    inherited_dialect: bool,
) -> Conversion {
    // Match the BOM handling in syn without invalidating its byte ranges.
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let lines = LineIndex::new(source);
    let tokens = tokens(source);
    let token_at = |i: usize| tokens.get(i).map(|t| t.text);
    let mut findings = Vec::new();
    let mut clauses = Vec::new();
    let mut changes = Vec::new();
    let mut path_attrs: Vec<(usize, String)> = Vec::new();
    let mut pin_ref_lines = std::collections::BTreeSet::new();
    let mut masked: Option<Vec<u8>> = None;
    let mut leading = true;
    let mut dialect = false;
    let mut saw_async = false;
    let mut saw_send_or_spawn = false;
    let mut has_structural_edits = false;
    let mut i = 0;
    while i < tokens.len() {
        let token = &tokens[i];
        let inner = token_at(i + 1) == Some("!");
        let bracket = i + if inner { 2 } else { 1 };
        if token.text == "#"
            && token_at(bracket) == Some("[")
            && let Some(end) = find_close(&tokens, bracket, "[", "]")
        {
            let names: Vec<_> = tokens[bracket + 1..end].iter().map(|t| t.text).collect();
            let start = token.range.start;
            let range = start..tokens[end].range.end;
            let attribute = &source[range.clone()];
            if names.first() == Some(&"dialect") {
                if is_rt && inner && leading && !dialect && names == ["dialect", "(", "Rust", ")"] {
                    dialect = true;
                    mask_lazy(&mut masked, source, range.clone());
                    changes.push((
                        range,
                        "/* UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml. */"
                            .into(),
                    ));
                    findings.push(finding(
                        source,
                        &lines,
                        start,
                        Lowered,
                        "#![dialect(Rust)] removed; edition is set in Cargo.toml.",
                        Some("Run `cargo check --offline && cargo test --offline` to verify edition 2024 compilation.".into()),
                    ));
                } else {
                    findings.push(finding(
                        source,
                        &lines,
                        start,
                        Rejected,
                        format!(
                            "Unsupported dialect attribute or placement: {attribute:?}. Only a leading #![dialect(Rust)] in .rt is supported."
                        ),
                        Some("Move `#![dialect(Rust)]` to line 1 of the `.rt` file before any items or outer attributes.".into()),
                    ));
                }
            } else if names.first().is_some_and(|name| {
                RATTLE_ATTRIBUTES.contains(name) || (is_rt && *name == "derive_where")
            }) {
                findings.push(finding(
                    source,
                    &lines,
                    start,
                    Rejected,
                    format!(
                        "Unsupported Rattle attribute {attribute:?}; Rust cannot enforce its verification obligations."
                    ),
                    Some(format!(
                        "Remove `{attribute}` and cover its guarantees with `#[test]` unit/property tests or an external verifier (e.g. Kani)."
                    )),
                ));
            } else if matches!(names.first(), Some(&("derive" | "derive_where")))
                && names.contains(&"Drop")
            {
                findings.push(finding(
                    source,
                    &lines,
                    start,
                    Rejected,
                    format!(
                        "Rattle's Drop derive {attribute:?} requires manual migration; Rust cannot derive Drop."
                    ),
                    Some("Remove `Drop` from the derive list and write `impl Drop for TypeName { fn drop(&mut self) { ... } }` if cleanup is needed.".into()),
                ));
            } else if is_rt && names.first() == Some(&"cfg_attr") {
                findings.push(finding(
                    source,
                    &lines,
                    start,
                    Rejected,
                    format!(
                        "Conditional attribute {attribute:?} requires manual review because expansion can introduce Rattle attributes."
                    ),
                    Some(format!(
                        "Expand `{attribute}` manually or move platform-conditional attributes into a `.rs` module after auditing for Rattle attributes."
                    )),
                ));
            } else if names.contains(&"unsafe") {
                findings.push(finding(
                    source,
                    &lines,
                    start,
                    Rejected,
                    format!(
                        "Unsafe attribute {attribute:?} requires review of its proof and safety assumptions."
                    ),
                    Some(format!(
                        "Audit the FFI/linker invariants of `{attribute}` and document a `// SAFETY:` justification above it."
                    )),
                ));
            } else if names.first() == Some(&"path") {
                if is_rt || inner {
                    findings.push(finding(
                        source,
                        &lines,
                        start,
                        Rejected,
                        format!(
                            "Explicit module path {attribute:?} requires manual migration because only outer #[path = \"...\"] on modules in .rs files is supported."
                        ),
                        Some("Use an outer `#[path = \"rel/file.rs\"]` directly on a `mod` item in a `.rs` file.".into()),
                    ));
                } else {
                    path_attrs.push((start, attribute.to_owned()));
                }
            } else {
                findings.push(finding(
                    source,
                    &lines,
                    start,
                    Retained,
                    format!("Attribute {attribute:?} copied verbatim for resolution by Rust."),
                    Some(format!(
                        "Verify `rustc` accepts `{attribute}` on your target platform with `cargo check --all-targets --offline`."
                    )),
                ));
            }
            // An outer attribute belongs to an item and cannot precede a crate inner attribute.
            leading &= inner;
            i = end + 1;
            continue;
        }
        leading = false;
        match token.text {
            "async" => saw_async = true,
            "Send" | "spawn" => saw_send_or_spawn = true,
            kind if is_rt
                && (matches!(kind, "requires" | "ensures")
                    || (matches!(
                        kind,
                        "total_if" | "panics_only_if" | "canceled" | "always" | "spec"
                    ) && (clauses.last().is_some_and(|clause: &Clause<'_>| {
                        tokens[..i]
                            .last()
                            .is_some_and(|previous| previous.range.end == clause.range.end)
                    }) || follows_contract_signature(
                        source,
                        &tokens[..i],
                        token.range.start,
                    )))) =>
            {
                let mut brace = i + 1;
                if token_at(brace) == Some("*") {
                    brace += 1;
                }
                if token_at(brace).is_some_and(|text| {
                    text.chars()
                        .next()
                        .is_some_and(|first| first.is_alphabetic() || first == '_')
                }) {
                    brace += 1;
                }
                if token_at(brace) == Some("{")
                    && let Some(end) = find_close(&tokens, brace, "{", "}")
                {
                    let proposition = &source[tokens[brace].range.end..tokens[end].range.start];
                    let qualifier = source[token.range.end..tokens[brace].range.start].trim();
                    let range = token.range.start..tokens[end].range.end;
                    mask_lazy(&mut masked, source, range.clone());
                    clauses.push(Clause {
                        kind,
                        qualifier,
                        proposition,
                        range,
                    });
                    i = end + 1;
                    continue;
                }
                findings.push(finding(
                    source,
                    &lines,
                    token.range.start,
                    Rejected,
                    format!("{kind}: expected a supported braced contract clause."),
                    Some(format!(
                        "Rewrite `{kind}` as a runtime `assert!(...)` inside the function body or cover it with `#[test]`."
                    )),
                ));
            }
            "ghost" if is_rt => findings.push(finding(
                source,
                &lines,
                token.range.start,
                Rejected,
                "Unsupported ghost/proof-only syntax.",
                Some("Remove `ghost` proof-only code and express its invariants in `#[cfg(test)]` tests.".into()),
            )),
            "&" if token_at(i + 1) == Some("pin")
                && matches!(token_at(i + 2), Some("mut" | "const")) =>
            {
                pin_ref_lines.insert(lines.line_at(token.range.start));
                findings.push(finding(
                    source,
                    &lines,
                    token.range.start,
                    Rejected,
                    "Rattle's built-in pinned reference `&pin` has no Rust syntax; rewrite it with std::pin::Pin, for example `self: Pin<&mut Self>`.",
                    Some("Replace `&pin mut Self` with `self: std::pin::Pin<&mut Self>` (or `Pin<&T>` for `&pin const`) and pin call sites with `std::pin::pin!`.".into()),
                ));
            }
            "unsafe" => findings.push(finding(
                source,
                &lines,
                token.range.start,
                Rejected,
                "Unsafe Rust requires review of its proof and safety assumptions; inspect invariants manually or run --audit to list all blockers.",
                Some("Isolate `unsafe` in a small helper with a `// SAFETY:` invariant comment and verify with `cargo test` / Miri.".into()),
            )),
            "include" | "include_str" | "include_bytes" | "env" | "option_env"
                if token_at(i + 1) == Some("!") =>
            {
                findings.push(finding(
                    source,
                    &lines,
                    token.range.start,
                    Rejected,
                    "Build-dependent macro requires manual migration (supply env values via build.rs cargo:rustc-env= or std::env::var, or copy included files into the crate).",
                    Some("Emit `println!(\"cargo:rustc-env=KEY=VAL\");` in `build.rs` or read `std::env::var(\"KEY\")`, and copy included assets into the crate.".into()),
                ));
            }
            _ => {}
        }
        i += 1;
    }
    if is_rt && !dialect && !inherited_dialect {
        findings.push(finding(
            source,
            &lines,
            0,
            Rejected,
            "Each .rt file needs an explicit #![dialect(Rust)] in this converter.",
            Some("Add `#![dialect(Rust)]` at line 1 of the crate root `.rt` file after confirming standard Rust overflow, drop, and panic semantics.".into()),
        ));
    }

    let masked_owned = masked.map(|bytes| String::from_utf8(bytes).expect("mask preserves UTF-8"));
    let parse_input = masked_owned.as_deref().unwrap_or(source);
    let parsed = syn::parse_file(parse_input);
    let mut main = false;
    let mut modules = Vec::new();
    let mut module_refs = Vec::new();
    let mut traits = TraitUses::default();
    if let Ok(file) = &parsed {
        let mut valid_path_offsets = std::collections::BTreeSet::new();
        collect_modules(
            source,
            &lines,
            is_rt,
            false,
            &file.items,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut modules,
            &mut module_refs,
            &mut valid_path_offsets,
            &mut findings,
        );
        for (offset, attribute) in &path_attrs {
            if valid_path_offsets.contains(offset) {
                findings.push(finding(
                    source,
                    &lines,
                    *offset,
                    Retained,
                    format!("Attribute {attribute:?} copied verbatim for resolution by Rust."),
                    Some(format!(
                        "Confirm `rustc` resolves `{attribute}` cleanly with `cargo check --all-targets --offline`."
                    )),
                ));
            } else {
                findings.push(finding(
                    source,
                    &lines,
                    *offset,
                    Rejected,
                    format!(
                        "Explicit module path {attribute:?} requires manual migration because only local string literal paths on modules in .rs files are supported."
                    ),
                    Some("Use a crate-local string literal `#[path = \"rel/file.rs\"]` directly on a `mod` item in a `.rs` file.".into()),
                ));
            }
        }
        if let Some(main_fn) = file.items.iter().find_map(|item| match item {
            syn::Item::Fn(f) if f.sig.ident == "main" => Some(f),
            _ => None,
        }) {
            main = true;
            if entry
                && let syn::ReturnType::Type(_, ty) = &main_fn.sig.output
                && let Some((int_ty, ty_span)) = integer_primitive(ty)
            {
                let has_no_std = file.attrs.iter().any(|attr| attr.path().is_ident("no_std"));
                let sig_end = ty_span.byte_range().end;
                let open_start = main_fn.block.brace_token.span.open().byte_range().start;
                let has_clause = clauses
                    .iter()
                    .any(|c| sig_end <= c.range.start && c.range.end <= open_start);
                let eligible = int_ty == "u8"
                    && !has_no_std
                    && !has_clause
                    && main_fn.sig.constness.is_none()
                    && main_fn.sig.asyncness.is_none()
                    && main_fn.sig.unsafety.is_none()
                    && main_fn.sig.abi.is_none()
                    && main_fn.sig.generics.lt_token.is_none()
                    && main_fn.sig.generics.where_clause.is_none()
                    && main_fn.sig.inputs.is_empty()
                    && !references_ident(file, "main");
                if eligible {
                    let helper = unique_ident(source, "__unrattle_main");
                    let ty_range = ty_span.byte_range();
                    let open_end = main_fn.block.brace_token.span.open().byte_range().end;
                    let close_start = main_fn.block.brace_token.span.close().byte_range().start;
                    changes.push((ty_range, "::std::process::ExitCode".into()));
                    changes.push((
                        open_end..open_end,
                        format!("\n    fn {helper}() -> ::core::primitive::u8 {{"),
                    ));
                    changes.push((
                        close_start..close_start,
                        format!("}}\n    ::std::process::ExitCode::from({helper}())\n"),
                    ));
                    has_structural_edits = true;
                    findings.push(finding(
                        source,
                        &lines,
                        position(ty_span),
                        Lowered,
                        "Rattle's numeric main exit status (`-> u8`) lowered to `std::process::ExitCode`.",
                        Some("Verify process exit codes (`0..=255`) with `cargo run --offline`.".into()),
                    ));
                } else {
                    let (reason, hint) = if has_no_std {
                        (
                            "Rattle's numeric main exit status needs migration to Rust's ExitCode (cannot use std::process::ExitCode under #![no_std]).",
                            "Use your `#![no_std]` target's entry-point exit ABI instead of `std::process::ExitCode`.",
                        )
                    } else {
                        (
                            "Rattle's numeric main exit status needs migration to Rust's ExitCode.",
                            "Change `main` to `fn main() -> std::process::ExitCode` and return `std::process::ExitCode::from(code as u8)`.",
                        )
                    };
                    findings.push(finding(
                        source,
                        &lines,
                        position(ty_span),
                        Rejected,
                        reason,
                        Some(hint.into()),
                    ));
                }
            }
        }
        let mut functions = Functions(Vec::new(), Default::default());
        functions.visit_file(file);
        traits = functions.1;
        if saw_send_or_spawn {
            traits.send_bound = has_send_bound(&tokens);
        }
        if saw_async {
            traits.async_send_issues = async_send_reassignments(source, &lines, &tokens);
        }
        // Entry assertions must precede tail rewrites even if the tail starts
        // immediately after the opening brace and the clauses appear reversed.
        clauses.sort_by_key(|clause| clause.kind != "requires");
        for clause in clauses {
            let start = clause.range.start;
            let checked = functions.0.iter().copied().find(|function| {
                function.sig.paren_token.span.close().byte_range().end <= start
                    && clause.range.end <= function.block.brace_token.span.open().byte_range().start
            });
            if mode == Mode::Checked
                && let Some(function) = checked
                && let Some(mut edits) = check_clause(function, &clause)
            {
                changes.push((
                    clause.range,
                    format!("/* UnRattle: {} checked at runtime. */", clause.kind),
                ));
                changes.append(&mut edits);
                has_structural_edits = true;
                findings.push(finding(
                    source,
                    &lines,
                    start,
                    Lowered,
                    format!(
                        "Added runtime {} assertion for {:?}; supported unsigned equality becomes an assertion on executed calls.",
                        clause.kind,
                        clause.proposition.trim()
                    ),
                    Some("Run `cargo test --release --offline` to exercise this runtime assertion on representative inputs.".into()),
                ));
                continue;
            }
            let can_lower_checked = checked.is_some_and(|f| check_clause(f, &clause).is_some());
            let (advice, hint) = match mode {
                Mode::Strict | Mode::Audit => (
                    "requires migration because strict conversion cannot preserve formal contracts",
                    if can_lower_checked {
                        "Re-run with `--checked` to lower this unsigned equality contract to a runtime assertion, or add `assert!(...)` manually.".to_owned()
                    } else {
                        format!(
                            "Replace `{}` with a runtime `assert!(...)` in the function body and cover edge cases with `#[test]`.",
                            clause.name()
                        )
                    },
                ),
                Mode::Checked
                    if !clause.qualifier.is_empty()
                        || !matches!(clause.kind, "requires" | "ensures") =>
                {
                    (
                        "falls outside the supported runtime contract subset (only unqualified requires and ensures can be lowered)",
                        format!(
                            "Replace `{}` with an explicit runtime `assert!(...)` or `#[test]` check.",
                            clause.name()
                        ),
                    )
                }
                Mode::Checked if checked.is_none() => (
                    "falls outside the supported runtime contract subset (only clauses on plain free functions can be lowered)",
                    format!(
                        "Replace `{}` on this method/closure with an explicit runtime `assert!(...)` inside the body.",
                        clause.name()
                    ),
                ),
                Mode::Checked => (
                    "falls outside the supported runtime contract subset (expected an eligible function and unsigned equality)",
                    format!(
                        "Replace `{}` with an explicit runtime `assert!(...)` inside the function body and add unit tests.",
                        clause.name()
                    ),
                ),
            };
            findings.push(finding(
                source,
                &lines,
                start,
                Rejected,
                format!(
                    "{} {advice}: {:?}",
                    clause.name(),
                    clause.proposition.trim()
                ),
                Some(hint),
            ));
        }
    } else if let Err(error) = parsed {
        for (offset, attribute) in &path_attrs {
            findings.push(finding(
                source,
                &lines,
                *offset,
                Rejected,
                format!(
                    "Explicit module path {attribute:?} requires manual migration because surrounding source did not parse as Rust."
                ),
                Some("Fix the syntax error in this file first, then keep `#[path = \"...\"]` as a crate-local relative `.rs` path.".into()),
            ));
        }
        for clause in clauses {
            findings.push(finding(
                source,
                &lines,
                clause.range.start,
                Rejected,
                format!(
                    "Unconverted {}: {:?}; surrounding source did not parse as Rust.",
                    clause.name(),
                    clause.proposition.trim()
                ),
                Some(format!(
                    "Fix the surrounding syntax error first, then replace `{}` with runtime `assert!(...)` or `--checked`.",
                    clause.name()
                )),
            ));
        }
        let mut diagnosed_rattle = false;
        for offset in rattle_pin_param_offsets(&tokens) {
            diagnosed_rattle = true;
            findings.push(finding(
                source,
                &lines,
                offset,
                Rejected,
                "Rattle's `pin` parameter modifier has no Rust syntax; rewrite it with std::pin::Pin (for example `self: Pin<&mut Self>` or `arg: Pin<&mut T>`).",
                Some("Rewrite the parameter using `std::pin::Pin` (e.g. `self: std::pin::Pin<&mut Self>` or `arg: std::pin::Pin<&mut T>`).".into()),
            ));
        }
        for offset in rattle_named_impl_offsets(&tokens) {
            diagnosed_rattle = true;
            findings.push(finding(
                source,
                &lines,
                offset,
                Rejected,
                "Rattle's named impl alias (`impl Trait for Type as Name`) has no Rust equivalent; migrate it to a newtype struct.",
                Some("Define a newtype `struct Alias(Target);` and move the `impl Trait for Alias` block onto it.".into()),
            ));
        }
        if !diagnosed_rattle {
            let err_offset = error.span().byte_range().start;
            if !pin_ref_lines.contains(&lines.line_at(err_offset)) {
                findings.push(finding(
                    source,
                    &lines,
                    err_offset,
                    Rejected,
                    format!("Unsupported or invalid Rust syntax: {error}."),
                    Some("Fix the syntax at this location or rewrite Rattle-only constructs into standard Rust, then re-run `unrattle`.".into()),
                ));
            }
        }
    }
    findings.sort_by_key(|item| (item.line, item.col.unwrap_or(0)));
    if findings.iter().any(|item| item.disposition == Rejected) {
        return Conversion {
            traits,
            rust: String::new(),
            output_lines: Vec::new(),
            main,
            findings,
            modules,
            module_refs,
        };
    }
    let mut output_lines = Vec::new();
    let rust = edit(source, &mut changes, &mut output_lines);
    // When only trivia-equivalent edits occurred (no edits, or only replacing
    // `#![dialect(Rust)]` with a block comment), `rust` has the exact same token
    // stream as `parse_input`, which already passed `syn::parse_file` above.
    if has_structural_edits && let Err(error) = syn::parse_file(&rust) {
        findings.push(finding(
            source,
            &lines,
            0,
            Rejected,
            format!("Generated Rust did not parse: {error}."),
            Some("Inspect the lowered code around this item or report a converter bug with the minimal input.".into()),
        ));
    }
    Conversion {
        traits,
        rust,
        output_lines,
        main,
        findings,
        modules,
        module_refs,
    }
}

fn parse_path_meta(meta: &syn::Meta) -> Option<Result<String, ()>> {
    if !meta.path().is_ident("path") {
        return None;
    }
    if let syn::Meta::NameValue(nv) = meta
        && let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(s),
            attrs,
        }) = &nv.value
        && attrs.is_empty()
    {
        Some(Ok(s.value()))
    } else {
        Some(Err(()))
    }
}

fn parse_cfg_attr_paths(attr: &syn::Attribute) -> Vec<Result<String, ()>> {
    let mut out = Vec::new();
    if !attr.path().is_ident("cfg_attr") {
        return out;
    }
    let Ok(nested) = attr.parse_args_with(
        syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
    ) else {
        // Conservatively reject if unparseable cfg_attr mentions `path`.
        if let syn::Meta::List(list) = &attr.meta
            && list.tokens.to_string().contains("path")
        {
            out.push(Err(()));
        }
        return out;
    };
    for meta in nested.iter().skip(1) {
        if let Some(res) = parse_path_meta(meta) {
            out.push(res);
        } else if meta.path().is_ident("cfg_attr")
            && let syn::Meta::List(list) = meta
            && let Ok(inner) = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            )
        {
            for inner_meta in inner.iter().skip(1) {
                if let Some(res) = parse_path_meta(inner_meta) {
                    out.push(res);
                }
            }
        }
    }
    out
}

/// Returns true for bare `#[cfg(test)]`, which `cargo test` and
/// `cargo clippy --all-targets` always compile.
fn is_cfg_test(attr: &syn::Attribute) -> bool {
    attr.path().is_ident("cfg")
        && attr
            .parse_args::<syn::Ident>()
            .is_ok_and(|ident| ident == "test")
}

/// Records `mod name;` items and `#[path]` / `#[cfg_attr(..., path = ...)]` directives
/// that Cargo must resolve inside the crate's source root.
#[allow(clippy::too_many_arguments)]
fn collect_modules(
    source: &str,
    lines: &LineIndex,
    is_rt: bool,
    parent_cfg_gated: bool,
    items: &[syn::Item],
    inline: &mut Vec<String>,
    steps: &mut Vec<DirStep>,
    modules: &mut Vec<(usize, Vec<String>)>,
    module_refs: &mut Vec<ModuleRef>,
    valid_path_offsets: &mut std::collections::BTreeSet<usize>,
    findings: &mut Vec<Finding>,
) {
    for item in items {
        let syn::Item::Mod(module) = item else {
            continue;
        };
        let cfg_gated = parent_cfg_gated
            || module
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("cfg") && !is_cfg_test(attr));
        let mut explicit_paths: Vec<(usize, usize, usize, String)> = Vec::new();
        let mut cfg_paths: Vec<(usize, usize, String)> = Vec::new();
        let mut bad_path = false;

        if !is_rt {
            for attr in &module.attrs {
                let offset = attr.pound_token.span.byte_range().start;
                let (line, col) = lines.line_col_at(source, offset);
                if let Some(res) = parse_path_meta(&attr.meta) {
                    match res {
                        Ok(raw) => {
                            valid_path_offsets.insert(offset);
                            explicit_paths.push((offset, line, col, raw));
                        }
                        Err(()) => {
                            bad_path = true;
                        }
                    }
                } else {
                    for res in parse_cfg_attr_paths(attr) {
                        match res {
                            Ok(raw) => cfg_paths.push((line, col, raw)),
                            Err(()) => {
                                bad_path = true;
                                findings.push(finding(
                                    source,
                                    lines,
                                    offset,
                                    Rejected,
                                    "Conditional #[cfg_attr(..., path = ...)] requires a string literal path.",
                                    Some("Replace the `path` value in `#[cfg_attr(..., path = \"...\")]` with a crate-local relative string literal.".into()),
                                ));
                            }
                        }
                    }
                }
            }
            if explicit_paths.len() > 1 {
                bad_path = true;
                let (offset, _, _, _) = explicit_paths[1];
                findings.push(finding(
                    source,
                    lines,
                    offset,
                    Rejected,
                    "Multiple #[path] attributes on one module require manual migration.",
                    Some("Keep one `#[path = \"...\"]` per `mod` item or gate alternatives with `#[cfg_attr(..., path = \"...\")]`.".into()),
                ));
            }
        }

        let raw_name = module.ident.to_string();
        let fs_name = raw_name.strip_prefix("r#").unwrap_or(&raw_name).to_owned();
        let (mod_line, mod_col) = lines.line_col_at(source, position(module.ident.span()));
        inline.push(raw_name);
        match &module.content {
            None => {
                if !bad_path {
                    if let Some((_, attr_line, attr_col, raw_path)) = explicit_paths.pop() {
                        if cfg_gated {
                            let mut all = vec![(attr_line, attr_col, raw_path)];
                            all.extend(cfg_paths);
                            module_refs.push(ModuleRef::ConditionalPaths {
                                line: mod_line,
                                col: mod_col,
                                steps: steps.clone(),
                                raw_paths: all,
                                name: fs_name,
                                display_path: inline.clone(),
                                cfg_gated: true,
                            });
                        } else {
                            module_refs.push(ModuleRef::ExplicitPath {
                                line: mod_line,
                                col: mod_col,
                                attr_line,
                                attr_col,
                                steps: steps.clone(),
                                raw_path,
                                display_path: inline.clone(),
                            });
                        }
                    } else if !cfg_paths.is_empty() {
                        module_refs.push(ModuleRef::ConditionalPaths {
                            line: mod_line,
                            col: mod_col,
                            steps: steps.clone(),
                            raw_paths: cfg_paths,
                            name: fs_name,
                            display_path: inline.clone(),
                            cfg_gated,
                        });
                    } else if !cfg_gated {
                        modules.push((mod_line, inline.clone()));
                        module_refs.push(ModuleRef::Standard {
                            line: mod_line,
                            col: mod_col,
                            steps: steps.clone(),
                            name: fs_name,
                            display_path: inline.clone(),
                        });
                    }
                }
            }
            Some((_, nested_items)) => {
                if !bad_path && let Some((_, attr_line, attr_col, raw_path)) = explicit_paths.pop()
                {
                    module_refs.push(ModuleRef::InlinePathDir {
                        line: attr_line,
                        col: attr_col,
                        steps: steps.clone(),
                        raw_path: raw_path.clone(),
                    });
                    steps.push(DirStep::InlinePath(raw_path));
                } else {
                    if !bad_path && !cfg_paths.is_empty() {
                        // Validate any cfg_attr path on inline modules too.
                        for (attr_line, attr_col, raw_path) in cfg_paths {
                            module_refs.push(ModuleRef::InlinePathDir {
                                line: attr_line,
                                col: attr_col,
                                steps: steps.clone(),
                                raw_path,
                            });
                        }
                    }
                    steps.push(DirStep::InlineMod(fs_name));
                }
                collect_modules(
                    source,
                    lines,
                    is_rt,
                    cfg_gated,
                    nested_items,
                    inline,
                    steps,
                    modules,
                    module_refs,
                    valid_path_offsets,
                    findings,
                );
                steps.pop();
            }
        }
        inline.pop();
    }
}

/// Inserts `#[path = "..."]` before out-of-line non-ASCII `mod <ident>;` items
/// so `rustc` (E0754) can load them without manual edits.
pub(crate) fn insert_mod_path_attrs(
    rust: &str,
    targets: &[(Vec<String>, String, usize)],
    output_lines: &mut Vec<usize>,
    findings: &mut [Finding],
) -> Result<String, String> {
    let file = syn::parse_file(rust).map_err(|e| e.to_string())?;
    let mut insertions = Vec::new();

    fn visit_items(
        rust: &str,
        items: &[syn::Item],
        inline: &mut Vec<String>,
        targets: &[(Vec<String>, String, usize)],
        insertions: &mut Vec<(usize, usize, String)>,
    ) {
        for item in items {
            let syn::Item::Mod(module) = item else {
                continue;
            };
            inline.push(module.ident.to_string());
            match &module.content {
                None => {
                    if let Some((_, rel_path, finding)) =
                        targets.iter().find(|(p, _, _)| p == inline)
                    {
                        let insert_at = module
                            .attrs
                            .first()
                            .map(|a| a.pound_token.span.byte_range().start)
                            .unwrap_or_else(|| match &module.vis {
                                syn::Visibility::Inherited => {
                                    module.mod_token.span.byte_range().start
                                }
                                syn::Visibility::Public(pub_token) => {
                                    pub_token.span.byte_range().start
                                }
                                syn::Visibility::Restricted(restricted) => {
                                    restricted.pub_token.span.byte_range().start
                                }
                            });
                        let line_start = rust[..insert_at].rfind('\n').map_or(0, |idx| idx + 1);
                        let prefix = &rust[line_start..insert_at];
                        let escaped = rel_path.replace('\\', "\\\\").replace('"', "\\\"");
                        let replacement = if prefix.chars().all(|c| c == ' ' || c == '\t') {
                            format!(
                                "/* UnRattle: added #[path] for non-ASCII module name (rustc E0754). */\n{prefix}#[path = \"{escaped}\"]\n{prefix}"
                            )
                        } else {
                            format!(
                                "/* UnRattle: added #[path] for non-ASCII module name (rustc E0754). */ #[path = \"{escaped}\"] "
                            )
                        };
                        insertions.push((insert_at, *finding, replacement));
                    }
                }
                Some((_, nested)) => {
                    visit_items(rust, nested, inline, targets, insertions);
                }
            }
            inline.pop();
        }
    }

    visit_items(rust, &file.items, &mut Vec::new(), targets, &mut insertions);
    insertions.sort_by_key(|(offset, _, _)| *offset);
    let index = LineIndex::new(rust);
    let mut added = 0;
    let mut changes = Vec::with_capacity(insertions.len());
    for (offset, finding, replacement) in insertions {
        // The path diagnostic points to the new comment, before the declaration.
        findings[finding].output_line = Some(index.line_at(offset) + added);
        added += replacement.matches('\n').count();
        changes.push((offset..offset, replacement));
    }
    let updated = edit(rust, &mut changes, output_lines);
    syn::parse_file(&updated).map_err(|e| e.to_string())?;
    Ok(updated)
}

/// Extracts `ModuleRef`s from a `.rs` file for CLI file discovery without full conversion.
pub(crate) fn extract_rs_module_refs(source: &str) -> Vec<ModuleRef> {
    if !source.contains("path") {
        return Vec::new();
    }
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let Ok(file) = syn::parse_file(source) else {
        return Vec::new();
    };
    let lines = LineIndex::new(source);
    let mut modules = Vec::new();
    let mut refs = Vec::new();
    let mut valid_offsets = std::collections::BTreeSet::new();
    let mut findings = Vec::new();
    collect_modules(
        source,
        &lines,
        false,
        false,
        &file.items,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut modules,
        &mut refs,
        &mut valid_offsets,
        &mut findings,
    );
    refs
}

fn unique_ident(source: &str, base: &str) -> String {
    if !source.contains(base) {
        return base.to_owned();
    }
    let mut n = 1usize;
    loop {
        let candidate = format!("{base}_{n}");
        if !source.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn references_ident(file: &syn::File, target: &str) -> bool {
    struct IdentRef<'a>(&'a str, bool);
    impl<'ast> Visit<'ast> for IdentRef<'_> {
        fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
            if node
                .path
                .segments
                .last()
                .is_some_and(|seg| seg.ident == self.0)
            {
                self.1 = true;
            }
            visit::visit_expr_path(self, node);
        }
    }
    let mut visitor = IdentRef(target, false);
    visitor.visit_file(file);
    visitor.1
}

fn integer_primitive(ty: &syn::Type) -> Option<(String, Span)> {
    let syn::Type::Path(path) = ty else {
        return None;
    };
    let ident = path.path.get_ident()?;
    let name = ident.to_string();
    (path.qself.is_none()
        && matches!(
            name.as_str(),
            "u8" | "u16"
                | "u32"
                | "u64"
                | "u128"
                | "usize"
                | "i8"
                | "i16"
                | "i32"
                | "i64"
                | "i128"
                | "isize"
        ))
    .then_some((name, ident.span()))
}

/// First line where `name::` starts a path, as in `use name::item` or `name::call()`.
pub fn path_root_line(source: &str, name: &str) -> Option<usize> {
    if !source.contains(name) {
        return None;
    }
    // rustc_lexer emits `::` as two `:` tokens.
    let tokens = tokens(source);
    let text = |i: usize| tokens.get(i).map(|token| token.text);
    tokens.iter().enumerate().find_map(|(i, token)| {
        let previous = i.checked_sub(1).and_then(text);
        (token.text == name
            && text(i + 1) == Some(":")
            && text(i + 2) == Some(":")
            && !matches!(previous, Some(":" | "." | "$")))
        .then(|| line_at(source, token.range.start))
    })
}

fn primitive(ty: &syn::Type) -> Option<String> {
    let syn::Type::Path(path) = ty else {
        return None;
    };
    let name = path.path.get_ident()?.to_string();
    (path.qself.is_none()
        && matches!(
            name.as_str(),
            "u8" | "u16" | "u32" | "u64" | "u128" | "usize"
        ))
    .then_some(name)
}

/// A contract constant outside the parameter or return type can never hold.
fn fits(ty: &str, number: u128) -> bool {
    let max = match ty {
        "u8" => u8::MAX.into(),
        "u16" => u16::MAX.into(),
        "u32" => u32::MAX.into(),
        "u64" => u64::MAX.into(),
        "usize" => usize::MAX as u128,
        _ => u128::MAX,
    };
    number <= max
}

fn position(span: Span) -> usize {
    span.byte_range().start
}

fn check_clause(
    function: &syn::ItemFn,
    clause: &Clause<'_>,
) -> Option<Vec<(Range<usize>, String)>> {
    if !clause.qualifier.is_empty() || !matches!(clause.kind, "requires" | "ensures") {
        return None;
    }
    // No generated statements inside const/async/foreign functions, or signatures
    // whose gates or macros can change the contract's evaluation context.
    // Pure `#[doc = "..."]` (including `///` doc comments) does not alter semantics.
    let sig = &function.sig;
    if sig.constness.is_some()
        || sig.asyncness.is_some()
        || sig.abi.is_some()
        || sig.generics.lt_token.is_some()
        || function
            .attrs
            .iter()
            .any(|attr| !attr.path().is_ident("doc"))
    {
        return None;
    }
    let [name, "≡", decimal]: [&str; 3] = clause
        .proposition
        .split_whitespace()
        .collect::<Vec<_>>()
        .try_into()
        .ok()?
    else {
        return None;
    };
    if !decimal.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number: u128 = decimal.parse().ok()?;
    let message = format!("UnRattle {} failed", clause.kind);
    if clause.kind == "requires" {
        let ty = sig.inputs.iter().find_map(|arg| {
            let syn::FnArg::Typed(arg) = arg else {
                return None;
            };
            let syn::Pat::Ident(pat) = &*arg.pat else {
                return None;
            };
            if pat.ident != name
                || pat.by_ref.is_some()
                || pat.subpat.is_some()
                || !arg.attrs.is_empty()
            {
                return None;
            }
            primitive(&arg.ty)
        })?;
        if !fits(&ty, number) {
            return None;
        }
        let at = function.block.brace_token.span.open().byte_range().end;
        let lhs = if ty == "u128" {
            "value"
        } else {
            "value as ::core::primitive::u128"
        };
        let assertion = format!(
            "\n    {{ let value: ::core::primitive::{ty} = {name}; ::core::assert!({lhs} == {number}u128, {message:?}); }}\n"
        );
        return Some(vec![(at..at, assertion)]);
    }

    // Restrict postconditions to one scalar tail expression, so early returns,
    // ? propagation, temporaries with Drop, and local scopes need no rewrites.
    if name != "result" {
        return None;
    }
    let syn::ReturnType::Type(_, ty) = &sig.output else {
        return None;
    };
    let ty = primitive(ty)?;
    if !fits(&ty, number) {
        return None;
    }
    let [syn::Stmt::Expr(expression, None)] = function.block.stmts.as_slice() else {
        return None;
    };
    let expr_range = match expression {
        syn::Expr::Lit(syn::ExprLit {
            attrs,
            lit: syn::Lit::Int(lit),
            ..
        }) if attrs.is_empty() => lit.span().byte_range(),
        syn::Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            path.path.get_ident()?.span().byte_range()
        }
        _ => return None,
    };
    let start = expr_range.start;
    let end = expr_range.end;
    let lhs = if ty == "u128" {
        "value"
    } else {
        "value as ::core::primitive::u128"
    };
    let prefix = format!("{{ let value: ::core::primitive::{ty} = ");
    let suffix = format!("; ::core::assert!({lhs} == {number}u128, {message:?}); value }}");
    Some(vec![(start..start, prefix), (end..end, suffix)])
}

fn is_ident(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
        && text != "_"
}

fn has_send_bound(tokens: &[Token<'_>]) -> bool {
    let text = |i: usize| tokens.get(i).map(|t| t.text);
    tokens.iter().enumerate().any(|(i, token)| {
        let prev = i.checked_sub(1).and_then(text);
        (token.text == "Send" && matches!(prev, Some("+" | ":")))
            || (token.text == "spawn" && prev == Some(":"))
    })
}

fn non_send_marker(slice: &[Token<'_>]) -> Option<&'static str> {
    for (i, token) in slice.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|k| slice.get(k)).map(|t| t.text);
        let next = slice.get(i + 1).map(|t| t.text);
        match token.text {
            "Rc" if prev != Some(".") => return Some("Rc"),
            "MutexGuard" if prev != Some(".") => return Some("MutexGuard"),
            "RwLockReadGuard" if prev != Some(".") => return Some("RwLockReadGuard"),
            "RwLockWriteGuard" if prev != Some(".") => return Some("RwLockWriteGuard"),
            "*" if matches!(next, Some("const" | "mut")) => {
                return Some(if next == Some("const") {
                    "*const"
                } else {
                    "*mut"
                });
            }
            _ => {}
        }
    }
    None
}

fn split_top_level_commas<'a>(slice: &'a [Token<'a>]) -> Vec<&'a [Token<'a>]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, token) in slice.iter().enumerate() {
        match token.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                parts.push(&slice[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start <= slice.len() {
        parts.push(&slice[start..]);
    }
    parts
}

fn unwrap_parens<'a>(slice: &'a [Token<'a>]) -> Option<&'a [Token<'a>]> {
    if slice.len() >= 2 && slice.first()?.text == "(" && slice.last()?.text == ")" {
        let mut depth = 0usize;
        for (i, token) in slice.iter().enumerate() {
            match token.text {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 && i + 1 != slice.len() {
                        return None;
                    }
                }
                _ => {}
            }
        }
        Some(&slice[1..slice.len() - 1])
    } else {
        None
    }
}

fn find_stmt_end(tokens: &[Token<'_>], start: usize, limit: usize) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i < limit {
        match tokens[i].text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
            }
            ";" if depth == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    limit
}

fn is_plain_assign(tokens: &[Token<'_>], i: usize) -> bool {
    if tokens[i].text != "=" {
        return false;
    }
    let prev = i.checked_sub(1).and_then(|k| tokens.get(k)).map(|t| t.text);
    let next = tokens.get(i + 1).map(|t| t.text);
    !matches!(
        prev,
        Some("=" | "!" | "<" | ">" | "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^")
    ) && !matches!(next, Some("=" | ">"))
}

/// Detects Rattle-vs-rustc async `Send` mismatches where a `mut` local holding a
/// `!Send` value (such as `Rc` or a raw pointer) is reassigned after an `.await`.
/// Rattle uses precise liveness and allows this when moved out before `.await`,
/// whereas `rustc` conservatively keeps the local in the generator's `Send` check.
fn async_send_reassignments(
    source: &str,
    lines: &LineIndex,
    tokens: &[Token<'_>],
) -> Vec<AsyncSendIssue> {
    let mut issues = Vec::new();
    let token_at = |i: usize| tokens.get(i).map(|t| t.text);
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text != "async" {
            i += 1;
            continue;
        }
        let body_open = if token_at(i + 1) == Some("fn") {
            let mut j = i + 2;
            let mut open = None;
            while j < tokens.len() {
                match tokens[j].text {
                    "(" => {
                        j = find_close(tokens, j, "(", ")").map_or(tokens.len(), |end| end + 1);
                    }
                    "[" => {
                        j = find_close(tokens, j, "[", "]").map_or(tokens.len(), |end| end + 1);
                    }
                    "{" => {
                        open = Some(j);
                        break;
                    }
                    ";" => break,
                    _ => j += 1,
                }
            }
            open
        } else if token_at(i + 1) == Some("{") {
            Some(i + 1)
        } else if token_at(i + 1) == Some("move") && token_at(i + 2) == Some("{") {
            Some(i + 2)
        } else {
            None
        };
        let Some(open) = body_open else {
            i += 1;
            continue;
        };
        let Some(close) = find_close(tokens, open, "{", "}") else {
            i += 1;
            continue;
        };
        scan_async_body(source, lines, tokens, open + 1, close, &mut issues);
        i = open + 1;
    }
    issues
}

fn scan_async_body(
    source: &str,
    lines: &LineIndex,
    tokens: &[Token<'_>],
    start: usize,
    end: usize,
    issues: &mut Vec<AsyncSendIssue>,
) {
    struct Binding {
        name: String,
        depth: usize,
        non_send: Option<&'static str>,
        saw_await: Option<usize>,
        reported: bool,
    }

    let mut bindings: Vec<Binding> = Vec::new();
    let mut depth = 0usize;
    let mut stmt_start = start;
    let mut j = start;
    while j < end {
        let text = tokens[j].text;
        // Skip nested async bodies; the outer loop visits them independently.
        if text == "async" {
            let next = tokens.get(j + 1).map(|t| t.text);
            let nested_open = if next == Some("{") {
                Some(j + 1)
            } else if next == Some("move") && tokens.get(j + 2).map(|t| t.text) == Some("{") {
                Some(j + 2)
            } else {
                None
            };
            if let Some(open) = nested_open
                && let Some(close) = find_close(tokens, open, "{", "}")
            {
                j = close + 1;
                continue;
            }
        }
        match text {
            "{" => {
                depth += 1;
                stmt_start = j + 1;
            }
            "}" => {
                bindings.retain(|b| b.depth < depth);
                depth = depth.saturating_sub(1);
                stmt_start = j + 1;
            }
            ";" => {
                stmt_start = j + 1;
            }
            "." if tokens.get(j + 1).map(|t| t.text) == Some("await") => {
                let offset = tokens[j + 1].range.start;
                for binding in &mut bindings {
                    if binding.saw_await.is_none() {
                        binding.saw_await = Some(offset);
                    }
                }
            }
            "let" => {
                let stmt_end = find_stmt_end(tokens, j + 1, end);
                // Split `let <pat> [: <ty>] [= <init>] ;`
                let mut eq_pos = None;
                let mut colon_pos = None;
                let mut pdepth = 0usize;
                for k in j + 1..stmt_end {
                    match tokens[k].text {
                        "(" | "[" | "{" => pdepth += 1,
                        ")" | "]" | "}" => pdepth = pdepth.saturating_sub(1),
                        ":" if pdepth == 0
                            && colon_pos.is_none()
                            && eq_pos.is_none()
                            && tokens.get(k + 1).map(|t| t.text) != Some(":") =>
                        {
                            colon_pos = Some(k);
                        }
                        "=" if pdepth == 0 && is_plain_assign(tokens, k) => {
                            eq_pos = Some(k);
                            break;
                        }
                        _ => {}
                    }
                }
                let pat_end = colon_pos.or(eq_pos).unwrap_or(stmt_end);
                let pat = &tokens[j + 1..pat_end];
                let ty_slice = colon_pos.map(|c| &tokens[c + 1..eq_pos.unwrap_or(stmt_end)]);
                let init_slice = eq_pos.map(|e| &tokens[e + 1..stmt_end]);

                if let (Some(pat_inner), Some(init_inner)) =
                    (unwrap_parens(pat), init_slice.and_then(unwrap_parens))
                {
                    let pat_parts = split_top_level_commas(pat_inner);
                    let init_parts = split_top_level_commas(init_inner);
                    let ty_parts = ty_slice.and_then(unwrap_parens).map(split_top_level_commas);
                    for (idx, part) in pat_parts.iter().enumerate() {
                        for k in 0..part.len() {
                            if part[k].text == "mut"
                                && let Some(name) = part.get(k + 1)
                                && is_ident(name.text)
                            {
                                let non_send = init_parts
                                    .get(idx)
                                    .and_then(|s| non_send_marker(s))
                                    .or_else(|| {
                                        ty_parts
                                            .as_ref()
                                            .and_then(|tp| tp.get(idx))
                                            .and_then(|s| non_send_marker(s))
                                    });
                                bindings.push(Binding {
                                    name: name.text.to_owned(),
                                    depth,
                                    non_send,
                                    saw_await: None,
                                    reported: false,
                                });
                            }
                        }
                    }
                } else {
                    let non_send = init_slice
                        .and_then(non_send_marker)
                        .or_else(|| ty_slice.and_then(non_send_marker));
                    for k in 0..pat.len() {
                        if pat[k].text == "mut"
                            && let Some(name) = pat.get(k + 1)
                            && is_ident(name.text)
                        {
                            bindings.push(Binding {
                                name: name.text.to_owned(),
                                depth,
                                non_send,
                                saw_await: None,
                                reported: false,
                            });
                        }
                    }
                }
                j = stmt_end;
                stmt_start = stmt_end + 1;
                continue;
            }
            "=" if is_plain_assign(tokens, j) => {
                let lhs = &tokens[stmt_start..j];
                let stmt_end = find_stmt_end(tokens, j + 1, end);
                let rhs = &tokens[j + 1..stmt_end];
                if let (Some(lhs_inner), Some(rhs_inner)) = (unwrap_parens(lhs), unwrap_parens(rhs))
                {
                    let lhs_parts = split_top_level_commas(lhs_inner);
                    let rhs_parts = split_top_level_commas(rhs_inner);
                    for (idx, part) in lhs_parts.iter().enumerate() {
                        let rhs_ns = rhs_parts.get(idx).and_then(|s| non_send_marker(s));
                        if part.len() == 1 && is_ident(part[0].text) {
                            let target = part[0].text;
                            for b in bindings.iter_mut().rev() {
                                if b.name == target {
                                    if !b.reported
                                        && let Some(await_off) = b.saw_await
                                        && let Some(ns) = b.non_send.or(rhs_ns)
                                    {
                                        b.reported = true;
                                        let (await_line, await_col) =
                                            lines.line_col_at(source, await_off);
                                        issues.push(AsyncSendIssue {
                                            await_line,
                                            await_col,
                                            name: b.name.clone(),
                                            assign_line: lines.line_at(part[0].range.start),
                                            non_send_type: ns,
                                        });
                                    }
                                    break;
                                }
                            }
                        }
                    }
                } else if lhs.len() == 1 && is_ident(lhs[0].text) {
                    let target = lhs[0].text;
                    let rhs_ns = non_send_marker(rhs);
                    for b in bindings.iter_mut().rev() {
                        if b.name == target {
                            if !b.reported
                                && let Some(await_off) = b.saw_await
                                && let Some(ns) = b.non_send.or(rhs_ns)
                            {
                                b.reported = true;
                                let (await_line, await_col) = lines.line_col_at(source, await_off);
                                issues.push(AsyncSendIssue {
                                    await_line,
                                    await_col,
                                    name: b.name.clone(),
                                    assign_line: lines.line_at(lhs[0].range.start),
                                    non_send_type: ns,
                                });
                            }
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
        j += 1;
    }
}

/// Detects Rattle's `pin` parameter modifier (`fn f(pin self, ...)`, `fn f(pin mut self)`, or `fn f(pin x: T)`).
fn rattle_pin_param_offsets(tokens: &[Token<'_>]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text == "fn" {
            let mut j = i + 1;
            while j < tokens.len() && !matches!(tokens[j].text, "(" | "{" | ";") {
                j += 1;
            }
            if j < tokens.len()
                && tokens[j].text == "("
                && let Some(close) = find_close(tokens, j, "(", ")")
            {
                let mut depth = 0usize;
                for k in j + 1..close {
                    match tokens[k].text {
                        "(" | "[" | "{" => depth += 1,
                        ")" | "]" | "}" => depth = depth.saturating_sub(1),
                        "pin"
                            if depth == 0
                                && matches!(tokens[k - 1].text, "(" | ",")
                                && (tokens.get(k + 1).map(|t| t.text) == Some("self")
                                    || (tokens.get(k + 1).map(|t| t.text) == Some("mut")
                                        && tokens.get(k + 2).map(|t| t.text) == Some("self"))
                                    || (tokens.get(k + 1).is_some_and(|t| is_ident(t.text))
                                        && tokens.get(k + 2).map(|t| t.text) == Some(":"))) =>
                        {
                            offsets.push(tokens[k].range.start);
                        }
                        _ => {}
                    }
                }
                i = close + 1;
                continue;
            }
        }
        i += 1;
    }
    offsets
}

/// Detects Rattle's named impl alias syntax (`impl ... for ... as Name {`).
fn rattle_named_impl_offsets(tokens: &[Token<'_>]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text == "impl" {
            let mut j = i + 1;
            let mut saw_for = false;
            let mut depth = 0usize;
            while j < tokens.len() {
                let is_arrow = tokens[j].text == ">"
                    && j > 0
                    && tokens[j - 1].text == "-"
                    && tokens[j - 1].range.end == tokens[j].range.start;
                match tokens[j].text {
                    "(" | "[" | "<" => depth += 1,
                    ")" | "]" => depth = depth.saturating_sub(1),
                    ">" if !is_arrow => depth = depth.saturating_sub(1),
                    "for" if depth == 0 => saw_for = true,
                    "as" if depth == 0 && saw_for => {
                        offsets.push(tokens[j].range.start);
                        break;
                    }
                    "{" | ";" if depth == 0 => break,
                    _ => {}
                }
                j += 1;
            }
        }
        i += 1;
    }
    offsets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_index_computes_exact_line_col_and_snippet_with_unicode() {
        let src = "#![dialect(Rust)]\nfn 数学() {\n    let x = unsafe { 1 };\n}\n";
        let idx = LineIndex::new(src);
        let unsafe_off = src.find("unsafe").unwrap();
        assert_eq!(idx.line_col_at(src, unsafe_off), (3, 13));
        assert_eq!(
            idx.snippet_at(src, 3).as_deref(),
            Some("let x = unsafe { 1 };")
        );
        let fn_off = src.find("数学").unwrap();
        assert_eq!(idx.line_col_at(src, fn_off), (2, 4));
    }

    #[test]
    fn streaming_has_rust_dialect_matches_leading_inner_attrs() {
        assert!(has_rust_dialect("#![dialect(Rust)]\nfn main() {}\n"));
        assert!(has_rust_dialect(
            "#!/usr/bin/env rattle\n// comment\n#![allow(dead_code)]\n#![dialect(Rust)]\nfn main() {}\n"
        ));
        assert!(!has_rust_dialect(
            "#[inline]\n#![dialect(Rust)]\nfn main() {}\n"
        ));
        assert!(!has_rust_dialect("fn main() {}\n#![dialect(Rust)]\n"));
    }

    #[test]
    fn boundary_rattle_diagnostics_handle_arrow_in_impl_and_pin_mut_self() {
        let impl_src = "#![dialect(Rust)]\nimpl<F: Fn() -> usize> Trait for Wrap<F> as Named {}\n";
        let res = convert(impl_src, true, false, Mode::Strict);
        let rej = res
            .findings
            .iter()
            .find(|f| f.disposition == Disposition::Rejected)
            .expect("expected named impl rejection");
        assert_eq!(rej.line, 2);
        assert!(rej.col.is_some());
        assert!(rej.message.contains("named impl alias"), "{}", rej.message);

        let pin_src = "#![dialect(Rust)]\nstruct S;\nimpl S { fn f(pin mut self) {} }\n";
        let pin_res = convert(pin_src, true, false, Mode::Strict);
        let pin_rej = pin_res
            .findings
            .iter()
            .find(|f| f.disposition == Disposition::Rejected)
            .expect("expected pin mut self rejection");
        assert_eq!(pin_rej.line, 3);
        assert_eq!(pin_rej.col, Some(15));
        assert!(
            pin_rej.message.contains("`pin` parameter modifier"),
            "{}",
            pin_rej.message
        );
        assert!(
            pin_rej
                .suggestion
                .as_deref()
                .is_some_and(|s| s.contains("std::pin::Pin"))
        );
    }

    #[test]
    fn checked_contracts_allow_doc_comments_and_raw_ident_and_cfg_test_modules_work() {
        let doc_contract = "#![dialect(Rust)]\n/// Ensures seven.\nfn seven(x: u8) -> u8\n    requires { x ≡ 7 }\n    ensures { result ≡ 7 }\n{ x }\n";
        let res = convert(doc_contract, true, false, Mode::Checked);
        assert!(
            !res.findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected),
            "{:?}",
            res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
        );
        assert!(
            res.rust.contains("UnRattle requires failed"),
            "{}",
            res.rust
        );
        assert!(res.rust.contains("UnRattle ensures failed"), "{}", res.rust);

        let mod_src = "#![dialect(Rust)]\nmod r#match;\n#[cfg(test)]\nmod テスト;\n#[cfg(windows)]\nmod win_only;\nfn main() {}\n";
        let mod_res = convert(mod_src, true, true, Mode::Strict);
        let names: Vec<&str> = mod_res
            .module_refs
            .iter()
            .filter_map(|r| match r {
                ModuleRef::Standard { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(names, vec!["match", "テスト"]);
    }
}
