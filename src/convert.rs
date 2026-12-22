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
    pub line: usize,
    pub disposition: Disposition,
    pub message: String,
}

#[derive(Clone, Copy, PartialEq)]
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
    pub objects: Vec<(usize, String)>,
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
        if let Some(token) = object.dyn_token {
            for bound in &object.bounds {
                if let syn::TypeParamBound::Trait(t) = bound {
                    self.1.objects.push((
                        token.span.start().line,
                        t.path.segments.last().unwrap().ident.to_string(),
                    ));
                }
            }
        }
        visit::visit_type_trait_object(self, object);
    }
}

pub struct Conversion {
    pub(crate) traits: TraitUses,
    pub rust: String,
    pub main: bool,
    pub findings: Vec<Finding>,
    /// Out-of-line `mod name;` declarations: line and module path below this file.
    pub modules: Vec<(usize, Vec<String>)>,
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
        if !first.is_some_and(|token| token.kind == TokenKind::OpenBracket) {
            offset = source.find('\n').unwrap_or(source.len());
        }
    }
    let mut tokens = Vec::new();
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

fn finding(
    source: &str,
    offset: usize,
    disposition: Disposition,
    message: impl Into<String>,
) -> Finding {
    Finding {
        line: line_at(source, offset),
        disposition,
        message: message.into(),
    }
}

fn line_at(source: &str, offset: usize) -> usize {
    1 + source.as_bytes()[..offset]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

fn mask(bytes: &mut [u8], range: Range<usize>) {
    for byte in &mut bytes[range] {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}

fn edit(source: &str, changes: &mut [(Range<usize>, String)]) -> String {
    changes.sort_by_key(|(range, _)| range.start);
    let mut output = String::new();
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
    // Match the BOM handling in syn without invalidating its byte ranges.
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let tokens = tokens(source);
    let token_at = |i: usize| tokens.get(i).map(|t| t.text);
    let mut findings = Vec::new();
    let mut clauses = Vec::new();
    let mut changes = Vec::new();
    let mut masked = source.as_bytes().to_vec();
    let mut leading = true;
    let mut dialect = false;
    let mut i = 0;
    while i < tokens.len() {
        let token = &tokens[i];
        let inner = token_at(i + 1) == Some("!");
        let bracket = i + if inner { 2 } else { 1 };
        if token.text == "#" && token_at(bracket) == Some("[") {
            if let Some(end) = find_close(&tokens, bracket, "[", "]") {
                let names: Vec<_> = tokens[bracket + 1..end].iter().map(|t| t.text).collect();
                let start = token.range.start;
                let range = start..tokens[end].range.end;
                let attribute = &source[range.clone()];
                if names.first() == Some(&"dialect") {
                    if is_rt
                        && inner
                        && leading
                        && !dialect
                        && names == ["dialect", "(", "Rust", ")"]
                    {
                        dialect = true;
                        mask(&mut masked, range.clone());
                        changes
                            .push((range, "/* UnRattle: Rust dialect (edition 2024). */".into()));
                        findings.push(finding(
                            source,
                            start,
                            Lowered,
                            "#![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment.",
                        ));
                    } else {
                        findings.push(finding(
                            source,
                            start,
                            Rejected,
                            format!("Unsupported dialect attribute or placement: {attribute:?}. Only a leading #![dialect(Rust)] in .rt is supported."),
                        ));
                    }
                } else if names.first().is_some_and(|name| {
                    RATTLE_ATTRIBUTES.contains(name) || (is_rt && *name == "derive_where")
                }) {
                    findings.push(finding(
                        source,
                        start,
                        Rejected,
                        format!("Unsupported Rattle attribute {attribute:?}; Rust cannot enforce its verification obligations."),
                    ));
                } else if matches!(names.first(), Some(&("derive" | "derive_where")))
                    && names.contains(&"Drop")
                {
                    findings.push(finding(
                        source,
                        start,
                        Rejected,
                        format!("Rattle's Drop derive {attribute:?} requires manual migration; Rust cannot derive Drop."),
                    ));
                } else if is_rt && names.first() == Some(&"cfg_attr") {
                    findings.push(finding(
                        source,
                        start,
                        Rejected,
                        format!("Conditional attribute {attribute:?} requires manual review because expansion can introduce Rattle attributes."),
                    ));
                } else if names.contains(&"unsafe") {
                    findings.push(finding(
                        source,
                        start,
                        Rejected,
                        format!("Unsafe attribute {attribute:?} requires review of its proof and safety assumptions."),
                    ));
                } else if names.first() == Some(&"path") {
                    findings.push(finding(
                        source,
                        start,
                        Rejected,
                        format!("Explicit module path {attribute:?} requires manual migration because the target path may change."),
                    ));
                } else {
                    findings.push(finding(
                        source,
                        start,
                        Retained,
                        format!("Attribute {attribute:?} copied verbatim for resolution by Rust."),
                    ));
                }
                // An outer attribute belongs to an item and cannot precede a crate inner attribute.
                leading &= inner;
                i = end + 1;
                continue;
            }
        }
        leading = false;
        match token.text {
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
                if token_at(brace) == Some("{") {
                    if let Some(end) = find_close(&tokens, brace, "{", "}") {
                        let proposition = &source[tokens[brace].range.end..tokens[end].range.start];
                        let qualifier = source[token.range.end..tokens[brace].range.start].trim();
                        let range = token.range.start..tokens[end].range.end;
                        mask(&mut masked, range.clone());
                        clauses.push(Clause {
                            kind,
                            qualifier,
                            proposition,
                            range,
                        });
                        i = end + 1;
                        continue;
                    }
                }
                findings.push(finding(
                    source,
                    token.range.start,
                    Rejected,
                    format!("{kind}: expected a supported braced contract clause."),
                ));
            }
            "ghost" if is_rt => findings.push(finding(
                source,
                token.range.start,
                Rejected,
                "Unsupported ghost/proof-only syntax.",
            )),
            "&" if token_at(i + 1) == Some("pin")
                && matches!(token_at(i + 2), Some("mut" | "const")) =>
            {
                findings.push(finding(
                    source,
                    token.range.start,
                    Rejected,
                    "Rattle's built-in pinned reference `&pin` has no Rust syntax; rewrite it with std::pin::Pin, for example `self: Pin<&mut Self>`.",
                ));
            }
            "unsafe" => findings.push(finding(
                source,
                token.range.start,
                Rejected,
                "Unsafe Rust requires review of its proof and safety assumptions.",
            )),
            "include" | "include_str" | "include_bytes" | "env" | "option_env"
                if token_at(i + 1) == Some("!") =>
            {
                findings.push(finding(
                    source,
                    token.range.start,
                    Rejected,
                    "Build-dependent macro requires manual migration.",
                ));
            }
            _ => {}
        }
        i += 1;
    }
    if is_rt && !dialect {
        findings.push(finding(
            source,
            0,
            Rejected,
            "Each .rt file needs an explicit #![dialect(Rust)] in this converter.",
        ));
    }

    let masked = String::from_utf8(masked).expect("mask preserves UTF-8");
    let parsed = syn::parse_file(&masked);
    let mut main = false;
    let mut modules = Vec::new();
    let mut traits = TraitUses::default();
    if let Ok(file) = &parsed {
        out_of_line_modules(source, &file.items, &mut Vec::new(), &mut modules);
        if let Some(main_fn) = file.items.iter().find_map(|item| match item {
            syn::Item::Fn(f) if f.sig.ident == "main" => Some(f),
            _ => None,
        }) {
            main = true;
            if entry
                && let syn::ReturnType::Type(_, ty) = &main_fn.sig.output
                && primitive(ty).as_deref() == Some("u8")
            {
                use syn::spanned::Spanned;
                findings.push(finding(
                    source,
                    position(ty.span()),
                    Rejected,
                    "Rattle's numeric main exit status needs migration to Rust's ExitCode.",
                ));
            }
        }
        let mut functions = Functions(Vec::new(), Default::default());
        functions.visit_file(file);
        traits = functions.1;
        // Entry assertions must precede tail rewrites even if the tail starts
        // immediately after the opening brace and the clauses appear reversed.
        clauses.sort_by_key(|clause| clause.kind != "requires");
        for clause in clauses {
            let start = clause.range.start;
            let checked = functions.0.iter().copied().find(|function| {
                use syn::spanned::Spanned;
                function.sig.span().byte_range().end <= start
                    && clause.range.end <= function.block.brace_token.span.open().byte_range().start
            });
            if mode == Mode::Checked {
                if let Some(function) = checked {
                    if let Some(mut edits) = check_clause(function, &clause) {
                        changes.push((
                            clause.range,
                            format!("/* UnRattle: {} checked at runtime. */", clause.kind),
                        ));
                        changes.append(&mut edits);
                        findings.push(finding(
                            source,
                            start,
                            Lowered,
                            format!(
                                "Added runtime {} assertion for {:?}; supported unsigned equality becomes an assertion on executed calls.",
                                clause.kind,
                                clause.proposition.trim()
                            ),
                        ));
                        continue;
                    }
                }
            }
            let advice = match mode {
                Mode::Strict | Mode::Audit => {
                    "requires migration because strict conversion cannot preserve formal contracts"
                }
                Mode::Checked
                    if !clause.qualifier.is_empty()
                        || !matches!(clause.kind, "requires" | "ensures") =>
                {
                    "falls outside the supported runtime contract subset (only unqualified requires and ensures can be lowered)"
                }
                Mode::Checked if checked.is_none() => {
                    "falls outside the supported runtime contract subset (only clauses on plain free functions can be lowered)"
                }
                Mode::Checked => {
                    "falls outside the supported runtime contract subset (expected an eligible function and unsigned equality)"
                }
            };
            findings.push(finding(
                source,
                start,
                Rejected,
                format!(
                    "{} {advice}: {:?}",
                    clause.name(),
                    clause.proposition.trim()
                ),
            ));
        }
    } else if let Err(error) = parsed {
        for clause in clauses {
            findings.push(finding(
                source,
                clause.range.start,
                Rejected,
                format!(
                    "Unconverted {}: {:?}; surrounding source did not parse as Rust.",
                    clause.name(),
                    clause.proposition.trim()
                ),
            ));
        }
        findings.push(finding(
            source,
            error.span().byte_range().start,
            Rejected,
            format!("Unsupported or invalid Rust syntax: {error}."),
        ));
    }
    findings.sort_by_key(|item| item.line);
    if findings.iter().any(|item| item.disposition == Rejected) {
        return Conversion {
            traits,
            rust: String::new(),
            main,
            findings,
            modules,
        };
    }
    let rust = edit(source, &mut changes);
    if let Err(error) = syn::parse_file(&rust) {
        findings.push(finding(
            source,
            0,
            Rejected,
            format!("Generated Rust did not parse: {error}."),
        ));
    }
    Conversion {
        traits,
        rust,
        main,
        findings,
        modules,
    }
}

/// Records `mod name;` items that Cargo must find as files. A `cfg` gate may
/// legitimately name a file that is absent on this target, so gated items are skipped.
fn out_of_line_modules(
    source: &str,
    items: &[syn::Item],
    inline: &mut Vec<String>,
    modules: &mut Vec<(usize, Vec<String>)>,
) {
    for item in items {
        let syn::Item::Mod(module) = item else {
            continue;
        };
        if module.attrs.iter().any(|attr| attr.path().is_ident("cfg")) {
            continue;
        }
        inline.push(module.ident.to_string());
        match &module.content {
            None => modules.push((
                line_at(source, position(module.ident.span())),
                inline.clone(),
            )),
            Some((_, items)) => out_of_line_modules(source, items, inline, modules),
        }
        inline.pop();
    }
}

/// First line where `name::` starts a path, as in `use name::item` or `name::call()`.
pub fn path_root_line(source: &str, name: &str) -> Option<usize> {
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
    use syn::spanned::Spanned;
    if !clause.qualifier.is_empty() || !matches!(clause.kind, "requires" | "ensures") {
        return None;
    }
    // No generated statements inside const/async/foreign functions, or signatures
    // whose gates or macros can change the contract's evaluation context.
    let sig = &function.sig;
    if sig.constness.is_some()
        || sig.asyncness.is_some()
        || sig.abi.is_some()
        || sig.generics.lt_token.is_some()
        || !function.attrs.is_empty()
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
        let assertion = format!(
            "\n    {{ let value: ::core::primitive::{ty} = {name}; ::core::assert!(value as ::core::primitive::u128 == {number}u128, {message:?}); }}\n"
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
    match expression {
        syn::Expr::Lit(syn::ExprLit {
            attrs,
            lit: syn::Lit::Int(_),
            ..
        }) if attrs.is_empty() => {}
        syn::Expr::Path(path)
            if path.attrs.is_empty() && path.qself.is_none() && path.path.get_ident().is_some() => {
        }
        _ => return None,
    }
    let start = position(expression.span());
    let end = expression.span().byte_range().end;
    let prefix = format!("{{ let value: ::core::primitive::{ty} = ");
    let suffix = format!(
        "; ::core::assert!(value as ::core::primitive::u128 == {number}u128, {message:?}); value }}"
    );
    Some(vec![(start..start, prefix), (end..end, suffix)])
}
