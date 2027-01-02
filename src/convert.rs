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
    pub code: &'static str,
    pub message: String,
    pub suggestion: Option<String>,
}

/// Maps a stable UnRattle diagnostic rule code (`URxxxx`) to its machine-readable category.
pub fn diagnostic_category(code: &str) -> &'static str {
    let bytes = code.as_bytes();
    if bytes.len() == 6 && bytes[0] == b'U' && bytes[1] == b'R' {
        match (bytes[2], bytes[3]) {
            (b'1', b'0') => return "dialect",
            (b'2', b'0') => return "proof",
            (b'2', b'1') => return "contract",
            (b'3', b'0') => return "unsafe",
            (b'3', b'1') => return "async",
            (b'3', b'2') => return "syntax",
            (b'4', b'0') => return "module",
            (b'5', b'0') => return "build",
            (b'5', b'1') => return "attribute",
            _ => {}
        }
    }
    "syntax"
}

impl Finding {
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn at_line(
        source: Option<&str>,
        lines: Option<&LineIndex>,
        line: usize,
        col: Option<usize>,
        disposition: Disposition,
        code: &'static str,
        message: String,
        suggestion: Option<String>,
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
            code,
            message,
            suggestion,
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

struct Functions<'a> {
    fns: Vec<&'a syn::ItemFn>,
    definitions: Vec<String>,
    /// Byte offset of `dyn` token + trait name, converted via `LineIndex` so
    /// multi-byte characters masked on the same line never skew columns.
    object_offsets: Vec<(usize, String)>,
    collect_fns: bool,
    collect_traits: bool,
    collect_objects: bool,
    check_main_ref: bool,
    references_main: bool,
}

impl<'a> Visit<'a> for Functions<'a> {
    fn visit_item_fn(&mut self, function: &'a syn::ItemFn) {
        if self.collect_fns {
            self.fns.push(function);
        }
        visit::visit_item_fn(self, function);
    }

    fn visit_item_trait(&mut self, item: &'a syn::ItemTrait) {
        if self.collect_traits
            && item.items.iter().any(|member| {
                let syn::TraitItem::Fn(method) = member else {
                    return false;
                };
                if method.sig.asyncness.is_none() {
                    return false;
                }
                // A method excluded from the vtable cannot break dyn compatibility.
                let self_sized = method
                    .sig
                    .generics
                    .where_clause
                    .iter()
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
            })
        {
            self.definitions.push(item.ident.to_string());
        }
        visit::visit_item_trait(self, item);
    }

    fn visit_type_trait_object(&mut self, object: &'a syn::TypeTraitObject) {
        if self.collect_objects
            && let Some(ref token) = object.dyn_token
        {
            let offset = token.span.byte_range().start;
            for bound in &object.bounds {
                if let syn::TypeParamBound::Trait(t) = bound {
                    self.object_offsets
                        .push((offset, t.path.segments.last().unwrap().ident.to_string()));
                }
            }
        }
        visit::visit_type_trait_object(self, object);
    }

    fn visit_expr_path(&mut self, node: &'a syn::ExprPath) {
        if self.check_main_ref
            && !self.references_main
            && node
                .path
                .segments
                .last()
                .is_some_and(|seg| seg.ident == "main")
        {
            self.references_main = true;
        }
        visit::visit_expr_path(self, node);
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
        // Non-ASCII out-of-line declarations only, in source order.
        declaration: Range<usize>,
        guard: crate::project::CfgExpr,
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
        guard: crate::project::CfgExpr,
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
    /// True when `rust` is byte-identical to the BOM-stripped input source.
    pub(crate) unchanged_source: bool,
    /// One-based output lines indexed by zero-based source line. Empty for identity.
    pub(crate) output_lines: Vec<usize>,
    pub main: bool,
    pub findings: Vec<Finding>,
    /// Out-of-line `mod name;` declarations: line and module path below this file.
    pub modules: Vec<(usize, Vec<String>)>,
    pub(crate) module_refs: Vec<ModuleRef>,
}

/// Safe upper bound on syntax nesting depth (delimiters, nested generics, and
/// consecutive unary prefix operators) before invoking recursive `syn` parsing.
/// Matches `rustc`'s default recursion limit and prevents stack overflows on
/// both native worker threads and 32-bit WebAssembly.
const MAX_SYNTAX_NESTING_DEPTH: usize = 128;

#[derive(Clone, Copy)]
struct Token {
    start: u32,
    end: u32,
}

impl Token {
    #[inline]
    fn start(self) -> usize {
        self.start as usize
    }

    #[inline]
    fn end(self) -> usize {
        self.end as usize
    }

    #[inline]
    fn text(self, source: &str) -> &str {
        &source[self.start as usize..self.end as usize]
    }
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

/// Returns true only when `rest` begins with a raw C-string literal (`cr"..."`
/// or `cr#+"..."#+`), avoiding mis-lexing tokens like `cr#ident` inside macros.
#[inline]
fn is_raw_c_str_start(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    if bytes.len() < 3 || bytes[0] != b'c' || bytes[1] != b'r' {
        return false;
    }
    let mut i = 2;
    while i < bytes.len() && bytes[i] == b'#' {
        i += 1;
    }
    bytes.get(i) == Some(&b'"')
}

/// Returns `1` when `rest` starts with a Rust 2021+ C-string literal (`c"..."`
/// or `cr#*"..."#*`) so `rustc_lexer` 0.1.0 lexes the full literal as one token.
#[inline]
fn c_str_prefix_len(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'c' && bytes[1] == b'"' {
        1
    } else {
        usize::from(is_raw_c_str_start(rest))
    }
}

/// Returns the byte length of a Rust 2021+ raw lifetime (`'r#<ident>`) when
/// `rest` starts with one, preventing `rustc_lexer` 0.1.0 from splitting it
/// into `'r`, `#`, and a keyword like `unsafe` or `ghost`.
#[inline]
fn raw_lifetime_len(rest: &str) -> Option<usize> {
    let after = rest.strip_prefix("'r#")?;
    let mut chars = after.chars();
    let first = chars.next()?;
    if !rustc_lexer::is_id_start(first) {
        return None;
    }
    let mut len = 3 + first.len_utf8();
    for ch in chars {
        if rustc_lexer::is_id_continue(ch) {
            len += ch.len_utf8();
        } else {
            break;
        }
    }
    // A trailing `'` would be an invalid char literal, not a lifetime.
    if rest.as_bytes().get(len) == Some(&b'\'') {
        return None;
    }
    Some(len)
}

#[inline]
fn next_token_raw(source: &str, offset: &mut usize) -> Option<(TokenKind, usize, usize)> {
    if *offset >= source.len() {
        return None;
    }
    let start = *offset;
    let rest = &source[start..];
    let first = rest.as_bytes()[0];
    if first == b'\''
        && let Some(len) = raw_lifetime_len(rest)
    {
        let end = start + len;
        *offset = end;
        return Some((
            TokenKind::Lifetime {
                starts_with_number: false,
            },
            start,
            end,
        ));
    }
    let c_prefix = if first == b'c' {
        c_str_prefix_len(rest)
    } else {
        0
    };
    let tok = rustc_lexer::first_token(&rest[c_prefix..]);
    let end = start + tok.len + c_prefix;
    *offset = end;
    Some((tok.kind, start, end))
}

#[inline]
fn is_primitive_type_ident(ident: &str) -> bool {
    matches!(
        ident,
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
            | "f32"
            | "f64"
            | "bool"
            | "char"
            | "str"
    )
}

#[derive(Clone, Copy)]
struct DepthScalars {
    delim_depth: usize,
    prefix_chain: usize,
    arrow_chain: usize,
    arrow_base_depth: usize,
    type_def_braces: u128,
    pending_type_def: bool,
    in_type_context: bool,
    in_type_alias: bool,
    in_as_type: bool,
    as_delim: usize,
    in_let_decl: bool,
    let_delim: usize,
    pending_fn_params: bool,
    in_fn_params: bool,
    fn_params_delim: usize,
    in_closure_params: bool,
    closure_param_delim: usize,
    or_started_after_expr: bool,
    dot_started_after_expr: bool,
    prev_was_else: bool,
    skip_next_lt: bool,
    prev_kind: TokenKind,
    prev2_kind: TokenKind,
    prev_end: usize,
    prev_was_expr_end: bool,
    prev_was_prim_ident: bool,
    overflow: Option<(usize, usize)>,
    saw_async: bool,
    saw_send_or_spawn: bool,
    saw_trait: bool,
    saw_dyn: bool,
}

#[derive(Clone, Copy)]
struct AngleEntry {
    delim: usize,
    saved_in_type_context: bool,
    saved_in_as_type: bool,
    saved_as_delim: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExprTailKind {
    ClosureOrJump,
    Range,
    Assign,
    AtPat,
}

#[derive(Clone, Copy)]
struct DepthSnapshot {
    scalars: DepthScalars,
    angle_len: usize,
    expr_tail_len: usize,
    else_if_len: usize,
}

struct DepthTracker {
    s: DepthScalars,
    angle_stack: Vec<AngleEntry>,
    expr_tail_stack: Vec<(usize, ExprTailKind)>,
    else_if_stack: Vec<usize>,
}

impl DepthTracker {
    fn new() -> Self {
        Self {
            s: DepthScalars {
                delim_depth: 0,
                prefix_chain: 0,
                arrow_chain: 0,
                arrow_base_depth: 0,
                type_def_braces: 0,
                pending_type_def: false,
                in_type_context: false,
                in_type_alias: false,
                in_as_type: false,
                as_delim: 0,
                in_let_decl: false,
                let_delim: 0,
                pending_fn_params: false,
                in_fn_params: false,
                fn_params_delim: 0,
                in_closure_params: false,
                closure_param_delim: 0,
                or_started_after_expr: false,
                dot_started_after_expr: false,
                prev_was_else: false,
                skip_next_lt: false,
                prev_kind: TokenKind::Unknown,
                prev2_kind: TokenKind::Unknown,
                prev_end: 0,
                prev_was_expr_end: false,
                prev_was_prim_ident: false,
                overflow: None,
                saw_async: false,
                saw_send_or_spawn: false,
                saw_trait: false,
                saw_dyn: false,
            },
            angle_stack: Vec::new(),
            expr_tail_stack: Vec::new(),
            else_if_stack: Vec::new(),
        }
    }

    #[inline]
    fn snapshot(&self) -> DepthSnapshot {
        DepthSnapshot {
            scalars: self.s,
            angle_len: self.angle_stack.len(),
            expr_tail_len: self.expr_tail_stack.len(),
            else_if_len: self.else_if_stack.len(),
        }
    }

    #[inline]
    fn rollback(&mut self, snap: DepthSnapshot) {
        self.s = snap.scalars;
        self.angle_stack.truncate(snap.angle_len);
        self.expr_tail_stack.truncate(snap.expr_tail_len);
        self.else_if_stack.truncate(snap.else_if_len);
    }

    #[inline]
    fn delim_depth(&self) -> usize {
        self.s.delim_depth
    }

    #[inline]
    fn overflow(&self) -> Option<(usize, usize)> {
        self.s.overflow
    }

    #[inline]
    fn in_type_def_brace(&self) -> bool {
        self.s.delim_depth > 0
            && self.s.delim_depth < 128
            && ((self.s.type_def_braces >> self.s.delim_depth) & 1) != 0
    }

    fn observe(&mut self, source: &str, kind: TokenKind, start: usize, end: usize) {
        let in_type_def_brace = self.in_type_def_brace();
        let s = &mut self.s;
        let is_arrow_gt =
            kind == TokenKind::Gt && s.prev_kind == TokenKind::Minus && s.prev_end == start;
        let is_fat_arrow =
            kind == TokenKind::Gt && s.prev_kind == TokenKind::Eq && s.prev_end == start;

        // Track recursive prefix/alternating syntax chains (`&mut`, `&'a`, `*const`,
        // `*mut`, `return`, `break`, `||`, `|params|`, `!`, `-`, `else if`).
        let is_else_ident = kind == TokenKind::Ident && &source[start..end] == "else";
        if s.prev_kind == TokenKind::CloseBrace && !is_else_ident && kind != TokenKind::OpenBrace {
            while self
                .else_if_stack
                .last()
                .is_some_and(|&d| d >= s.delim_depth)
            {
                self.else_if_stack.pop();
            }
        }

        let mut next_expr_end = false;
        let mut next_prim_ident = false;
        let mut next_was_else = false;

        match kind {
            TokenKind::And | TokenKind::Star | TokenKind::Not | TokenKind::Minus => {
                if !s.in_closure_params {
                    s.prefix_chain += 1;
                }
            }
            TokenKind::Lifetime { .. } => {
                // Lifetimes like `&'a` or `break 'a` continue an active prefix chain.
            }
            TokenKind::Ident => {
                let text = &source[start..end];
                next_prim_ident = is_primitive_type_ident(text);
                next_was_else = text == "else";
                let continues_prefix = matches!(
                    text,
                    "mut"
                        | "const"
                        | "raw"
                        | "ref"
                        | "move"
                        | "static"
                        | "async"
                        | "unsafe"
                        | "extern"
                );
                if text == "if" && s.prev_was_else {
                    self.else_if_stack.push(s.delim_depth);
                }
                if matches!(text, "return" | "break") {
                    self.expr_tail_stack
                        .push((s.delim_depth, ExprTailKind::ClosureOrJump));
                } else if !s.in_closure_params && !continues_prefix {
                    s.prefix_chain = 0;
                }
                next_expr_end = !matches!(
                    text,
                    "move"
                        | "async"
                        | "static"
                        | "return"
                        | "break"
                        | "else"
                        | "in"
                        | "match"
                        | "if"
                        | "while"
                        | "for"
                        | "let"
                        | "ref"
                        | "mut"
                        | "const"
                        | "unsafe"
                        | "pub"
                        | "as"
                        | "where"
                        | "type"
                        | "struct"
                        | "enum"
                        | "union"
                        | "trait"
                        | "impl"
                        | "fn"
                        | "dyn"
                );
            }
            TokenKind::RawIdent | TokenKind::Literal { .. } => {
                if !s.in_closure_params {
                    s.prefix_chain = 0;
                }
                next_expr_end = true;
            }
            TokenKind::Or => {
                let is_double_or = s.prev_kind == TokenKind::Or && s.prev_end == start;
                if s.in_closure_params && s.delim_depth == s.closure_param_delim {
                    // Closing `|` of `|params|` (or second `|` of empty `||` closure).
                    s.in_closure_params = false;
                    s.in_type_context = false;
                    s.in_as_type = false;
                    self.expr_tail_stack
                        .push((s.delim_depth, ExprTailKind::ClosureOrJump));
                } else if is_double_or {
                    // Boolean `||` when preceded by an expression; empty closure `||` otherwise.
                    s.in_closure_params = false;
                    if !s.or_started_after_expr {
                        self.expr_tail_stack
                            .push((s.delim_depth, ExprTailKind::ClosureOrJump));
                    } else {
                        s.prefix_chain = 0;
                    }
                } else if !s.in_closure_params && !s.prev_was_expr_end {
                    s.in_closure_params = true;
                    s.closure_param_delim = s.delim_depth;
                    s.or_started_after_expr = false;
                } else if !s.in_closure_params {
                    s.or_started_after_expr = true;
                    s.prefix_chain = 0;
                    // Single `|` after an expression/pattern (e.g. `0..=1 | 2..=3` or `a @ 1 | b @ 2`)
                    // closes any open range or `@` subpattern tail at the current delimiter depth.
                    while self.expr_tail_stack.last().is_some_and(|&(d, k)| {
                        d >= s.delim_depth && matches!(k, ExprTailKind::Range | ExprTailKind::AtPat)
                    }) {
                        self.expr_tail_stack.pop();
                    }
                }
            }
            TokenKind::Gt if is_arrow_gt => {
                // `->` is a return arrow, not a unary minus prefix.
                if !s.in_closure_params {
                    s.prefix_chain = s.prefix_chain.saturating_sub(1);
                }
            }
            _ => {
                if !s.in_closure_params {
                    s.prefix_chain = 0;
                }
                next_expr_end = matches!(
                    kind,
                    TokenKind::CloseParen
                        | TokenKind::CloseBracket
                        | TokenKind::CloseBrace
                        | TokenKind::Question
                );
            }
        }

        // Track delimiters, generic angle-brackets, and chained `->` return types.
        match kind {
            TokenKind::OpenParen => {
                s.delim_depth += 1;
                if s.pending_fn_params {
                    s.pending_fn_params = false;
                    s.in_fn_params = true;
                    s.fn_params_delim = s.delim_depth;
                }
            }
            TokenKind::OpenBracket => {
                s.delim_depth += 1;
            }
            TokenKind::OpenBrace => {
                let keep_outer_angles = matches!(
                    s.prev_kind,
                    TokenKind::Lt | TokenKind::Comma | TokenKind::Eq
                );
                s.delim_depth += 1;
                if s.delim_depth < 128 {
                    if s.pending_type_def {
                        s.type_def_braces |= 1u128 << s.delim_depth;
                    } else {
                        s.type_def_braces &= !(1u128 << s.delim_depth);
                    }
                }
                s.pending_type_def = false;
                s.pending_fn_params = false;
                s.in_type_context = false;
                s.in_type_alias = false;
                s.in_as_type = false;
                s.in_let_decl = false;
                s.in_closure_params = false;
                s.arrow_chain = 0;
                if !keep_outer_angles {
                    while self
                        .angle_stack
                        .last()
                        .is_some_and(|e| e.delim >= s.delim_depth - 1)
                    {
                        self.angle_stack.pop();
                    }
                }
                while self
                    .expr_tail_stack
                    .last()
                    .is_some_and(|&(d, _)| d >= s.delim_depth - 1)
                {
                    self.expr_tail_stack.pop();
                }
            }
            TokenKind::CloseParen | TokenKind::CloseBracket => {
                s.delim_depth = s.delim_depth.saturating_sub(1);
                while self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim > s.delim_depth)
                {
                    self.angle_stack.pop();
                }
                while self
                    .expr_tail_stack
                    .last()
                    .is_some_and(|&(d, _)| d > s.delim_depth)
                {
                    self.expr_tail_stack.pop();
                }
                while self
                    .else_if_stack
                    .last()
                    .is_some_and(|&d| d > s.delim_depth)
                {
                    self.else_if_stack.pop();
                }
                if s.in_as_type && s.delim_depth < s.as_delim {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
                if s.in_fn_params && s.delim_depth < s.fn_params_delim {
                    s.in_fn_params = false;
                    s.in_type_context = false;
                }
                if s.in_closure_params && s.delim_depth < s.closure_param_delim {
                    s.in_closure_params = false;
                    s.in_type_context = false;
                }
                if s.arrow_chain > 0 && s.delim_depth < s.arrow_base_depth {
                    s.arrow_chain = 0;
                }
            }
            TokenKind::CloseBrace => {
                if s.delim_depth < 128 {
                    s.type_def_braces &= !(1u128 << s.delim_depth);
                }
                s.delim_depth = s.delim_depth.saturating_sub(1);
                s.pending_type_def = false;
                s.pending_fn_params = false;
                s.in_type_context = false;
                s.in_type_alias = false;
                s.in_as_type = false;
                s.in_let_decl = false;
                s.in_closure_params = false;
                s.arrow_chain = 0;
                while self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim > s.delim_depth)
                {
                    self.angle_stack.pop();
                }
                while self
                    .expr_tail_stack
                    .last()
                    .is_some_and(|&(d, _)| d > s.delim_depth)
                {
                    self.expr_tail_stack.pop();
                }
                while self
                    .else_if_stack
                    .last()
                    .is_some_and(|&d| d > s.delim_depth)
                {
                    self.else_if_stack.pop();
                }
            }
            TokenKind::Semi => {
                s.pending_type_def = false;
                s.pending_fn_params = false;
                s.in_type_context = false;
                s.in_type_alias = false;
                s.in_as_type = false;
                s.in_let_decl = false;
                s.in_fn_params = false;
                s.in_closure_params = false;
                s.arrow_chain = 0;
                while self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim >= s.delim_depth)
                {
                    self.angle_stack.pop();
                }
                while self
                    .expr_tail_stack
                    .last()
                    .is_some_and(|&(d, _)| d >= s.delim_depth)
                {
                    self.expr_tail_stack.pop();
                }
                while self
                    .else_if_stack
                    .last()
                    .is_some_and(|&d| d >= s.delim_depth)
                {
                    self.else_if_stack.pop();
                }
            }
            TokenKind::Comma => {
                let in_open_angle = self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim == s.delim_depth);
                if s.in_as_type && s.delim_depth <= s.as_delim && !in_open_angle {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
                if s.arrow_chain > 0 && s.delim_depth <= s.arrow_base_depth && !in_open_angle {
                    s.arrow_chain = 0;
                }
                while self
                    .expr_tail_stack
                    .last()
                    .is_some_and(|&(d, _)| d >= s.delim_depth)
                {
                    self.expr_tail_stack.pop();
                }
                while self
                    .else_if_stack
                    .last()
                    .is_some_and(|&d| d >= s.delim_depth)
                {
                    self.else_if_stack.pop();
                }
            }
            TokenKind::Lt => {
                if s.skip_next_lt {
                    s.skip_next_lt = false;
                } else {
                    let next_byte = source.as_bytes().get(end).copied();
                    if next_byte == Some(b'=') {
                        // `<=` comparison operator.
                        if s.in_as_type && s.delim_depth <= s.as_delim {
                            s.in_as_type = false;
                            s.in_type_context = false;
                        }
                    } else if next_byte == Some(b'<') && s.prev_was_expr_end {
                        // `<<` left-shift operator after an expression.
                        s.skip_next_lt = true;
                        if s.in_as_type && s.delim_depth <= s.as_delim {
                            s.in_as_type = false;
                            s.in_type_context = false;
                        }
                    } else {
                        let is_turbofish =
                            s.prev_kind == TokenKind::Colon && s.prev2_kind == TokenKind::Colon;
                        let after_ident =
                            matches!(s.prev_kind, TokenKind::Ident | TokenKind::RawIdent)
                                && !(s.in_as_type && s.prev_was_prim_ident);
                        let in_open_angle = self
                            .angle_stack
                            .last()
                            .is_some_and(|e| e.delim == s.delim_depth);
                        let is_qself_or_prefix_angle = !s.prev_was_expr_end;
                        if is_turbofish
                            || is_qself_or_prefix_angle
                            || ((s.in_type_context || in_open_angle) && after_ident)
                            || (s.in_type_context && s.prev_kind == TokenKind::Lt)
                        {
                            self.angle_stack.push(AngleEntry {
                                delim: s.delim_depth,
                                saved_in_type_context: s.in_type_context,
                                saved_in_as_type: s.in_as_type,
                                saved_as_delim: s.as_delim,
                            });
                            if is_qself_or_prefix_angle {
                                s.in_type_context = true;
                            }
                        } else if s.in_as_type && s.delim_depth <= s.as_delim && !in_open_angle {
                            // `<` comparison after an `as Type` cast (e.g. `p as *const Vec<u8> < q`).
                            s.in_as_type = false;
                            s.in_type_context = false;
                        }
                    }
                }
            }
            TokenKind::Gt => {
                if is_arrow_gt {
                    if s.arrow_chain == 0 {
                        s.arrow_base_depth = s.delim_depth;
                    }
                    s.arrow_chain += 1;
                    s.in_type_context = true;
                } else if is_fat_arrow {
                    s.in_type_context = false;
                    s.in_as_type = false;
                    s.arrow_chain = 0;
                    while self
                        .angle_stack
                        .last()
                        .is_some_and(|e| e.delim >= s.delim_depth)
                    {
                        self.angle_stack.pop();
                    }
                    while self
                        .expr_tail_stack
                        .last()
                        .is_some_and(|&(d, _)| d >= s.delim_depth)
                    {
                        self.expr_tail_stack.pop();
                    }
                } else if self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim == s.delim_depth)
                    && let Some(entry) = self.angle_stack.pop()
                {
                    s.in_type_context = entry.saved_in_type_context;
                    s.in_as_type = entry.saved_in_as_type;
                    s.as_delim = entry.saved_as_delim;
                    // Closing a generic argument list (`Alias<u8>`, `*const Vec<u8>`, `foo::<T>`)
                    // completes an operand/type so a following `*`, `&`, `|`, or `<` is parsed as
                    // a binary operator rather than a prefix/type/closure opener.
                    next_expr_end = true;
                } else if s.in_as_type && s.delim_depth <= s.as_delim {
                    // `>` / `>=` / `>>` comparison or shift ends an `as Type` cast.
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
            }
            TokenKind::Dot => {
                // Only prefix `..` / `..=` range expressions (without an expression LHS)
                // can chain right-recursively in `syn`; infix `0..=1` ranges are non-associative.
                if s.prev_kind == TokenKind::Dot && s.prev_end == start {
                    if !s.dot_started_after_expr {
                        self.expr_tail_stack
                            .push((s.delim_depth, ExprTailKind::Range));
                    }
                } else {
                    s.dot_started_after_expr = s.prev_was_expr_end;
                }
            }
            TokenKind::At => {
                // Track chained `@` subpatterns (`a @ b @ c`), which `syn::Pat::parse_single`
                // parses right-recursively.
                self.expr_tail_stack
                    .push((s.delim_depth, ExprTailKind::AtPat));
            }
            TokenKind::Eq => {
                let next_byte = source.as_bytes().get(end).copied();
                let is_non_assign_eq = next_byte == Some(b'=')
                    || next_byte == Some(b'>')
                    || (s.prev_kind == TokenKind::Eq && s.prev_end == start)
                    || (s.prev_kind == TokenKind::Not && s.prev_end == start)
                    || (s.prev_kind == TokenKind::Lt
                        && s.prev_end == start
                        && s.prev2_kind != TokenKind::Lt)
                    || (s.prev_kind == TokenKind::Gt
                        && s.prev_end == start
                        && s.prev2_kind != TokenKind::Gt)
                    || (s.prev_kind == TokenKind::Dot && s.prev_end == start);
                let in_open_angle = self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim == s.delim_depth);
                let is_let_binding_eq = s.in_let_decl && s.delim_depth == s.let_delim;
                if !is_non_assign_eq && !in_open_angle {
                    // `=` ends the LHS pattern of `let pat = expr` / `if let pat = expr`.
                    while self
                        .expr_tail_stack
                        .last()
                        .is_some_and(|&(d, k)| d >= s.delim_depth && k == ExprTailKind::AtPat)
                    {
                        self.expr_tail_stack.pop();
                    }
                }
                if !is_non_assign_eq && !in_open_angle && !s.in_type_alias && !is_let_binding_eq {
                    self.expr_tail_stack
                        .push((s.delim_depth, ExprTailKind::Assign));
                }
                if !s.in_type_alias && !in_open_angle {
                    s.in_type_context = false;
                    s.in_as_type = false;
                    if is_let_binding_eq {
                        s.in_let_decl = false;
                    }
                    s.arrow_chain = 0;
                }
            }
            TokenKind::And if s.prev_kind == TokenKind::And && s.prev_end == start => {
                if s.in_as_type && s.delim_depth <= s.as_delim {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
            }
            TokenKind::Or if s.prev_kind == TokenKind::Or && s.prev_end == start => {
                if s.in_as_type && s.delim_depth <= s.as_delim {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
            }
            TokenKind::Plus | TokenKind::Slash | TokenKind::Percent | TokenKind::Caret => {
                let in_open_angle = self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim == s.delim_depth);
                if s.in_as_type && s.delim_depth <= s.as_delim && !in_open_angle {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
            }
            TokenKind::Minus => {
                let next_byte = source.as_bytes().get(end).copied();
                let in_open_angle = self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim == s.delim_depth);
                if next_byte != Some(b'>')
                    && s.in_as_type
                    && s.delim_depth <= s.as_delim
                    && !in_open_angle
                {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
            }
            TokenKind::Star | TokenKind::And | TokenKind::Or => {
                let in_open_angle = self
                    .angle_stack
                    .last()
                    .is_some_and(|e| e.delim == s.delim_depth);
                if s.prev_was_expr_end
                    && s.in_as_type
                    && s.delim_depth <= s.as_delim
                    && !in_open_angle
                {
                    s.in_as_type = false;
                    s.in_type_context = false;
                }
            }
            TokenKind::Colon => {
                let is_double_colon = s.prev_kind == TokenKind::Colon && s.prev_end == start;
                if !is_double_colon {
                    // `:` ends a typed pattern (`let a @ _: T` or `fn f(a @ _: T)`).
                    while self
                        .expr_tail_stack
                        .last()
                        .is_some_and(|&(d, k)| d >= s.delim_depth && k == ExprTailKind::AtPat)
                    {
                        self.expr_tail_stack.pop();
                    }
                }
                if !is_double_colon
                    && (in_type_def_brace
                        || s.in_let_decl
                        || s.in_fn_params
                        || s.in_closure_params
                        || s.in_type_context
                        || self
                            .angle_stack
                            .last()
                            .is_some_and(|e| e.delim == s.delim_depth))
                {
                    s.in_type_context = true;
                }
            }
            TokenKind::Ident => match &source[start..end] {
                "type" => {
                    s.in_type_alias = true;
                    s.in_type_context = true;
                }
                "struct" | "enum" | "union" => {
                    s.pending_type_def = true;
                    s.in_type_context = true;
                }
                "in" => {
                    while self
                        .expr_tail_stack
                        .last()
                        .is_some_and(|&(d, k)| d >= s.delim_depth && k == ExprTailKind::AtPat)
                    {
                        self.expr_tail_stack.pop();
                    }
                }
                "let" | "const" | "static" => {
                    s.in_let_decl = true;
                    s.let_delim = s.delim_depth;
                }
                "fn" => {
                    s.pending_fn_params = true;
                    s.in_type_context = true;
                }
                "as" => {
                    s.in_as_type = true;
                    s.as_delim = s.delim_depth;
                    s.in_type_context = true;
                }
                "impl" | "where" => {
                    s.in_type_context = true;
                }
                "trait" => {
                    s.saw_trait = true;
                    s.in_type_context = true;
                }
                "dyn" => {
                    s.saw_dyn = true;
                    s.in_type_context = true;
                }
                "async" => s.saw_async = true,
                "Send" | "spawn" => s.saw_send_or_spawn = true,
                _ => {}
            },
            _ => {}
        }

        let total = s.delim_depth
            + self.angle_stack.len()
            + self.expr_tail_stack.len()
            + self.else_if_stack.len()
            + s.prefix_chain
            + s.arrow_chain;
        if s.overflow.is_none() && total > MAX_SYNTAX_NESTING_DEPTH {
            s.overflow = Some((start, total));
        }
        s.prev2_kind = s.prev_kind;
        s.prev_kind = kind;
        s.prev_end = end;
        s.prev_was_expr_end = next_expr_end;
        s.prev_was_prim_ident = next_prim_ident;
        s.prev_was_else = next_was_else;
    }
}

#[inline]
fn skip_shebang(source: &str) -> usize {
    if let Some(rest) = source.strip_prefix("#!") {
        let first = rustc_lexer::tokenize(rest).find(|token| !trivia(token.kind));
        if first.is_none_or(|token| token.kind != TokenKind::OpenBracket) {
            return source.find('\n').unwrap_or(source.len());
        }
    }
    0
}

/// Masks a leading shebang line with ASCII spaces (preserving 1:1 UTF-8 byte
/// offsets) so `syn::parse_file` spans align identically with `source`.
fn mask_shebang(source: &str) -> Option<String> {
    let shebang_end = skip_shebang(source);
    if shebang_end == 0 {
        return None;
    }
    let mut masked = None;
    mask_lazy(&mut masked, source, 0..shebang_end);
    masked.map(|b| String::from_utf8(b).expect("mask preserves UTF-8"))
}

#[inline]
fn next_non_trivia(source: &str, offset: &mut usize) -> Option<(TokenKind, usize, usize)> {
    loop {
        // Skip the ASCII subset of Rust Pattern_White_Space without building
        // a lexer cursor. Non-ASCII whitespace still goes through rustc_lexer.
        let bytes = source.as_bytes();
        while matches!(bytes.get(*offset), Some(b' ' | b'\t'..=b'\r')) {
            *offset += 1;
        }
        let (kind, start, end) = next_token_raw(source, offset)?;
        if !trivia(kind) {
            return Some((kind, start, end));
        }
    }
}

fn collect_tokens(source: &str) -> Vec<Token> {
    let mut offset = skip_shebang(source);
    let mut tokens = Vec::with_capacity((source.len() / 5).max(16));
    while let Some((_, start, end)) = next_non_trivia(source, &mut offset) {
        tokens.push(Token {
            start: start as u32,
            end: end as u32,
        });
    }
    tokens
}

fn exceeds_nesting_limit(source: &str) -> bool {
    let mut offset = skip_shebang(source);
    let mut depth = DepthTracker::new();
    while let Some((kind, start, end)) = next_non_trivia(source, &mut offset) {
        depth.observe(source, kind, start, end);
        if depth.overflow().is_some() {
            return true;
        }
    }
    false
}

/// Fast lexical check for whether a `.rs` file contains a `#[path = "..."]` or
/// `#[cfg_attr(..., path = "...")]` pointing to a non-`.rs` path (e.g. a local
/// `.in` file or inline-module directory). Avoids redundant `syn::parse_file`
/// calls in the CLI when all `.rs` files in a directory are already loaded.
pub(crate) fn has_non_rs_path_attr(source: &str) -> bool {
    if !source.contains('#') || !source.contains("path") || !source.contains('"') {
        return false;
    }
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut offset = skip_shebang(source);
    let mut attr_depth = 0usize;
    let mut saw_path = false;
    let mut saw_eq = false;
    while let Some((kind, start, end)) = next_non_trivia(source, &mut offset) {
        if attr_depth == 0 {
            if kind == TokenKind::Pound {
                let mut peek = offset;
                if let Some((k1, _, _)) = next_non_trivia(source, &mut peek) {
                    let is_bracket = k1 == TokenKind::OpenBracket
                        || (k1 == TokenKind::Not
                            && next_non_trivia(source, &mut peek)
                                .is_some_and(|(k2, _, _)| k2 == TokenKind::OpenBracket));
                    if is_bracket {
                        offset = peek;
                        attr_depth = 1;
                        saw_path = false;
                        saw_eq = false;
                    }
                }
            }
            continue;
        }
        match kind {
            TokenKind::OpenBracket => attr_depth += 1,
            TokenKind::CloseBracket => {
                attr_depth -= 1;
                saw_path = false;
                saw_eq = false;
            }
            TokenKind::Ident if &source[start..end] == "path" => {
                saw_path = true;
                saw_eq = false;
            }
            TokenKind::Eq if saw_path => {
                saw_eq = true;
            }
            TokenKind::Literal { .. } if saw_eq => {
                let lit = &source[start..end];
                // Strip raw-string hashes and quotes to inspect the suffix.
                let inner = lit
                    .trim_start_matches(['r', '#'])
                    .trim_end_matches('#')
                    .trim_matches('"');
                if !inner.ends_with(".rs") {
                    return true;
                }
                saw_path = false;
                saw_eq = false;
            }
            _ => {
                saw_path = false;
                saw_eq = false;
            }
        }
    }
    false
}

fn trivia(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Whitespace | TokenKind::LineComment | TokenKind::BlockComment { .. }
    )
}

fn follows_contract_signature_candidates(
    source: &str,
    candidates: &[(usize, bool, usize)],
    last_arrow_at_depth: Option<usize>,
    cur_depth: usize,
    end: usize,
) -> bool {
    let mut closures_checked = 0usize;
    for &(depth, is_fn, start) in candidates.iter().rev() {
        if depth != cur_depth {
            continue;
        }
        if is_fn {
            let prefix = &source[start..end];
            return syn::parse_str::<syn::Signature>(prefix).is_ok();
        }
        // Only closures with an explicit `-> RetType` before `end` can take a contract clause.
        let Some(arrow_pos) = last_arrow_at_depth else {
            continue;
        };
        if start >= arrow_pos {
            continue;
        }
        closures_checked += 1;
        if closures_checked > 2 {
            break;
        }
        let prefix = &source[start..end];
        if syn::parse_str::<syn::ExprClosure>(&format!("{prefix} {{}}"))
            .is_ok_and(|closure| matches!(closure.output, syn::ReturnType::Type(..)))
        {
            return true;
        }
    }
    false
}

/// Delimiter matcher with zero-allocation fast path on normal code and an
/// automatic O(N) bracket table fallback to eliminate O(N^2) scans on
/// adversarial unclosed delimiters.
struct DelimMatcher {
    steps: usize,
    close_map: Option<Vec<u32>>,
}

impl DelimMatcher {
    fn new() -> Self {
        Self {
            steps: 0,
            close_map: None,
        }
    }

    fn build_map(source: &str, tokens: &[Token]) -> Vec<u32> {
        let mut map = vec![u32::MAX; tokens.len()];
        let mut parens = Vec::new();
        let mut brackets = Vec::new();
        let mut braces = Vec::new();
        for (i, tok) in tokens.iter().enumerate() {
            match tok.text(source) {
                "(" => parens.push(i),
                ")" => {
                    if let Some(open) = parens.pop() {
                        map[open] = i as u32;
                    }
                }
                "[" => brackets.push(i),
                "]" => {
                    if let Some(open) = brackets.pop() {
                        map[open] = i as u32;
                    }
                }
                "{" => braces.push(i),
                "}" => {
                    if let Some(open) = braces.pop() {
                        map[open] = i as u32;
                    }
                }
                _ => {}
            }
        }
        map
    }

    fn find_close(
        &mut self,
        source: &str,
        tokens: &[Token],
        start: usize,
        open: &str,
        close: &str,
    ) -> Option<usize> {
        if let Some(map) = &self.close_map {
            let target = *map.get(start)?;
            return (target != u32::MAX).then_some(target as usize);
        }
        let budget = tokens.len().saturating_mul(2).max(512);
        let mut depth = 0usize;
        for (i, token) in tokens.iter().enumerate().skip(start) {
            self.steps += 1;
            let text = token.text(source);
            if text == open {
                depth += 1;
            } else if text == close {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            if self.steps > budget {
                let map = Self::build_map(source, tokens);
                let target = map[start];
                self.close_map = Some(map);
                return (target != u32::MAX).then_some(target as usize);
            }
        }
        None
    }
}

struct LazyLines {
    inner: Option<LineIndex>,
}

impl LazyLines {
    fn new() -> Self {
        Self { inner: None }
    }

    #[inline]
    fn get(&mut self, source: &str) -> &LineIndex {
        self.inner.get_or_insert_with(|| LineIndex::new(source))
    }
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
        let col = if prefix.is_ascii() {
            prefix.len() + 1
        } else {
            prefix.chars().count() + 1
        };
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
        let lead = if raw.is_ascii() {
            raw.bytes().take_while(|&b| b.is_ascii_whitespace()).count()
        } else {
            raw.chars().take_while(|c| c.is_whitespace()).count()
        };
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
        let Some((end, _)) = trimmed.char_indices().nth(MAX_CHARS) else {
            return Some(crate::project::escape_display_path(trimmed));
        };
        let mut snippet = crate::project::escape_display_path(&trimmed[..end]);
        snippet.push('…');
        Some(snippet)
    }
}

#[inline(never)]
fn finding_owned(
    source: &str,
    lines: &LineIndex,
    offset: usize,
    disposition: Disposition,
    code: &'static str,
    message: String,
    suggestion: Option<String>,
) -> Finding {
    let (line, col) = lines.line_col_at(source, offset);
    Finding {
        output_line: None,
        line,
        col: Some(col),
        snippet: lines.snippet_at(source, line),
        disposition,
        code,
        message,
        suggestion,
    }
}

#[inline]
fn finding(
    source: &str,
    lines: &LineIndex,
    offset: usize,
    disposition: Disposition,
    code: &'static str,
    message: impl Into<String>,
    suggestion: impl Into<Option<String>>,
) -> Finding {
    finding_owned(
        source,
        lines,
        offset,
        disposition,
        code,
        message.into(),
        suggestion.into(),
    )
}

/// One nesting level inside a closure's explicit `-> Type`. `expr` levels hold
/// expressions or token trees (`{ .. }` const blocks, macro arguments, and the
/// length of `[T; len]` after its `;`), so `<` there is a comparison or shift
/// rather than a generic bracket.
#[derive(Clone, Copy)]
struct ReturnTypeLevel {
    expr: bool,
    angles: usize,
}

/// Scanner state between a closure's closing `|` and its body `{`.
#[derive(Default)]
struct ClosureHeader {
    pending_arrow: bool,
    /// Non-empty while scanning `-> Type`; level 0 is the return type itself.
    return_type: Vec<ReturnTypeLevel>,
}

/// What a token did to the closure header being scanned.
enum HeaderStep {
    /// Still inside the header.
    Continue,
    /// The token is the `{` that opens the closure body.
    OpensBody,
    /// The header ended before this token (single-expression closure, or the
    /// token cannot belong to a return type); the token belongs to the
    /// enclosing context.
    Ended,
}

impl ClosureHeader {
    fn step(&mut self, kind: TokenKind, start: usize, before: &DepthScalars) -> HeaderStep {
        let levels = self.return_type.len();
        let Some(top) = self.return_type.last_mut() else {
            return match kind {
                TokenKind::OpenBrace => HeaderStep::OpensBody,
                TokenKind::Gt if self.pending_arrow => {
                    self.return_type.push(ReturnTypeLevel {
                        expr: false,
                        angles: 0,
                    });
                    self.pending_arrow = false;
                    HeaderStep::Continue
                }
                TokenKind::Minus if !self.pending_arrow => {
                    self.pending_arrow = true;
                    HeaderStep::Continue
                }
                _ => HeaderStep::Ended,
            };
        };
        // `>` glued to `-` is the arrow of `Fn(u8) -> u8`, not a generic close.
        let arrow_gt = kind == TokenKind::Gt
            && before.prev_kind == TokenKind::Minus
            && before.prev_end == start;
        // `path!{ .. }` is a type macro's argument; `-> ! { .. }` is the never
        // type followed by the body.
        let macro_brace = before.prev_kind == TokenKind::Not
            && matches!(before.prev2_kind, TokenKind::Ident | TokenKind::RawIdent);
        match kind {
            TokenKind::OpenBrace if levels == 1 && top.angles == 0 && !macro_brace => {
                return HeaderStep::OpensBody;
            }
            TokenKind::Lt if !top.expr => top.angles += 1,
            TokenKind::Gt if !top.expr && !arrow_gt => top.angles = top.angles.saturating_sub(1),
            // `[T; len]`: the length after `;` is an expression.
            TokenKind::Semi if levels > 1 => top.expr = true,
            TokenKind::OpenParen | TokenKind::OpenBracket | TokenKind::OpenBrace => {
                self.return_type.push(ReturnTypeLevel {
                    expr: kind == TokenKind::OpenBrace,
                    angles: 0,
                });
            }
            TokenKind::CloseParen | TokenKind::CloseBracket | TokenKind::CloseBrace
                if levels > 1 =>
            {
                self.return_type.pop();
            }
            // Unbalanced close or `;` at the top: not a closure return type.
            TokenKind::CloseParen
            | TokenKind::CloseBracket
            | TokenKind::CloseBrace
            | TokenKind::Semi => return HeaderStep::Ended,
            _ => {}
        }
        HeaderStep::Continue
    }
}

/// rustc checks expression attributes by default, except at statement and
/// list boundaries. Exempt only the direct child, so nested operands still
/// pass through the gate (for example, f(block) vs f((block))).
#[derive(Default)]
struct ExpressionAttributes {
    offsets: Vec<usize>,
    closures: Vec<usize>,
    local_macros: Vec<proc_macro2::Ident>,
    // syn parses async/try bodies as plain Blocks without inner attributes.
    masked: Vec<(usize, usize)>,
    module_cfgs: Option<ModuleCfgScan>,
}

impl ExpressionAttributes {
    fn operand(&mut self, expr: &syn::Expr) {
        let plain_body = match expr {
            syn::Expr::Async(e) => Some(&e.block),
            syn::Expr::TryBlock(e) => Some(&e.block),
            syn::Expr::Block(e) if !self.masked.is_empty() => Some(&e.block),
            _ => None,
        };
        if let Some(block) = plain_body {
            let open = block.brace_token.span.open().byte_range().start;
            let first = self.masked.partition_point(|&(pos, _)| pos < open);
            for &(_, offset) in self.masked[first..]
                .iter()
                .take_while(|&&(pos, _)| pos == open)
            {
                self.offsets.push(offset);
            }
        }
        let attrs = match expr {
            syn::Expr::Block(block) => &block.attrs,
            syn::Expr::Unsafe(e) => &e.attrs,
            syn::Expr::Const(e) => &e.attrs,
            syn::Expr::Loop(body) => &body.attrs,
            syn::Expr::While(body) => &body.attrs,
            syn::Expr::ForLoop(body) => &body.attrs,
            syn::Expr::Match(body) => &body.attrs,
            _ => return,
        };
        for attr in attrs {
            if matches!(attr.style, syn::AttrStyle::Inner(_)) {
                self.offsets.push(attr.pound_token.span.byte_range().start);
            }
        }
    }
}

impl<'ast> Visit<'ast> for ExpressionAttributes {
    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        if let syn::Stmt::Expr(expr, _) = stmt {
            visit::visit_expr(self, expr);
        } else {
            visit::visit_stmt(self, stmt);
        }
    }

    fn visit_expr(&mut self, expr: &'ast syn::Expr) {
        if self.module_cfgs.is_none() {
            self.operand(expr);
        }
        visit::visit_expr(self, expr);
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        if self.module_cfgs.is_none() {
            let first = self.offsets.len();
            self.operand(&closure.body);
            self.closures.extend(self.offsets.drain(first..));
        }
        // Visit parameter and return types as well as nested statements.
        for arg in &closure.inputs {
            self.visit_pat(arg);
        }
        self.visit_return_type(&closure.output);
        visit::visit_expr(self, &closure.body);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        self.visit_expr(&call.func);
        for arg in &call.args {
            visit::visit_expr(self, arg);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        visit::visit_expr(self, &call.receiver);
        if let Some(args) = &call.turbofish {
            self.visit_angle_bracketed_generic_arguments(args);
        }
        for arg in &call.args {
            visit::visit_expr(self, arg);
        }
    }

    fn visit_expr_array(&mut self, array: &'ast syn::ExprArray) {
        for elem in &array.elems {
            visit::visit_expr(self, elem);
        }
    }

    fn visit_expr_tuple(&mut self, tuple: &'ast syn::ExprTuple) {
        for elem in &tuple.elems {
            visit::visit_expr(self, elem);
        }
    }

    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        if self.module_cfgs.is_none()
            && item.mac.path.is_ident("macro_rules")
            && let Some(name) = &item.ident
        {
            self.local_macros.push(name.clone());
        }
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if let Some(scan) = &mut self.module_cfgs {
            scan.inspect(module);
            visit::visit_item_mod(self, module);
            return;
        }
        // A macro_rules! binding normally ends at the closing module brace.
        // #[macro_use] extends its textual scope into the enclosing module.
        let saved = self.local_macros.len();
        visit::visit_item_mod(self, module);
        if !module
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("macro_use"))
        {
            self.local_macros.truncate(saved);
        }
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        let saved = self.local_macros.len();
        visit::visit_block(self, block);
        self.local_macros.truncate(saved);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        use syn::parse::Parser;
        if self.module_cfgs.is_some() {
            return;
        }
        // Only macros known to parse their inputs as expression fragments.
        // Arbitrary token consumers (including stringify! and macro_rules!)
        // can discard the block entirely. Keep them opaque.
        let Some(name) = mac.path.segments.last() else {
            return;
        };
        if mac.path.segments.len() == 1 && self.local_macros.contains(&name.ident) {
            return;
        }
        if mac.path.segments.len() > 1
            && !matches!(
                mac.path.segments[0].ident.to_string().as_str(),
                "std" | "core" | "alloc"
            )
        {
            return;
        }
        if name.ident == "matches" {
            // matches!(value, pattern [if guard] [,]) has two expression
            // positions. Parsing the pattern also handles nested commas and
            // or-patterns without treating their tokens as operands.
            let parse = |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
                let value = input.parse::<syn::Expr>()?;
                input.parse::<syn::Token![,]>()?;
                self.visit_expr(&value);
                syn::Pat::parse_multi_with_leading_vert(input)?;
                if input.peek(syn::Token![if]) {
                    input.parse::<syn::Token![if]>()?;
                    let guard = input.parse::<syn::Expr>()?;
                    self.visit_expr(&guard);
                }
                input.parse::<Option<syn::Token![,]>>()?;
                Ok(())
            };
            let _ = parse.parse2(mac.tokens.clone());
            return;
        }
        if name.ident == "vec" {
            // vec! expands into an array or a function call. Direct elements
            // are exempt in both cases, but their operands are still gated.
            let parse = |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
                while !input.is_empty() {
                    let value = input.parse::<syn::Expr>()?;
                    visit::visit_expr(self, &value);
                    if input.peek(syn::Token![;]) {
                        input.parse::<syn::Token![;]>()?;
                    } else if !input.is_empty() {
                        input.parse::<syn::Token![,]>()?;
                    }
                }
                Ok(())
            };
            let _ = parse.parse2(mac.tokens.clone());
            return;
        }
        if !matches!(
            name.ident.to_string().as_str(),
            "print"
                | "println"
                | "eprint"
                | "eprintln"
                | "format"
                | "format_args"
                | "write"
                | "writeln"
                | "panic"
                | "assert"
                | "assert_eq"
                | "assert_ne"
                | "debug_assert"
                | "debug_assert_eq"
                | "debug_assert_ne"
                | "dbg"
                | "concat"
                | "todo"
                | "unreachable"
                | "unimplemented"
        ) {
            return;
        }
        let args = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated;
        if let Ok(values) = args.parse2(mac.tokens.clone()) {
            for value in &values {
                self.visit_expr(value);
            }
        }
    }
}

/// Finds inner attributes that are directly inside a closure body. Rust stable
/// rejects these with E0658, while the token-based converter would otherwise
/// copy them through unchanged. The depth tracker deliberately handles trivia
/// and nested delimiters so `# ![...]` and comments are treated identically to
/// the compact spelling.
fn closure_inner_attribute_offsets(source: &str) -> Vec<usize> {
    let mut depth = DepthTracker::new();
    let mut offset = skip_shebang(source);
    // Headers being scanned, innermost last. After a closure's closing `|` the
    // next `{` (optionally after `-> Type`) opens its body. A closure inside a
    // return-type const expression (`-> [u8; { let g = || 1; 3 }]`) pushes its
    // own header, so it cannot clobber the outer closure's return type; once it
    // ends, the outer header resumes with the same token.
    let mut headers: Vec<ClosureHeader> = Vec::new();
    let mut suspended_params = Vec::new();
    let mut closure_bodies = Vec::new();
    let mut item_fn_pending = false;
    let mut item_fn_bodies = Vec::new();
    let mut attrs = Vec::new();
    while let Some((kind, start, end)) = next_non_trivia(source, &mut offset) {
        let before = depth.s;
        let mut opens_body = false;
        while let Some(header) = headers.last_mut() {
            match header.step(kind, start, &before) {
                HeaderStep::Continue => break,
                HeaderStep::OpensBody => {
                    headers.pop();
                    opens_body = true;
                    // An enclosing header (we are inside its return type)
                    // also sees this `{` as a nested level.
                    if let Some(outer) = headers.last_mut() {
                        outer.step(kind, start, &before);
                    }
                    break;
                }
                HeaderStep::Ended => {
                    headers.pop();
                }
            }
        }
        if kind == TokenKind::Pound && !closure_bodies.is_empty() {
            let mut probe = offset;
            let Some((TokenKind::Not, _, _)) = next_non_trivia(source, &mut probe) else {
                depth.observe(source, kind, start, end);
                continue;
            };
            if before.delim_depth == *closure_bodies.last().unwrap()
                && item_fn_bodies
                    .last()
                    .is_none_or(|depth| *depth <= *closure_bodies.last().unwrap())
            {
                attrs.push(start);
            }
        }
        let closes_params = kind == TokenKind::Or
            && before.in_closure_params
            && before.delim_depth == before.closure_param_delim;
        // Nested types can contain array semicolons, const expressions and
        // even more closures. Suspend the outer parameter list for the entire
        // delimiter pair so only its own closing pipe ends it.
        if before.in_closure_params
            && matches!(
                kind,
                TokenKind::OpenBrace | TokenKind::OpenParen | TokenKind::OpenBracket
            )
        {
            suspended_params.push((before.delim_depth, before.closure_param_delim));
        }
        depth.observe(source, kind, start, end);
        if matches!(
            kind,
            TokenKind::CloseBrace | TokenKind::CloseParen | TokenKind::CloseBracket
        ) && let Some(&(level, param_depth)) = suspended_params.last()
            && level == depth.s.delim_depth
        {
            suspended_params.pop();
            depth.s.in_closure_params = true;
            depth.s.closure_param_delim = param_depth;
        }
        if kind == TokenKind::Ident && &source[start..end] == "fn" {
            item_fn_pending = true;
        }
        if closes_params {
            headers.push(ClosureHeader::default());
        }
        if kind == TokenKind::OpenBrace {
            if item_fn_pending {
                item_fn_bodies.push(depth.s.delim_depth);
                item_fn_pending = false;
            }
            if opens_body {
                closure_bodies.push(depth.s.delim_depth);
            }
        } else if kind == TokenKind::CloseBrace {
            if item_fn_bodies.last() == Some(&before.delim_depth) {
                item_fn_bodies.pop();
            }
            if closure_bodies.last() == Some(&before.delim_depth) {
                closure_bodies.pop();
            }
        }
    }
    attrs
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

#[inline(never)]
fn sort_indices(n: usize, cmp: &mut dyn FnMut(usize, usize) -> std::cmp::Ordering) -> Vec<usize> {
    let mut src: Vec<usize> = (0..n).collect();
    let mut dst: Vec<usize> = vec![0; n];
    let mut width = 1usize;
    while width < n {
        let mut start = 0usize;
        while start < n {
            let mid = (start + width).min(n);
            let end = (start + width * 2).min(n);
            let mut l = start;
            let mut r = mid;
            let mut k = start;
            while l < mid && r < end {
                if cmp(src[l], src[r]) != std::cmp::Ordering::Greater {
                    dst[k] = src[l];
                    l += 1;
                } else {
                    dst[k] = src[r];
                    r += 1;
                }
                k += 1;
            }
            while l < mid {
                dst[k] = src[l];
                l += 1;
                k += 1;
            }
            while r < end {
                dst[k] = src[r];
                r += 1;
                k += 1;
            }
            start = end;
        }
        std::mem::swap(&mut src, &mut dst);
        width <<= 1;
    }
    src
}

/// Stable O(N log N) sort backed by a single non-generic merge-sort core,
/// avoiding per-type driftsort/ipnsort codegen bloat in WebAssembly while
/// staying O(N) zero-allocation when the slice is already sorted.
pub(crate) fn sort_by_stable<T>(
    slice: &mut [T],
    mut cmp: impl FnMut(&T, &T) -> std::cmp::Ordering,
) {
    let n = slice.len();
    if n <= 1 {
        return;
    }
    let mut sorted = true;
    for i in 1..n {
        if cmp(&slice[i - 1], &slice[i]) == std::cmp::Ordering::Greater {
            sorted = false;
            break;
        }
    }
    if sorted {
        return;
    }
    let mut order = sort_indices(n, &mut |a, b| cmp(&slice[a], &slice[b]));
    for i in 0..n {
        let mut cur = i;
        loop {
            let target = order[cur];
            order[cur] = cur;
            if target == i {
                break;
            }
            slice.swap(cur, target);
            cur = target;
        }
    }
}

fn remap_ranges(changes: &[(Range<usize>, String)], ranges: &mut [Range<usize>]) {
    if ranges.is_empty() {
        return;
    }
    sort_by_stable(ranges, |a, b| a.start.cmp(&b.start));
    remap_ordered(changes, ranges);
}

// Ranges must be non-overlapping and in source order.
fn remap_ordered<'a>(
    changes: &[(Range<usize>, String)],
    ranges: impl IntoIterator<Item = &'a mut Range<usize>>,
) {
    let mut ci = 0usize;
    let mut delta = 0isize;
    for r in ranges {
        while ci < changes.len() && changes[ci].0.end <= r.start && changes[ci].0.start < r.start {
            let (ref cr, ref rep) = changes[ci];
            delta += rep.len() as isize - (cr.end - cr.start) as isize;
            ci += 1;
        }
        let new_start = (r.start as isize + delta) as usize;
        while ci < changes.len() && changes[ci].0.end <= r.end && changes[ci].0.start < r.end {
            let (ref cr, ref rep) = changes[ci];
            delta += rep.len() as isize - (cr.end - cr.start) as isize;
            ci += 1;
        }
        let new_end = (r.end as isize + delta) as usize;
        *r = new_start..new_end;
    }
}

#[inline]
fn leading_ws_bytes(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if matches!(b, b' ' | b'\t' | b'\r' | b'\x0b' | b'\x0c') {
            i += 1;
        } else if b < 0x80 {
            return i;
        } else {
            return text.len() - text.trim_start().len();
        }
    }
    i
}

fn edit(
    source: &str,
    changes: &mut [(Range<usize>, String)],
    output_lines: &mut Vec<usize>,
    cached_lines: Option<&LineIndex>,
    edited_ranges: &mut [Range<usize>],
) -> String {
    if changes.is_empty() {
        return source.to_owned();
    }
    sort_by_stable(changes, |a, b| a.0.start.cmp(&b.0.start));
    remap_ranges(changes, edited_ranges);
    // Anchor each line at its first token. Insertions at that position precede
    // the token, while a multiline replacement maps its covered lines to its start.
    if changes.iter().any(|(range, replacement)| {
        replacement.contains('\n') || source[range.clone()].contains('\n')
    }) {
        let owned_index;
        let index = match cached_lines {
            Some(idx) => idx,
            None => {
                owned_index = LineIndex::new(source);
                &owned_index
            }
        };
        let mut mapped = Vec::with_capacity(index.starts.len());
        let mut offset = 0;
        let mut shift = 0;
        let mut edits = changes.iter().peekable();
        for (line, text) in source.split('\n').enumerate() {
            let anchor = offset + leading_ws_bytes(text);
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
        next_non_trivia(source, off).map(|(_, start, end)| &source[start..end])
    };
    while let Some(first) = next_tok(&mut offset) {
        if first != "#" {
            break;
        }
        if next_tok(&mut offset) != Some("!") || next_tok(&mut offset) != Some("[") {
            break;
        }
        let mut depth = 1usize;
        let mut count = 0usize;
        let mut matched = true;
        const EXPECTED: [&str; 4] = ["dialect", "(", "Rust", ")"];
        while let Some(tok) = next_tok(&mut offset) {
            match tok {
                "[" => {
                    depth += 1;
                    matched = false;
                }
                "]" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    matched = false;
                }
                _ => {
                    if matched && count < EXPECTED.len() && EXPECTED[count] == tok {
                        count += 1;
                    } else {
                        matched = false;
                    }
                }
            }
        }
        if depth != 0 {
            break;
        }
        if matched && count == EXPECTED.len() {
            return true;
        }
    }
    false
}

// Only simplify a final integer or plain name. Calls and more complex
// expressions can create temporaries whose drop order changes in tail position.
// Delete individual tokens so comments and source-line mappings survive.
fn numeric_tail_edits(source: &str, block: &syn::Block) -> Vec<Range<usize>> {
    let Some(syn::Stmt::Expr(expr, semi)) = block.stmts.last() else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    let mut tail = expr;
    if let syn::Expr::Return(ret) = tail {
        let Some(value) = ret.expr.as_deref().filter(|_| ret.attrs.is_empty()) else {
            return edits;
        };
        let keyword = ret.return_token.span.byte_range();
        let rest = &source[keyword.end..];
        edits.push(keyword.start..source.len() - rest.trim_start_matches([' ', '\t']).len());
        if let Some(token) = semi {
            edits.push(token.span.byte_range());
        }
        tail = value;
    } else if semi.is_some() {
        return edits;
    }
    while let syn::Expr::Paren(paren) = tail {
        if !paren.attrs.is_empty() {
            return Vec::new();
        }
        edits.push(paren.paren_token.span.open().byte_range());
        edits.push(paren.paren_token.span.close().byte_range());
        tail = &paren.expr;
    }
    match tail {
        syn::Expr::Lit(lit) if lit.attrs.is_empty() && matches!(lit.lit, syn::Lit::Int(_)) => edits,
        syn::Expr::Path(path)
            if path.attrs.is_empty() && path.qself.is_none() && path.path.get_ident().is_some() =>
        {
            edits
        }
        _ => Vec::new(),
    }
}

// Imports can follow the invocation they shadow. Check once per file, only
// for unqualified stringify!, without treating comments or literals as names.
fn shadows_stringify(source: &str) -> bool {
    let mut offset = skip_shebang(source);
    let mut in_import = false;
    let mut prev = "";
    let mut prev2 = "";
    while let Some((kind, start, end)) = next_non_trivia(source, &mut offset) {
        let text = &source[start..end];
        match kind {
            TokenKind::Ident if text == "use" => in_import = true,
            TokenKind::Ident | TokenKind::RawIdent
                if matches!(text, "stringify" | "r#stringify")
                    && ((in_import && matches!(prev, "use" | "as" | ":" | "{" | ","))
                        || (prev2 == "macro_rules" && prev == "!")) =>
            {
                return true;
            }
            TokenKind::Ident
            | TokenKind::RawIdent
            | TokenKind::Colon
            | TokenKind::Dollar
            | TokenKind::OpenBrace
            | TokenKind::CloseBrace
            | TokenKind::Comma => {}
            _ => in_import = false,
        }
        prev2 = prev;
        prev = text;
    }
    false
}

struct CoreAnalysis {
    traits: TraitUses,
    changes: Vec<(Range<usize>, String)>,
    edited_item_ranges: Vec<Range<usize>>,
    lines: Option<LineIndex>,
    main: bool,
    findings: Vec<Finding>,
    modules: Vec<(usize, Vec<String>)>,
    module_refs: Vec<ModuleRef>,
}

#[inline(never)]
fn analyze_source(
    source: &str,
    is_rt: bool,
    entry: bool,
    mode: Mode,
    inherited_dialect: bool,
) -> CoreAnalysis {
    let mut lines = LazyLines::new();
    let mut findings = Vec::new();
    if source.len() > u32::MAX as usize {
        findings.push(finding(
            source,
            lines.get(source),
            0,
            Rejected,
            "UR5006",
            "Source file exceeds maximum supported byte size (4 GiB).",
            Some("Split the file into smaller Rust modules before converting.".into()),
        ));
        return CoreAnalysis {
            traits: TraitUses::default(),
            changes: Vec::new(),
            edited_item_ranges: Vec::new(),
            lines: lines.inner,
            main: false,
            findings,
            modules: Vec::new(),
            module_refs: Vec::new(),
        };
    }

    let mut depth = DepthTracker::new();
    let mut clauses = Vec::new();
    let mut changes = Vec::new();
    let mut path_attrs: Vec<(usize, String)> = Vec::new();
    let mut pin_ref_lines: Vec<usize> = Vec::new();
    let mut masked: Option<Vec<u8>> = None;
    let mut attr_buf: Vec<Token> = Vec::new();
    let mut sig_candidates: Vec<(usize, bool, usize)> = Vec::new();
    let mut arrow_at_depth: Vec<(usize, usize)> = Vec::new();
    let mut leading = true;
    let mut dialect = false;
    let mut edited_item_ranges: Vec<Range<usize>> = Vec::new();
    let mut unclosed_bracket = false;
    let mut unclosed_brace = false;
    let mut saw_nested_cfg = false;
    // Constants and unit constructors turn `let value` into a pattern. A glob
    // can introduce one even when the identifier never occurs in this file.
    let mut binding_risk = false;
    let mut use_depth = None;
    let mut stringify_depth = None;
    let mut stringify_shadowed = None;
    let mut stringify_qualifier = None;
    let mut before_pair = "";
    let mut prev_tok_end = 0usize;
    let mut saw_fn_main_arrow = false;
    // Only a non-leading inner attribute can require closure disambiguation.
    let mut closure_inner_attrs = None;
    let mut expressions = ExpressionAttributes::default();
    let mut check_attributes = false;
    let mut previous = "";
    let mut penultimate = "";
    let mut plain_body = false;
    let mut last_open = None;
    let mut offset = skip_shebang(source);

    while let Some((kind, start, end)) = next_non_trivia(source, &mut offset) {
        if kind == TokenKind::Pound && !unclosed_bracket {
            let saved_offset = offset;
            let mut probe = offset;
            let snap = depth.snapshot();
            depth.observe(source, kind, start, end);
            if let Some((k1, s1, e1)) = next_non_trivia(source, &mut probe) {
                let (inner, open_tok) = if k1 == TokenKind::Not {
                    depth.observe(source, k1, s1, e1);
                    (true, next_non_trivia(source, &mut probe))
                } else {
                    (false, Some((k1, s1, e1)))
                };
                if let Some((TokenKind::OpenBracket, os, oe)) = open_tok {
                    depth.observe(source, TokenKind::OpenBracket, os, oe);
                    attr_buf.clear();
                    let mut bdepth = 1usize;
                    let mut close_end = None;
                    while let Some((ak, as_, ae)) = next_non_trivia(source, &mut probe) {
                        depth.observe(source, ak, as_, ae);
                        if depth.overflow().is_some() {
                            break;
                        }
                        match ak {
                            TokenKind::OpenBracket => {
                                bdepth += 1;
                                attr_buf.push(Token {
                                    start: as_ as u32,
                                    end: ae as u32,
                                });
                            }
                            TokenKind::CloseBracket => {
                                bdepth -= 1;
                                if bdepth == 0 {
                                    close_end = Some(ae);
                                    break;
                                }
                                attr_buf.push(Token {
                                    start: as_ as u32,
                                    end: ae as u32,
                                });
                            }
                            _ => attr_buf.push(Token {
                                start: as_ as u32,
                                end: ae as u32,
                            }),
                        }
                    }
                    if depth.overflow().is_some() {
                        break;
                    }
                    if let Some(attr_end) = close_end {
                        offset = probe;
                        prev_tok_end = attr_end;
                        let first_name = attr_buf.first().map(|t| t.text(source));
                        saw_nested_cfg |= snap.scalars.delim_depth != 0
                            && matches!(first_name, Some("cfg" | "r#cfg"));
                        let range = start..attr_end;
                        let attribute = &source[range.clone()];
                        if inner && !leading {
                            check_attributes = true;
                            if let Some(open) = last_open
                                && (plain_body
                                    || closure_inner_attrs
                                        .get_or_insert_with(|| {
                                            closure_inner_attribute_offsets(source)
                                        })
                                        .binary_search(&start)
                                        .is_ok())
                            {
                                expressions.masked.push((open, start));
                                mask_lazy(&mut masked, source, range.clone());
                            }
                        }
                        if first_name == Some("dialect") {
                            let is_dialect_rust = attr_buf.len() == 4
                                && attr_buf[0].text(source) == "dialect"
                                && attr_buf[1].text(source) == "("
                                && attr_buf[2].text(source) == "Rust"
                                && attr_buf[3].text(source) == ")";
                            if is_rt && inner && leading && !dialect && is_dialect_rust {
                                dialect = true;
                                changes.push((
                                    range,
                                    "/* UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml. */"
                                        .into(),
                                ));
                                findings.push(finding(
                                    source,
                                    lines.get(source),
                                    start,
                                    Lowered,
                                    "UR1001",
                                    "#![dialect(Rust)] removed; edition is set in Cargo.toml.",
                                    Some("Run `cargo check --offline && cargo test --offline` to verify edition 2024 compilation.".into()),
                                ));
                            } else {
                                findings.push(finding(
                                    source,
                                    lines.get(source),
                                    start,
                                    Rejected,
                                    "UR1003",
                                    format!(
                                        "Unsupported dialect attribute or placement: {attribute:?}. Only a leading #![dialect(Rust)] in .rt is supported."
                                    ),
                                    Some("Move `#![dialect(Rust)]` to line 1 of the `.rt` file before any items or outer attributes.".into()),
                                ));
                            }
                        } else if first_name.is_some_and(|name| {
                            RATTLE_ATTRIBUTES.contains(&name) || (is_rt && name == "derive_where")
                        }) {
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Rejected,
                                "UR2002",
                                format!(
                                    "Unsupported Rattle attribute {attribute:?}; Rust cannot enforce its verification obligations."
                                ),
                                Some(format!(
                                    "Remove `{attribute}` and cover its guarantees with `#[test]` unit/property tests or an external verifier (e.g. Kani)."
                                )),
                            ));
                        } else if matches!(first_name, Some("derive" | "derive_where"))
                            && attr_buf.iter().any(|t| t.text(source) == "Drop")
                        {
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Rejected,
                                "UR3201",
                                format!(
                                    "Rattle's Drop derive {attribute:?} requires manual migration; Rust cannot derive Drop."
                                ),
                                Some("Remove `Drop` from the derive list and write `impl Drop for TypeName { fn drop(&mut self) { ... } }` if cleanup is needed.".into()),
                            ));
                        } else if is_rt && first_name == Some("cfg_attr") {
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Rejected,
                                "UR3206",
                                format!(
                                    "Conditional attribute {attribute:?} requires manual review because expansion can introduce Rattle attributes."
                                ),
                                Some(format!(
                                    "Expand `{attribute}` manually or move platform-conditional attributes into a `.rs` module after auditing for Rattle attributes."
                                )),
                            ));
                        } else if attr_buf.iter().any(|t| t.text(source) == "unsafe")
                            || matches!(
                                first_name,
                                Some("no_mangle" | "export_name" | "link_section")
                            )
                        {
                            let is_bare_2024 = !attr_buf.iter().any(|t| t.text(source) == "unsafe");
                            let hint = if is_bare_2024 {
                                format!(
                                    "Audit the FFI/linker invariants of `{attribute}`, wrap it as `#[unsafe(...)]` for Rust 2024, and document a `// SAFETY:` justification above it."
                                )
                            } else {
                                format!(
                                    "Audit the FFI/linker invariants of `{attribute}` and document a `// SAFETY:` justification above it."
                                )
                            };
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Rejected,
                                "UR3002",
                                format!(
                                    "Unsafe attribute {attribute:?} requires review of its proof and safety assumptions."
                                ),
                                Some(hint),
                            ));
                        } else if first_name == Some("path") {
                            if is_rt || inner {
                                let attr_prose =
                                    crate::project::md_prose_path(&format!("{attribute:?}"));
                                findings.push(finding(
                                    source,
                                    lines.get(source),
                                    start,
                                    Rejected,
                                    "UR4006",
                                    format!(
                                        "Explicit module path {attr_prose} requires manual migration because only outer #[path = \"...\"] on modules in .rs files is supported."
                                    ),
                                    Some("Use an outer `#[path = \"rel/file.rs\"]` directly on a `mod` item in a `.rs` file.".into()),
                                ));
                            } else {
                                path_attrs.push((start, attribute.to_owned()));
                            }
                        } else {
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Retained,
                                "UR5101",
                                format!("Attribute {attribute:?} copied verbatim for resolution by Rust."),
                                Some(format!(
                                    "Verify `rustc` accepts `{attribute}` on your target platform with `cargo check --all-targets --offline`."
                                )),
                            ));
                        }
                        // An outer attribute belongs to an item and cannot precede a crate inner attribute.
                        leading &= inner;
                        continue;
                    }
                    unclosed_bracket = true;
                }
            }
            depth.rollback(snap);
            offset = saved_offset;
        }

        last_open = (kind == TokenKind::OpenBrace).then_some(start);
        plain_body =
            matches!(previous, "async" | "try") || (previous == "move" && penultimate == "async");
        let cur_delim_depth = depth.delim_depth();
        // stringify! consumes text, including complete-looking import trees.
        // Keep scanning other macros conservatively since they may emit items.
        if matches!(&source[start..end], "stringify" | "r#stringify") {
            stringify_qualifier = (previous == ":" && penultimate == ":").then_some(before_pair);
        }
        if stringify_depth.is_none()
            && matches!(penultimate, "stringify" | "r#stringify")
            && previous == "!"
            && matches!(
                kind,
                TokenKind::OpenParen | TokenKind::OpenBracket | TokenKind::OpenBrace
            )
            && match stringify_qualifier {
                Some(path) => matches!(path, "core" | "std"),
                None => !*stringify_shadowed.get_or_insert_with(|| shadows_stringify(source)),
            }
        {
            stringify_depth = Some(cur_delim_depth);
            use_depth = None;
        }
        before_pair = penultimate;
        penultimate = previous;
        previous = &source[start..end];
        if let Some(outer) = stringify_depth {
            if cur_delim_depth == outer + 1
                && matches!(
                    kind,
                    TokenKind::CloseParen | TokenKind::CloseBracket | TokenKind::CloseBrace
                )
            {
                stringify_depth = None;
            }
        } else {
            // Only a path separator or a group boundary can precede a glob.
            // Invalid import tokens and exits from the original scope end the tree.
            match kind {
                TokenKind::Ident if previous == "use" => use_depth = Some(cur_delim_depth),
                TokenKind::Ident | TokenKind::RawIdent => {
                    binding_risk |= matches!(previous, "value" | "r#value");
                }
                // Macro transcribers can emit `use $crate::defs::*` or `use $p::*`.
                TokenKind::Colon | TokenKind::OpenBrace | TokenKind::Dollar => {}
                TokenKind::Comma | TokenKind::CloseBrace
                    if use_depth.is_some_and(|base| cur_delim_depth > base) => {}
                TokenKind::Star if use_depth.is_some() => {
                    binding_risk |= matches!(penultimate, "{" | ",")
                        || (penultimate == ":" && depth.s.prev2_kind == TokenKind::Colon);
                    use_depth = None;
                }
                _ => use_depth = None,
            }
        }
        leading = false;
        let prev_was_expr_end = depth.s.prev_was_expr_end;
        let is_return_arrow = kind == TokenKind::Gt
            && depth.s.prev_kind == TokenKind::Minus
            && depth.s.prev_end == start;
        depth.observe(source, kind, start, end);
        if depth.overflow().is_some() {
            break;
        }

        match kind {
            TokenKind::Semi if is_rt => {
                sig_candidates.clear();
                arrow_at_depth.clear();
            }
            TokenKind::CloseBrace if is_rt => {
                let d = depth.delim_depth();
                sig_candidates.retain(|&(cand_d, _, _)| cand_d <= d);
                arrow_at_depth.retain(|&(arr_d, _)| arr_d <= d);
            }
            TokenKind::Gt if is_rt && is_return_arrow => {
                if let Some(slot) = arrow_at_depth
                    .iter_mut()
                    .find(|(arr_d, _)| *arr_d == cur_delim_depth)
                {
                    slot.1 = start;
                } else {
                    arrow_at_depth.push((cur_delim_depth, start));
                }
            }
            TokenKind::Or if is_rt && !prev_was_expr_end => {
                sig_candidates.push((cur_delim_depth, false, start));
            }
            TokenKind::And => {
                let mut peek = offset;
                if let Some((TokenKind::Ident, s1, e1)) = next_non_trivia(source, &mut peek)
                    && &source[s1..e1] == "pin"
                    && let Some((TokenKind::Ident, s2, e2)) = next_non_trivia(source, &mut peek)
                    && matches!(&source[s2..e2], "mut" | "const")
                {
                    let idx = lines.get(source);
                    let pin_line = idx.line_at(start);
                    if pin_ref_lines.last() != Some(&pin_line) {
                        pin_ref_lines.push(pin_line);
                    }
                    findings.push(finding(
                        source,
                        idx,
                        start,
                        Rejected,
                        "UR3202",
                        "Rattle's built-in pinned reference `&pin` has no Rust syntax; rewrite it with std::pin::Pin, for example `self: Pin<&mut Self>`.",
                        Some("Replace `&pin mut Self` with `self: std::pin::Pin<&mut Self>` (or `Pin<&T>` for `&pin const`) and pin call sites with `std::pin::pin!`.".into()),
                    ));
                }
            }
            TokenKind::Ident => {
                let text = &source[start..end];
                match text {
                    "fn" => {
                        if is_rt {
                            sig_candidates.push((cur_delim_depth, true, start));
                        }
                        if entry && cur_delim_depth == 0 && !saw_fn_main_arrow {
                            let mut peek = offset;
                            if let Some((TokenKind::Ident, ms, me)) =
                                next_non_trivia(source, &mut peek)
                                && &source[ms..me] == "main"
                            {
                                let mut pdepth = 0usize;
                                while let Some((pk, _, _)) = next_non_trivia(source, &mut peek) {
                                    match pk {
                                        TokenKind::OpenParen | TokenKind::OpenBracket => {
                                            pdepth += 1;
                                        }
                                        TokenKind::CloseParen | TokenKind::CloseBracket => {
                                            pdepth = pdepth.saturating_sub(1);
                                        }
                                        TokenKind::OpenBrace | TokenKind::Semi if pdepth == 0 => {
                                            break;
                                        }
                                        TokenKind::Minus
                                            if pdepth == 0
                                                && source.as_bytes().get(peek) == Some(&b'>') =>
                                        {
                                            saw_fn_main_arrow = true;
                                            break;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    kind_name
                        if is_rt
                            && (matches!(kind_name, "requires" | "ensures")
                                || (matches!(
                                    kind_name,
                                    "total_if" | "panics_only_if" | "canceled" | "always" | "spec"
                                ) && (clauses.last().is_some_and(|clause: &Clause<'_>| {
                                    prev_tok_end == clause.range.end
                                }) || follows_contract_signature_candidates(
                                    source,
                                    &sig_candidates,
                                    arrow_at_depth
                                        .iter()
                                        .find(|(d, _)| *d == cur_delim_depth)
                                        .map(|(_, pos)| *pos),
                                    cur_delim_depth,
                                    start,
                                )))) =>
                    {
                        let saved_offset = offset;
                        let mut probe = offset;
                        let snap = depth.snapshot();
                        let mut next_tok = next_non_trivia(source, &mut probe);
                        if let Some((TokenKind::Star, s1, e1)) = next_tok {
                            depth.observe(source, TokenKind::Star, s1, e1);
                            next_tok = next_non_trivia(source, &mut probe);
                        }
                        if let Some((TokenKind::Ident, s1, e1)) = next_tok {
                            depth.observe(source, TokenKind::Ident, s1, e1);
                            next_tok = next_non_trivia(source, &mut probe);
                        }
                        if !unclosed_brace
                            && let Some((TokenKind::OpenBrace, brace_s, brace_e)) = next_tok
                        {
                            depth.observe(source, TokenKind::OpenBrace, brace_s, brace_e);
                            let mut bdepth = 1usize;
                            let mut close_span = None;
                            while let Some((ck, cs, ce)) = next_non_trivia(source, &mut probe) {
                                depth.observe(source, ck, cs, ce);
                                if depth.overflow().is_some() {
                                    break;
                                }
                                match ck {
                                    TokenKind::OpenBrace => bdepth += 1,
                                    TokenKind::CloseBrace => {
                                        bdepth -= 1;
                                        if bdepth == 0 {
                                            close_span = Some((cs, ce));
                                            break;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if depth.overflow().is_some() {
                                break;
                            }
                            if let Some((close_s, close_e)) = close_span {
                                offset = probe;
                                prev_tok_end = close_e;
                                let proposition = &source[brace_e..close_s];
                                let qualifier = source[end..brace_s].trim();
                                let range = start..close_e;
                                mask_lazy(&mut masked, source, range.clone());
                                clauses.push(Clause {
                                    kind: kind_name,
                                    qualifier,
                                    proposition,
                                    range,
                                });
                                continue;
                            }
                            unclosed_brace = true;
                        }
                        depth.rollback(snap);
                        offset = saved_offset;
                        findings.push(finding(
                            source,
                            lines.get(source),
                            start,
                            Rejected,
                            "UR2103",
                            format!("{kind_name}: expected a supported braced contract clause."),
                            Some(format!(
                                "Rewrite `{kind_name}` as a runtime `assert!(...)` inside the function body or cover it with `#[test]`."
                            )),
                        ));
                    }
                    "ghost" if is_rt => findings.push(finding(
                        source,
                        lines.get(source),
                        start,
                        Rejected,
                        "UR2003",
                        "Unsupported ghost/proof-only syntax.",
                        Some("Remove `ghost` proof-only code and express its invariants in `#[cfg(test)]` tests.".into()),
                    )),
                    "unsafe" => findings.push(finding(
                        source,
                        lines.get(source),
                        start,
                        Rejected,
                        "UR3001",
                        "Unsafe Rust requires review of its proof and safety assumptions; inspect invariants manually or run --audit to list all blockers.",
                        Some("Isolate `unsafe` in a small helper with a `// SAFETY:` invariant comment and verify with `cargo test` / Miri.".into()),
                    )),
                    "include" | "include_str" | "include_bytes" | "env" | "option_env" => {
                        let mut peek = offset;
                        if next_non_trivia(source, &mut peek)
                            .is_some_and(|(k, _, _)| k == TokenKind::Not)
                        {
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Rejected,
                                "UR5001",
                                "Build-dependent macro requires manual migration (supply env values via build.rs cargo:rustc-env= or std::env::var, or copy included files into the crate).",
                                Some("Emit `println!(\"cargo:rustc-env=KEY=VAL\");` in `build.rs` or read `std::env::var(\"KEY\")`, and copy included assets into the crate.".into()),
                            ));
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        prev_tok_end = end;
    }

    if is_rt && !dialect && !inherited_dialect {
        findings.push(finding(
            source,
            lines.get(source),
            0,
            Rejected,
            "UR1002",
            "Each .rt file needs an explicit #![dialect(Rust)] in this converter.",
            Some("Add `#![dialect(Rust)]` at line 1 of the crate root `.rt` file after confirming standard Rust overflow, drop, and panic semantics.".into()),
        ));
    }

    if let Some((overflow_offset, overflow_depth)) = depth.overflow() {
        findings.push(finding(
            source,
            lines.get(source),
            overflow_offset,
            Rejected,
            "UR3207",
            format!(
                "Syntax nesting depth ({overflow_depth}) exceeds the converter's stack-safety limit ({MAX_SYNTAX_NESTING_DEPTH}); flatten deeply nested blocks, parentheses, or generic types."
            ),
            Some("Extract deeply nested expressions, types, or modules into helper functions or type aliases so nesting stays within 128 levels.".into()),
        ));
        sort_by_stable(&mut findings, |a, b| {
            (a.line, a.col.unwrap_or(0)).cmp(&(b.line, b.col.unwrap_or(0)))
        });
        return CoreAnalysis {
            traits: TraitUses::default(),
            changes: Vec::new(),
            edited_item_ranges: Vec::new(),
            lines: lines.inner,
            main: false,
            findings,
            modules: Vec::new(),
            module_refs: Vec::new(),
        };
    }

    let saw_async = depth.s.saw_async;
    let saw_send_or_spawn = depth.s.saw_send_or_spawn;
    let saw_trait = depth.s.saw_trait;
    let saw_dyn = depth.s.saw_dyn;

    let mut main = false;
    let mut modules = Vec::new();
    let mut module_refs = Vec::new();
    let mut traits = TraitUses::default();

    struct MainRetCandidate {
        item_range: Range<usize>,
        ty_range: Range<usize>,
        open_end: usize,
        close_start: usize,
        tail_edits: Vec<Range<usize>>,
        sig_eligible: bool,
        has_clause: bool,
    }

    enum ClauseMatch {
        Unmatched,
        Ineligible,
        Lowered(Range<usize>, ContractEdit),
    }

    let mut parse_err: Option<(usize, String)> = None;
    let mut recovered_cfg = false;
    let mut valid_path_offsets: Vec<usize> = Vec::new();
    let mut has_no_std = false;
    let mut main_candidates: Vec<MainRetCandidate> = Vec::new();
    let mut references_main = false;
    let mut clause_matches: Vec<ClauseMatch> =
        (0..clauses.len()).map(|_| ClauseMatch::Unmatched).collect();

    // Streaming item-by-item parsing validates the exact same `syn::File` grammar
    // while dropping each `syn::Item` AST immediately, avoiding O(file_size) peak
    // AST memory on large files and keeping L1/L2 caches warm.
    {
        let shebang_end = skip_shebang(source);
        if shebang_end > 0 {
            mask_lazy(&mut masked, source, 0..shebang_end);
        }
        let masked_owned =
            masked.map(|bytes| String::from_utf8(bytes).expect("mask preserves UTF-8"));
        let parse_input = masked_owned.as_deref().unwrap_or(source);
        let check_main_ref = entry && saw_fn_main_arrow;
        let has_clauses = !clauses.is_empty();
        let collect_traits = saw_async && saw_trait;
        let collect_objects = saw_dyn;

        let mut scope = crate::project::ModuleScope::default();
        let mut tmp_modules = Vec::new();
        let mut tmp_module_refs = Vec::new();
        let mut tmp_valid_paths: Vec<usize> = Vec::new();
        let mut tmp_mod_findings = Vec::new();
        let mut tmp_has_no_std = false;
        let mut tmp_main = false;
        let mut tmp_main_cands: Vec<MainRetCandidate> = Vec::new();
        let mut tmp_refs_main = false;
        let mut tmp_defs = Vec::new();
        let mut tmp_obj_offsets = Vec::new();
        let mut inline_buf = Vec::new();
        let mut steps_buf = Vec::new();
        let mut clause_cursor = 0usize;
        let stream_res = syn::parse::Parser::parse_str(
            |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
                let attrs = input.call(syn::Attribute::parse_inner)?;
                tmp_has_no_std = attrs.iter().any(|attr| attr.path().is_ident("no_std"));
                while !input.is_empty() {
                    // Only contracts and main-return lowering need item byte ranges.
                    // Resolving spans builds a character-to-byte map for Unicode files.
                    let need_range = has_clauses || check_main_ref;
                    let item_start = if need_range {
                        input.span().byte_range().start
                    } else {
                        0
                    };
                    let item: syn::Item = input.parse()?;
                    if check_attributes {
                        expressions.visit_item(&item);
                    }
                    let item_end = if !need_range || input.is_empty() {
                        parse_input.len()
                    } else {
                        input.span().byte_range().start
                    };
                    if matches!(item, syn::Item::Mod(_)) {
                        collect_modules(
                            source,
                            &mut lines,
                            is_rt,
                            saw_nested_cfg,
                            false,
                            false,
                            &mut scope,
                            std::slice::from_ref(&item),
                            &mut inline_buf,
                            &mut steps_buf,
                            &mut tmp_modules,
                            &mut tmp_module_refs,
                            &mut tmp_valid_paths,
                            &mut tmp_mod_findings,
                        );
                    } else if saw_nested_cfg {
                        // Only nested attributes can belong to block-local modules.
                        validate_nested_module_cfgs(
                            source,
                            &mut lines,
                            std::slice::from_ref(&item),
                            &mut tmp_mod_findings,
                        );
                    }
                    if let syn::Item::Fn(ref f) = item
                        && f.sig.ident == "main"
                    {
                        tmp_main = true;
                        if entry
                            && let syn::ReturnType::Type(_, ty) = &f.sig.output
                            && let Some((int_ty, ty_span)) = integer_primitive(ty)
                        {
                            let sig_eligible = int_ty == "u8"
                                && f.sig.constness.is_none()
                                && f.sig.asyncness.is_none()
                                && f.sig.unsafety.is_none()
                                && f.sig.abi.is_none()
                                && f.sig.generics.lt_token.is_none()
                                && f.sig.generics.where_clause.is_none()
                                && f.sig.inputs.is_empty();
                            let ty_range = ty_span.byte_range();
                            let open_start = f.block.brace_token.span.open().byte_range().start;
                            let has_clause = clauses.iter().any(|c| {
                                ty_range.end <= c.range.start && c.range.end <= open_start
                            });
                            tmp_main_cands.push(MainRetCandidate {
                                item_range: item_start..item_end,
                                ty_range,
                                open_end: f.block.brace_token.span.open().byte_range().end,
                                close_start: f.block.brace_token.span.close().byte_range().start,
                                tail_edits: numeric_tail_edits(source, &f.block),
                                sig_eligible,
                                has_clause,
                            });
                        }
                    }
                    if has_clauses {
                        while clause_cursor < clauses.len()
                            && clauses[clause_cursor].range.end <= item_start
                        {
                            clause_cursor += 1;
                        }
                    }
                    let item_has_clause = has_clauses
                        && clause_cursor < clauses.len()
                        && clauses[clause_cursor].range.start < item_end;
                    let need_main_ref = check_main_ref && !tmp_refs_main;
                    let skip_visit_item = matches!(&item, syn::Item::Use(u) if u.attrs.is_empty())
                        || matches!(&item, syn::Item::ExternCrate(e) if e.attrs.is_empty());
                    if !skip_visit_item
                        && (item_has_clause || collect_traits || collect_objects || need_main_ref)
                    {
                        let mut visitor = Functions {
                            fns: Vec::new(),
                            definitions: std::mem::take(&mut tmp_defs),
                            object_offsets: std::mem::take(&mut tmp_obj_offsets),
                            collect_fns: item_has_clause,
                            collect_traits,
                            collect_objects,
                            check_main_ref: need_main_ref,
                            references_main: tmp_refs_main,
                        };
                        visit::visit_item(&mut visitor, &item);
                        tmp_refs_main = visitor.references_main;
                        if item_has_clause {
                            for function in visitor.fns {
                                let sig_close =
                                    function.sig.paren_token.span.close().byte_range().end;
                                let block_open =
                                    function.block.brace_token.span.open().byte_range().start;
                                // Inline modules can contain hundreds of functions. Search
                                // only the sorted clauses between this signature and body.
                                let first = clause_cursor
                                    + clauses[clause_cursor..]
                                        .partition_point(|c| c.range.start < sig_close);
                                for (clause, matched) in
                                    clauses[first..].iter().zip(&mut clause_matches[first..])
                                {
                                    if clause.range.end > block_open {
                                        break;
                                    }
                                    if matches!(matched, ClauseMatch::Unmatched) {
                                        *matched = match check_clause(
                                            source,
                                            function,
                                            clause,
                                            binding_risk,
                                        ) {
                                            Some(edits) => {
                                                ClauseMatch::Lowered(item_start..item_end, edits)
                                            }
                                            None => ClauseMatch::Ineligible,
                                        };
                                    }
                                }
                            }
                        }
                        tmp_defs = visitor.definitions;
                        tmp_obj_offsets = visitor.object_offsets;
                    }
                }
                Ok(())
            },
            parse_input,
        );

        match stream_res {
            Ok(()) => {
                for offset in expressions.offsets {
                    findings.push(finding(
                        source, lines.get(source), offset, Rejected, "UR5102",
                        "Inner attributes on block expressions are unstable on stable Rust.",
                        Some("Move the attribute to the enclosing function or extract the block into a helper function.".into()),
                    ));
                }
                modules = tmp_modules;
                module_refs = tmp_module_refs;
                sort_by_stable(&mut tmp_valid_paths, usize::cmp);
                valid_path_offsets = tmp_valid_paths;
                findings.extend(tmp_mod_findings);
                remove_rejected_attribute_notes(&mut findings, "UR4006");
                remove_rejected_attribute_notes(&mut findings, "UR4013");
                has_no_std = tmp_has_no_std;
                main = tmp_main;
                main_candidates = tmp_main_cands;
                references_main = tmp_refs_main;
                traits.definitions = tmp_defs;
                if !tmp_obj_offsets.is_empty() {
                    let idx = lines.get(source);
                    traits.objects = tmp_obj_offsets
                        .into_iter()
                        .map(|(offset, name)| {
                            let (line, col) = idx.line_col_at(source, offset);
                            (line, col, name)
                        })
                        .collect();
                }
                // Entry assertions must precede tail rewrites even if the tail starts
                // immediately after the opening brace and the clauses appear reversed.
                // Two borrowed passes preserve order without moving clauses and
                // their edits through temporary partition buffers.
                for requires in [true, false] {
                    for (clause, matched) in clauses.iter().zip(&mut clause_matches) {
                        if (clause.kind == "requires") != requires {
                            continue;
                        }
                        let start = clause.range.start;
                        if mode == Mode::Checked
                            && let ClauseMatch::Lowered(item_range, edit) = matched
                        {
                            changes.push((
                                clause.range.clone(),
                                format!("/* UnRattle: {} checked at runtime. */", clause.kind),
                            ));
                            changes
                                .push((edit.start..edit.start, std::mem::take(&mut edit.prefix)));
                            if !edit.suffix.is_empty() {
                                changes
                                    .push((edit.end..edit.end, std::mem::take(&mut edit.suffix)));
                            }
                            edited_item_ranges.push(item_range.clone());
                            findings.push(finding(
                                source,
                                lines.get(source),
                                start,
                                Lowered,
                                "UR2102",
                                format!(
                                    "Added runtime {} assertion for {:?}; formal proof is not carried over — only executed calls are checked at runtime.",
                                    clause.kind,
                                    clause.proposition.trim()
                                ),
                                Some("Run `cargo test --release --offline` to exercise this runtime assertion on representative inputs (formal proof was not verified).".into()),
                            ));
                            continue;
                        }
                        let can_lower_checked = matches!(matched, ClauseMatch::Lowered(_, _));
                        let (advice, hint) = match mode {
                            Mode::Strict | Mode::Audit => (
                                "clause needs migration because strict conversion cannot preserve formal contracts",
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
                            Mode::Checked if matches!(matched, ClauseMatch::Unmatched) => (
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
                            lines.get(source),
                            start,
                            Rejected,
                            "UR2101",
                            format!(
                                "{} {advice}: {:?}",
                                clause.name(),
                                clause.proposition.trim()
                            ),
                            Some(hint),
                        ));
                    }
                }
            }
            Err(error) => {
                // Preserve the token-based diagnostic for incomplete dialect input.
                expressions.closures =
                    closure_inner_attrs.unwrap_or_else(|| closure_inner_attribute_offsets(source));
                parse_err = Some((error.span().byte_range().start, error.to_string()));
                if source.contains("cfg") {
                    let (recovered, complete) = recover_module_cfgs(
                        source,
                        parse_input,
                        &collect_tokens(source),
                        &mut lines,
                    );
                    recovered_cfg = complete;
                    if !recovered.is_empty() {
                        findings.extend(recovered);
                    } else {
                        findings.extend(
                            tmp_mod_findings
                                .into_iter()
                                .filter(|entry| entry.code == "UR4013"),
                        );
                    }
                    remove_rejected_attribute_notes(&mut findings, "UR4013");
                }
            }
        }
        for offset in expressions.closures {
            findings.push(finding(
                source, lines.get(source), offset, Rejected, "UR5102",
                "Inner attributes inside closure bodies are unstable on stable Rust and require manual migration.",
                Some("Move the attribute to the enclosing function or statement, or extract the closure body into a helper function and place the attribute on that item.".into()),
            ));
        }
        // Release thread-local `proc_macro2` source-map buffers immediately once
        // all spans have been resolved to `usize` byte offsets, keeping peak RSS
        // and long-lived WASM memory bounded across large/multi-file runs.
        proc_macro2::extra::invalidate_current_thread_spans();
    }

    if let Some((err_offset, error)) = parse_err {
        for (offset, attribute) in &path_attrs {
            let attr_prose = crate::project::md_prose_path(&format!("{attribute:?}"));
            findings.push(finding(
                source,
                lines.get(source),
                *offset,
                Rejected,
                "UR4006",
                format!(
                    "Explicit module path {attr_prose} requires manual migration because surrounding source did not parse as Rust."
                ),
                Some("Fix the syntax error in this file first, then keep `#[path = \"...\"]` as a crate-local relative `.rs` path.".into()),
            ));
        }
        for clause in clauses {
            findings.push(finding(
                source,
                lines.get(source),
                clause.range.start,
                Rejected,
                "UR2103",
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
        let tokens = collect_tokens(source);
        let mut matcher = DelimMatcher::new();
        for offset in rattle_pin_param_offsets(source, &tokens, &mut matcher) {
            diagnosed_rattle = true;
            findings.push(finding(
                source,
                lines.get(source),
                offset,
                Rejected,
                "UR3202",
                "Rattle's `pin` parameter modifier has no Rust syntax; rewrite it with std::pin::Pin (for example `self: Pin<&mut Self>` or `arg: Pin<&mut T>`).",
                Some("Rewrite the parameter using `std::pin::Pin` (e.g. `self: std::pin::Pin<&mut Self>` or `arg: std::pin::Pin<&mut T>`).".into()),
            ));
        }
        for offset in rattle_named_impl_offsets(source, &tokens) {
            diagnosed_rattle = true;
            findings.push(finding(
                source,
                lines.get(source),
                offset,
                Rejected,
                "UR3203",
                "Rattle's named impl alias (`impl Trait for Type as Name`) has no Rust equivalent; migrate it to a newtype struct.",
                Some("Define a newtype `struct Alias(Target);` and move the `impl Trait for Alias` block onto it.".into()),
            ));
        }
        if !diagnosed_rattle && !recovered_cfg {
            let idx = lines.get(source);
            if !pin_ref_lines.contains(&idx.line_at(err_offset)) {
                findings.push(finding(
                    source,
                    idx,
                    err_offset,
                    Rejected,
                    "UR3208",
                    format!("Unsupported or invalid Rust syntax: {error}."),
                    Some("Fix the syntax at this location or rewrite Rattle-only constructs into standard Rust, then re-run `unrattle`.".into()),
                ));
            }
        }
    } else {
        for (offset, attribute) in &path_attrs {
            if valid_path_offsets.binary_search(offset).is_ok() {
                findings.push(finding(
                    source,
                    lines.get(source),
                    *offset,
                    Retained,
                    "UR5101",
                    format!("Attribute {attribute:?} copied verbatim for resolution by Rust."),
                    Some(format!(
                        "Confirm `rustc` resolves `{attribute}` cleanly with `cargo check --all-targets --offline`."
                    )),
                ));
            } else {
                let attr_prose = crate::project::md_prose_path(&format!("{attribute:?}"));
                findings.push(finding(
                    source,
                    lines.get(source),
                    *offset,
                    Rejected,
                    "UR4006",
                    format!(
                        "Explicit module path {attr_prose} requires manual migration because only local string literal paths on modules in .rs files are supported."
                    ),
                    Some("Use a crate-local string literal `#[path = \"rel/file.rs\"]` directly on a `mod` item in a `.rs` file.".into()),
                ));
            }
        }
        for cand in main_candidates {
            let eligible = cand.sig_eligible && !has_no_std && !cand.has_clause && !references_main;
            if eligible {
                let helper = unique_ident(source, "__unrattle_main");
                changes.push((cand.ty_range.clone(), "::std::process::ExitCode".into()));
                changes.push((
                    cand.open_end..cand.open_end,
                    format!("\n    fn {helper}() -> ::core::primitive::u8 {{"),
                ));
                changes.push((
                    cand.close_start..cand.close_start,
                    format!("}}\n    ::std::process::ExitCode::from({helper}())\n"),
                ));
                for range in cand.tail_edits {
                    changes.push((range, String::new()));
                }
                edited_item_ranges.push(cand.item_range);
                findings.push(finding(
                    source,
                    lines.get(source),
                    cand.ty_range.start,
                    Lowered,
                    "UR3204",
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
                    lines.get(source),
                    cand.ty_range.start,
                    Rejected,
                    "UR3205",
                    reason,
                    Some(hint.into()),
                ));
            }
        }
        if saw_send_or_spawn || saw_async {
            let tokens = collect_tokens(source);
            if saw_send_or_spawn {
                traits.send_bound = has_send_bound(source, &tokens);
            }
            if saw_async {
                let mut matcher = DelimMatcher::new();
                traits.async_send_issues =
                    async_send_reassignments(source, &mut lines, &tokens, &mut matcher);
            }
        }
    }
    if edited_item_ranges.len() > 1 {
        sort_by_stable(&mut edited_item_ranges, |a, b| a.start.cmp(&b.start));
        edited_item_ranges.dedup();
    }
    sort_by_stable(&mut findings, |a, b| {
        (a.line, a.col.unwrap_or(0)).cmp(&(b.line, b.col.unwrap_or(0)))
    });
    CoreAnalysis {
        traits,
        changes,
        edited_item_ranges,
        lines: lines.inner,
        main,
        findings,
        modules,
        module_refs,
    }
}

#[cfg(test)]
std::thread_local! {
    pub(crate) static ITEM_POOLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn verify_items(rust: &str, ranges: &[Range<usize>], allow_parallel: bool) -> Option<String> {
    let verify = |items: &[Range<usize>]| {
        let error = items.iter().find_map(|range| {
            syn::parse_str::<syn::Item>(&rust[range.clone()])
                .err()
                .map(|e| e.to_string())
        });
        proc_macro2::extra::invalidate_current_thread_spans();
        error
    };
    // Independent top-level edits can be checked concurrently. Join in source
    // order to preserve the first syntax error, even when later chunks fail first.
    #[cfg(target_arch = "wasm32")]
    let _ = allow_parallel;
    #[cfg(not(target_arch = "wasm32"))]
    if allow_parallel && ranges.len() >= 32 && rust.len() >= 32768 {
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4);
        if workers > 1 {
            #[cfg(test)]
            ITEM_POOLS.set(ITEM_POOLS.get() + 1);
            return std::thread::scope(|scope| {
                let mut chunks = ranges.chunks(ranges.len().div_ceil(workers));
                let first = chunks.next().unwrap();
                let handles: Vec<_> = chunks
                    .map(|chunk| scope.spawn(move || verify(chunk)))
                    .collect();
                let mut error = verify(first);
                for handle in handles {
                    error = error.or(handle.join().expect("item verification panicked"));
                }
                error
            });
        }
    }
    verify(ranges)
}

fn finish_conversion(source: &str, mut analysis: CoreAnalysis, allow_parallel: bool) -> Conversion {
    if analysis
        .findings
        .iter()
        .any(|item| item.disposition == Rejected)
    {
        return Conversion {
            traits: analysis.traits,
            rust: String::new(),
            unchanged_source: false,
            output_lines: Vec::new(),
            main: analysis.main,
            findings: analysis.findings,
            modules: analysis.modules,
            module_refs: analysis.module_refs,
        };
    }
    let unchanged_source = analysis.changes.is_empty();
    let mut output_lines = Vec::new();
    let rust = edit(
        source,
        &mut analysis.changes,
        &mut output_lines,
        analysis.lines.as_ref(),
        &mut analysis.edited_item_ranges,
    );
    // edit sorted the changes. Keep module anchors aligned across dialect,
    // contract and numeric-main edits without parsing the generated file again.
    if !unchanged_source {
        remap_ordered(
            &analysis.changes,
            analysis.module_refs.iter_mut().filter_map(|m| match m {
                ModuleRef::Standard { declaration, .. } if declaration.start < declaration.end => {
                    Some(declaration)
                }
                _ => None,
            }),
        );
    }
    if !analysis.edited_item_ranges.is_empty()
        && let Some(error) = verify_items(&rust, &analysis.edited_item_ranges, allow_parallel)
    {
        let owned_idx;
        let idx = match analysis.lines.as_ref() {
            Some(idx) => idx,
            None => {
                owned_idx = LineIndex::new(source);
                &owned_idx
            }
        };
        analysis.findings.push(finding(
                source,
                idx,
                0,
                Rejected,
                "UR3208",
                format!("Generated Rust did not parse: {error}."),
                Some("Inspect the lowered code around this item or report a converter bug with the minimal input.".into()),
            ));
    }
    Conversion {
        traits: analysis.traits,
        rust,
        unchanged_source,
        output_lines,
        main: analysis.main,
        findings: analysis.findings,
        modules: analysis.modules,
        module_refs: analysis.module_refs,
    }
}

pub(crate) fn convert_with_dialect(
    source: &str,
    is_rt: bool,
    entry: bool,
    mode: Mode,
    inherited_dialect: bool,
) -> Conversion {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let analysis = analyze_source(source, is_rt, entry, mode, inherited_dialect);
    finish_conversion(source, analysis, true)
}

/// Owned variant used by `project::migrate` to avoid copying unchanged source
/// files into a second `String` buffer. Returns the original `String` back only
/// when `Conversion.rust` does not hold it unchanged (e.g. edited, BOM, or rejected)
/// so post-pass diagnostics can still extract exact source snippets with zero copies.
pub(crate) fn convert_owned_with_dialect(
    owned_source: String,
    is_rt: bool,
    entry: bool,
    mode: Mode,
    inherited_dialect: bool,
    allow_parallel: bool,
) -> (Conversion, Option<String>) {
    let has_bom = owned_source.starts_with('\u{feff}');
    let analysis = {
        let source = if has_bom {
            &owned_source['\u{feff}'.len_utf8()..]
        } else {
            owned_source.as_str()
        };
        analyze_source(source, is_rt, entry, mode, inherited_dialect)
    };
    let rejected = analysis
        .findings
        .iter()
        .any(|item| item.disposition == Rejected);
    if !rejected && analysis.changes.is_empty() && !has_bom {
        return (
            Conversion {
                traits: analysis.traits,
                rust: owned_source,
                unchanged_source: true,
                output_lines: Vec::new(),
                main: analysis.main,
                findings: analysis.findings,
                modules: analysis.modules,
                module_refs: analysis.module_refs,
            },
            None,
        );
    }
    let conv = {
        let source = if has_bom {
            &owned_source['\u{feff}'.len_utf8()..]
        } else {
            owned_source.as_str()
        };
        finish_conversion(source, analysis, allow_parallel)
    };
    (conv, Some(owned_source))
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

#[derive(Debug)]
enum ConditionalPathError {
    Duplicate,
    Invalid,
}

fn collect_cfg_attr_meta_paths(
    meta: &syn::Meta,
    depth: usize,
    out: &mut Vec<Result<String, ConditionalPathError>>,
) {
    if let Some(res) = parse_path_meta(meta) {
        out.push(res.map_err(|_| ConditionalPathError::Invalid));
    } else if meta.path().is_ident("cfg_attr")
        && let syn::Meta::List(list) = meta
    {
        if depth >= 8 {
            if list.tokens.to_string().contains("path") {
                out.push(Err(ConditionalPathError::Invalid));
            }
            return;
        }
        if let Ok(inner) = list.parse_args_with(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
        ) {
            // Sibling paths expand together under one predicate. Nested
            // cfg_attr alternatives have independent predicates.
            if inner
                .iter()
                .skip(1)
                .filter(|m| m.path().is_ident("path"))
                .count()
                > 1
            {
                out.push(Err(ConditionalPathError::Duplicate));
                return;
            }
            for inner_meta in inner.iter().skip(1) {
                collect_cfg_attr_meta_paths(inner_meta, depth + 1, out);
            }
        } else if list.tokens.to_string().contains("path") {
            out.push(Err(ConditionalPathError::Invalid));
        }
    }
}

fn parse_cfg_attr_paths(attr: &syn::Attribute) -> Vec<Result<String, ConditionalPathError>> {
    let mut out = Vec::new();
    collect_cfg_attr_meta_paths(&attr.meta, 0, &mut out);
    out
}

fn is_cfg(attr: &syn::Attribute) -> bool {
    attr.path().is_ident("cfg") || attr.path().is_ident("r#cfg")
}

/// Returns true for bare `#[cfg(test)]`, which `cargo test` and
/// `cargo clippy --all-targets` always compile.
fn is_cfg_test(attr: &syn::Attribute) -> bool {
    attr.parse_args::<syn::Ident>()
        .is_ok_and(|ident| ident == "test")
}

fn malformed_module_cfg(
    source: &str,
    lines: &mut LazyLines,
    offset: usize,
    reason: &str,
) -> Finding {
    finding(
        source,
        lines.get(source),
        offset,
        Rejected,
        "UR4013",
        format!("Malformed module #[cfg] predicate: {reason}."),
        Some("Use one predicate, for example `#[cfg(unix)]` or `#[cfg(any(unix, windows))]`. Give `not(...)` one argument, use quoted strings for values, and close the attribute with `)]`.".into()),
    )
}

pub(crate) fn remove_rejected_attribute_notes(findings: &mut Vec<Finding>, code: &str) {
    let rejected: std::collections::BTreeSet<_> = findings
        .iter()
        .filter(|finding| finding.code == code)
        .map(|finding| (finding.line, finding.col))
        .collect();
    if !rejected.is_empty() {
        findings.retain(|finding| {
            finding.code != "UR5101" || !rejected.contains(&(finding.line, finding.col))
        });
    }
}

/// Recover only for diagnostics when unbalanced delimiters or an invalid
/// string kept syn from building a module AST. The placeholders preserve byte
/// offsets. Parsing again confirms which attributes actually belong to mods
/// and leaves tokens inside macros alone.
fn recover_module_cfgs(
    source: &str,
    parse_input: &str,
    tokens: &[Token],
    lines: &mut LazyLines,
) -> (Vec<Finding>, bool) {
    use syn::parse::Parser;
    let mut candidates = Vec::new();
    let mut masked = None;
    for (i, group) in tokens.windows(3).enumerate() {
        if !matches!(
            [
                group[0].text(source),
                group[1].text(source),
                group[2].text(source)
            ],
            ["#", "[", "cfg" | "r#cfg"]
        ) {
            continue;
        }
        let start = group[0].start as usize;
        let name_end = group[2].end as usize;
        let end = tokens[i + 3..]
            .iter()
            .find_map(|token| match token.text(source) {
                "]" => Some(token.end as usize),
                "#" | "pub" | "mod" | "}" | ";" => Some(token.start as usize),
                _ => None,
            })
            .unwrap_or(source.len());
        if end <= name_end {
            continue;
        }
        let parsed = syn::Attribute::parse_outer.parse_str(&source[start..end]);
        if parsed.is_ok_and(|attrs| {
            attrs.len() == 1 && crate::project::CfgExpr::guard(&attrs[0]).is_ok()
        }) {
            continue;
        }
        mask_lazy(&mut masked, parse_input, name_end..end);
        // Retain the original attribute prefix, including comments and raw
        // identifier spelling. Leave the placeholder's close on that line.
        masked.as_mut().unwrap()[name_end] = b']';
        candidates.push(start);
    }
    let Some(masked) = masked else {
        return (Vec::new(), false);
    };
    let masked = String::from_utf8(masked).expect("mask preserves UTF-8");
    let mut visitor = ExpressionAttributes {
        module_cfgs: Some(ModuleCfgScan::Recover {
            candidates,
            offsets: Vec::new(),
        }),
        ..Default::default()
    };
    let parsed = (|input: syn::parse::ParseStream<'_>| {
        input.call(syn::Attribute::parse_inner)?;
        while !input.is_empty() {
            visitor.visit_item(&input.parse()?);
        }
        Ok(())
    })
    .parse_str(&masked);
    let Some(ModuleCfgScan::Recover {
        candidates,
        offsets,
    }) = visitor.module_cfgs
    else {
        unreachable!()
    };
    let complete = parsed.is_ok() && offsets.len() == candidates.len();
    let findings = offsets
        .into_iter()
        .map(|offset| {
            malformed_module_cfg(
                source,
                lines,
                offset,
                "check the predicate delimiters and string literals",
            )
        })
        .collect();
    (findings, complete)
}

/// Reuse the syntax visitor for block-local modules and recovery, leaving
/// macro token streams opaque in both scans.
enum ModuleCfgScan {
    Validate(Vec<(usize, syn::Error)>),
    Recover {
        candidates: Vec<usize>,
        offsets: Vec<usize>,
    },
}

impl ModuleCfgScan {
    fn inspect(&mut self, module: &syn::ItemMod) {
        match self {
            Self::Validate(errors) => {
                for attr in module.attrs.iter().filter(|attr| is_cfg(attr)) {
                    if let Err(error) = crate::project::CfgExpr::guard(attr) {
                        errors.push((position(attr.pound_token.span), error));
                    }
                }
            }
            Self::Recover {
                candidates,
                offsets,
            } => {
                for attr in &module.attrs {
                    let offset = position(attr.pound_token.span);
                    if candidates.binary_search(&offset).is_ok() {
                        offsets.push(offset);
                    }
                }
            }
        }
    }
}

fn validate_nested_module_cfgs(
    source: &str,
    lines: &mut LazyLines,
    items: &[syn::Item],
    findings: &mut Vec<Finding>,
) {
    let mut visitor = ExpressionAttributes {
        module_cfgs: Some(ModuleCfgScan::Validate(Vec::new())),
        ..Default::default()
    };
    for item in items {
        visitor.visit_item(item);
    }
    if let Some(ModuleCfgScan::Validate(errors)) = visitor.module_cfgs {
        findings.extend(errors.into_iter().map(|(offset, error)| {
            malformed_module_cfg(source, lines, offset, &error.to_string())
        }));
    }
}

/// Records `mod name;` items and `#[path]` / `#[cfg_attr(..., path = ...)]` directives
/// that Cargo must resolve inside the crate's source root.
#[allow(clippy::too_many_arguments)]
fn collect_modules(
    source: &str,
    lines: &mut LazyLines,
    is_rt: bool,
    scan_nested_cfg: bool,
    parent_cfg_gated: bool,
    variable_dir: bool,
    scope: &mut crate::project::ModuleScope,
    items: &[syn::Item],
    inline: &mut Vec<String>,
    steps: &mut Vec<DirStep>,
    modules: &mut Vec<(usize, Vec<String>)>,
    module_refs: &mut Vec<ModuleRef>,
    valid_path_offsets: &mut Vec<usize>,
    findings: &mut Vec<Finding>,
) {
    for item in items {
        let syn::Item::Mod(module) = item else {
            if scan_nested_cfg {
                validate_nested_module_cfgs(source, lines, std::slice::from_ref(item), findings);
            }
            continue;
        };
        let mut guards = Vec::new();
        let mut cfg_gated = parent_cfg_gated;
        let mut malformed = false;
        for attr in module.attrs.iter().filter(|attr| is_cfg(attr)) {
            match crate::project::CfgExpr::module_guard(source, attr) {
                Ok(guard) => {
                    cfg_gated |= !matches!(&guard, crate::project::CfgExpr::Atom(name) if name == "test")
                        || !is_cfg_test(attr);
                    guards.push(guard);
                }
                Err(error) => {
                    malformed = true;
                    findings.push(malformed_module_cfg(
                        source,
                        lines,
                        position(attr.pound_token.span),
                        &error.to_string(),
                    ));
                }
            }
        }
        if malformed {
            if let Some((_, items)) = &module.content {
                validate_nested_module_cfgs(source, lines, items, findings);
            }
            continue;
        }
        let mut explicit_paths: Vec<(usize, usize, usize, String)> = Vec::new();
        let mut cfg_paths: Vec<(usize, usize, String)> = Vec::new();
        let mut bad_path = false;

        if !is_rt {
            for attr in &module.attrs {
                let offset = attr.pound_token.span.byte_range().start;
                let (line, col) = lines.get(source).line_col_at(source, offset);
                if let Some(res) = parse_path_meta(&attr.meta) {
                    match res {
                        Ok(raw) => {
                            valid_path_offsets.push(offset);
                            explicit_paths.push((offset, line, col, raw));
                        }
                        Err(()) => {
                            bad_path = true;
                        }
                    }
                } else {
                    let parsed = parse_cfg_attr_paths(attr);
                    if let Some(reason) = parsed.iter().find_map(|result| result.as_ref().err()) {
                        bad_path = true;
                        findings.push(finding(
                            source,
                            lines.get(source),
                            offset,
                            Rejected,
                            "UR4006",
                            match reason {
                                ConditionalPathError::Duplicate => "Duplicate path attributes in one cfg_attr expand together under the same condition.",
                                ConditionalPathError::Invalid => "Conditional #[cfg_attr(..., path = ...)] requires a string literal path.",
                            },
                            Some("Keep one crate-local string literal path per condition and gate alternatives separately.".into()),
                        ));
                        // The lexical pass may already have classified this
                        // attribute as retained. Replace that provisional result
                        // with the single rejection for an invalid mixed attr.
                        findings.retain(|item| {
                            !(item.code == "UR5101" && item.line == line && item.col == Some(col))
                        });
                    } else if !parsed.is_empty() {
                        // A cfg_attr is accepted atomically. Mixed valid and invalid
                        // path entries must not produce a contradictory allow/reject
                        // diagnostic or retain a partial path set.
                        valid_path_offsets.push(offset);
                        cfg_paths.extend(parsed.into_iter().map(|result| {
                            (line, col, result.expect("checked cfg_attr path result"))
                        }));
                    }
                }
            }
            if explicit_paths.len() > 1 {
                bad_path = true;
                let (offset, _, _, _) = explicit_paths[1];
                findings.push(finding(
                    source,
                    lines.get(source),
                    offset,
                    Rejected,
                    "UR4006",
                    "Multiple #[path] attributes on one module require manual migration.",
                    Some("Keep one `#[path = \"...\"]` per `mod` item or gate alternatives with `#[cfg_attr(..., path = \"...\")]`.".into()),
                ));
            }
        }

        let raw_name = module.ident.to_string();
        let fs_name = raw_name.strip_prefix("r#").unwrap_or(&raw_name).to_owned();
        let (mod_line, mod_col) = lines
            .get(source)
            .line_col_at(source, position(module.ident.span()));
        let guard = scope.guard(guards);
        if scope.duplicate(&fs_name, &guard) {
            findings.push(finding(
                source, lines.get(source), position(module.ident.span()), Rejected, "UR4012",
                format!("Module `{raw_name}` is declared more than once in this scope (rustc E0428)."),
                Some("Remove the duplicate declaration, rename one module, or use mutually exclusive `#[cfg]` conditions.".into()),
            ));
            if let Some((_, items)) = &module.content
                && scan_nested_cfg
            {
                validate_nested_module_cfgs(source, lines, items, findings);
            }
            continue;
        }
        inline.push(raw_name);
        match &module.content {
            None => {
                if !bad_path {
                    if let Some((_, attr_line, attr_col, raw_path)) = explicit_paths.pop() {
                        if cfg_gated || !cfg_paths.is_empty() {
                            let mut all = vec![(attr_line, attr_col, raw_path)];
                            all.extend(cfg_paths);
                            module_refs.push(ModuleRef::ConditionalPaths {
                                line: mod_line,
                                col: mod_col,
                                steps: steps.clone(),
                                raw_paths: all,
                                name: fs_name,
                                display_path: inline.clone(),
                                cfg_gated,
                                guard,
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
                            guard,
                        });
                    } else if !variable_dir {
                        // Even inactive ASCII declarations carry ancestry to other files.
                        // A cfg_attr-selected inline directory has no single safe target.
                        if !cfg_gated {
                            modules.push((mod_line, inline.clone()));
                        }
                        let declaration = if fs_name.is_ascii() {
                            0..0
                        } else {
                            let first = module.attrs.first().map_or(
                                match &module.vis {
                                    syn::Visibility::Inherited => module.mod_token.span,
                                    syn::Visibility::Public(token) => token.span,
                                    syn::Visibility::Restricted(vis) => vis.pub_token.span,
                                },
                                |attr| attr.pound_token.span,
                            );
                            position(first)..module.semi.as_ref().unwrap().span.byte_range().end
                        };
                        module_refs.push(ModuleRef::Standard {
                            declaration,
                            guard: if cfg_gated {
                                guard
                            } else {
                                crate::project::CfgExpr::Const(true)
                            },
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
                let variable_dir = variable_dir || !cfg_paths.is_empty();
                if !bad_path && !cfg_paths.is_empty() {
                    // Validate any cfg_attr path on inline modules too, and treat
                    // child `mod` declarations as conditionally located since the
                    // parent directory depends on target cfg evaluation.
                    for (attr_line, attr_col, raw_path) in cfg_paths {
                        module_refs.push(ModuleRef::InlinePathDir {
                            line: attr_line,
                            col: attr_col,
                            steps: steps.clone(),
                            raw_path,
                        });
                    }
                }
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
                    steps.push(DirStep::InlineMod(fs_name));
                }
                collect_modules(
                    source,
                    lines,
                    is_rt,
                    scan_nested_cfg,
                    cfg_gated || variable_dir,
                    variable_dir,
                    &mut crate::project::ModuleScope::under(guard),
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
    targets: Vec<(Range<usize>, String, usize)>,
    output_lines: &mut Vec<usize>,
    findings: &mut [Finding],
) -> Result<String, String> {
    let index = LineIndex::new(rust);
    let mut added = 0;
    let mut changes = Vec::with_capacity(targets.len());
    let mut edited_item_ranges = Vec::with_capacity(targets.len());
    for (declaration, rel_path, finding) in targets {
        let offset = declaration.start;
        let line = index.line_at(offset);
        let prefix = &rust[index.starts[line - 1]..offset];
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
        findings[finding].output_line = Some(line + added);
        added += replacement.matches('\n').count();
        changes.push((offset..offset, replacement));
        edited_item_ranges.push(declaration);
    }
    let updated = edit(
        rust,
        &mut changes,
        output_lines,
        Some(&index),
        &mut edited_item_ranges,
    );
    if let Some(error) = verify_items(&updated, &edited_item_ranges, false) {
        return Err(error);
    }
    Ok(updated)
}

/// Extracts `ModuleRef`s from a `.rs` file for CLI file discovery without full conversion.
pub(crate) fn extract_rs_module_refs(source: &str) -> Vec<ModuleRef> {
    if !source.contains('#') || !source.contains("path") || !source.contains('"') {
        return Vec::new();
    }
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    if source.len() > u32::MAX as usize || exceeds_nesting_limit(source) {
        return Vec::new();
    }
    let masked = mask_shebang(source);
    let parse_input = masked.as_deref().unwrap_or(source);
    let mut lines = LazyLines::new();
    let mut modules = Vec::new();
    let mut refs = Vec::new();
    let mut valid_offsets = Vec::new();
    let mut findings = Vec::new();
    let mut inline_buf = Vec::new();
    let mut steps_buf = Vec::new();
    let ok = syn::parse::Parser::parse_str(
        |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
            let _ = input.call(syn::Attribute::parse_inner)?;
            while !input.is_empty() {
                let item: syn::Item = input.parse()?;
                if matches!(item, syn::Item::Mod(_)) {
                    collect_modules(
                        source,
                        &mut lines,
                        false,
                        false,
                        false,
                        false,
                        &mut crate::project::ModuleScope::default(),
                        std::slice::from_ref(&item),
                        &mut inline_buf,
                        &mut steps_buf,
                        &mut modules,
                        &mut refs,
                        &mut valid_offsets,
                        &mut findings,
                    );
                }
            }
            Ok(())
        },
        parse_input,
    )
    .is_ok();
    proc_macro2::extra::invalidate_current_thread_spans();
    if ok { refs } else { Vec::new() }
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

/// Blocks inherit lexical bindings up to the nearest module. Modules only
/// see their own declarations and explicit imports, even when nested.
struct PathScope {
    parent: usize,
    module: usize,
}

#[inline(never)]
fn path_segment(word: &str) -> bool {
    matches!(word, "crate" | "self" | "super" | "Self")
        || (!crate::project::rust_keyword(word)
            && !matches!(
                word,
                "yield"
                    | "abstract"
                    | "become"
                    | "box"
                    | "do"
                    | "final"
                    | "macro"
                    | "override"
                    | "priv"
                    | "typeof"
                    | "unsized"
                    | "virtual"
            ))
}

/// Collect only names matching a candidate crate. Resolve after the scan so
/// declaration order cannot affect earlier paths, including glob imports.
#[inline(never)]
pub(crate) fn scan_paths(
    source: &str,
    offsets: &mut [Option<usize>],
    lookup: &dyn Fn(&str) -> Option<usize>,
) {
    use TokenKind::*;
    let mut offset = skip_shebang(source);
    let mut scopes = vec![PathScope {
        parent: 0,
        module: 0,
    }];
    let mut scope = 0;
    let mut modules = Vec::new();
    let mut bindings = Vec::new();
    let mut references = Vec::new();
    let mut globs = Vec::new();
    let mut importing = false;
    // Prefixes share their parent across grouped imports. Each separator
    // adds one segment, even when many glob leaves share a long prefix.
    let mut paths: Vec<(usize, Option<usize>, &str)> = Vec::new();
    let mut prefix: Option<usize> = None;
    let mut groups = Vec::new();
    let mut angles = Vec::new();
    let mut path_close = false;
    let mut prev = "";
    let mut before = "";
    let mut prev_start = 0;
    let mut prev_ident = false;
    let mut qualified = false;
    let mut absolute = false;
    while let Some((kind, start, mut end)) = next_non_trivia(source, &mut offset) {
        let pair = matches!(kind, Colon | Dot)
            && source.as_bytes().get(end) == Some(&source.as_bytes()[start]);
        if pair {
            offset += 1;
            end += 1;
        }
        let text = &source[start..end];
        let name = prev.strip_prefix("r#").unwrap_or(prev);
        let ident = matches!(kind, Ident | RawIdent);
        let separator = kind == Colon && pair;
        let continuation = separator
            && (matches!(prev, ")" | "]") || path_close || (prev_ident && path_segment(prev)));
        if continuation
            && prev_ident
            && !qualified
            && !matches!(name, "crate" | "self" | "super" | "Self")
            && (prefix.is_none() || absolute)
            && let Some(i) = lookup(name)
        {
            if absolute {
                offsets[i].get_or_insert(prev_start);
            } else {
                references.push((scope, i, prev_start));
            }
        }

        // A matched type projection or turbofish continues a path. Comparisons,
        // return arrows and generic impl headers can precede absolute paths.
        path_close = false;
        match kind {
            Lt => angles.push(prev == "::" || (!prev_ident && !matches!(prev, ")" | "]"))),
            Gt if !matches!(prev, "-" | "=") => path_close = angles.pop().unwrap_or(false),
            Semi | OpenBrace | CloseBrace => angles.clear(),
            _ => {}
        }
        if before == "extern" && prev == "crate" && ident {
            let external = text.strip_prefix("r#").unwrap_or(text);
            if !matches!(
                external,
                "self" | "std" | "core" | "alloc" | "proc_macro" | "test"
            ) && let Some(i) = lookup(external)
            {
                offsets[i].get_or_insert(start);
            }
        }
        if text == "use" || (prev == "extern" && text == "crate") {
            importing = true;
        }
        // Precise capture bounds (impl Trait + use<T>) are not imports.
        if prev == "use" && kind == Lt {
            importing = false;
        }
        if importing {
            if prev_ident
                && matches!(kind, Semi | Comma | CloseBrace)
                && matches!(before, "::" | "as" | "{" | ",")
            {
                // In ext::{self}, ext is the imported root itself. Only
                // a nested self leaf (a::ext::{self}) shadows another ext.
                let bound = match (prev, prefix) {
                    ("self", Some(id)) if paths[id].1.is_some() => paths[id].2,
                    _ => name,
                };
                if bound != "_"
                    && let Some(i) = lookup(bound)
                {
                    bindings.push((scope, i));
                }
            }
            match kind {
                Colon if pair => {
                    // A leading :: forces external resolution.
                    paths.push((scope, prefix, if continuation { name } else { "" }));
                    prefix = Some(paths.len() - 1);
                }
                OpenBrace => groups.push(prefix),
                CloseBrace => prefix = groups.pop().flatten(),
                Comma => prefix = groups.last().copied().flatten(),
                Star => globs.extend(prefix),
                Semi => {
                    prefix = None;
                    importing = false;
                    groups.clear();
                }
                _ => {}
            }
        } else {
            let module = before == "mod" && prev_ident;
            if module
                && matches!(kind, OpenBrace | Semi)
                && let Some(i) = lookup(name)
            {
                bindings.push((scope, i));
            }
            if kind == OpenBrace {
                let child = scopes.len();
                if module {
                    modules.push((scope, name, child));
                }
                scopes.push(PathScope {
                    parent: scope,
                    module: if module { child } else { scopes[scope].module },
                });
                scope = child;
            } else if kind == CloseBrace {
                scope = scopes[scope].parent;
            }
        }
        if ident {
            absolute &= prev == "::";
            qualified = matches!(prev, "." | "$") || (prev == "::" && !absolute);
        } else {
            absolute = separator && !continuation;
        }
        before = prev;
        prev = text;
        prev_start = start;
        prev_ident = ident;
    }

    // Keep one edge per glob instead of copying a module's bindings into
    // every importer. Never infer bindings for an unknown external glob.
    sort_by_stable(&mut bindings, Ord::cmp);
    let mut imports = Vec::new();
    if !globs.is_empty() {
        sort_by_stable(&mut modules, Ord::cmp);
        // Resolve shared prefixes once in parent-first order, after all
        // inline modules are known. Failed prefixes stay unresolved.
        let mut targets: Vec<Option<usize>> = Vec::with_capacity(paths.len());
        for &(at, parent, name) in &paths {
            let module = scopes[at].module;
            let base = parent.map_or(Some(module), |id| targets[id]);
            targets.push(base.and_then(|owner| match name {
                "crate" if parent.is_none() => Some(0),
                "self" if parent.is_none() => Some(module),
                "super" if owner != 0 => Some(scopes[scopes[owner].parent].module),
                _ => {
                    let child = |scope| {
                        modules
                            .binary_search_by_key(&(scope, name), |&(parent, id, _)| (parent, id))
                            .ok()
                            .map(|index| modules[index].2)
                    };
                    if parent.is_none() && at != module {
                        child(at).or_else(|| child(owner))
                    } else {
                        child(owner)
                    }
                }
            }));
        }
        for id in globs {
            if let Some(target) = targets[id] {
                imports.push((paths[id].0, target));
            }
        }
        sort_by_stable(&mut imports, Ord::cmp);
        imports.dedup();
    }
    for (mut at, i, start) in references {
        loop {
            let first = imports.partition_point(|&(owner, _)| owner < at);
            if bindings.binary_search(&(at, i)).is_ok()
                || imports[first..]
                    .iter()
                    .take_while(|&&(owner, _)| owner == at)
                    .any(|&(_, target)| bindings.binary_search(&(target, i)).is_ok())
            {
                break;
            }
            if at == scopes[at].module {
                offsets[i] = Some(start.min(offsets[i].unwrap_or(start)));
                break;
            }
            at = scopes[at].parent;
        }
    }
}

/// First one-based location of an unshadowed path root.
pub fn path_root_location(source: &str, name: &str) -> Option<(usize, usize)> {
    let mut first = [None];
    scan_paths(source, &mut first, &|root| (root == name).then_some(0));
    let start = first[0]?;
    let prefix = &source[..start];
    let line_start = prefix.rfind('\n').map_or(0, |pos| pos + 1);
    Some((
        line_at(source, start),
        prefix[line_start..].chars().count() + 1,
    ))
}

/// First line where `name::` starts a path, as in `use name::item` or `name::call()`.
pub fn path_root_line(source: &str, name: &str) -> Option<usize> {
    path_root_location(source, name).map(|(line, _)| line)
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

/// Parses a non-negative decimal integer literal (allowing Rust `_` digit
/// separators after the first digit) without pulling in generic radix parsers.
fn parse_decimal_u128(text: &str) -> Option<u128> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_digit() {
        return None;
    }
    let mut value = 0u128;
    for &b in bytes {
        if b == b'_' {
            continue;
        }
        if !b.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add((b - b'0') as u128)?;
    }
    Some(value)
}

/// A contract constant outside the parameter or return type can never hold.
/// Uses the portable 32-bit upper bound (`u32::MAX`) for `usize` so CLI (64-bit)
/// and WebAssembly (32-bit) produce identical lowering decisions.
fn fits(ty: &str, number: u128) -> bool {
    let max = match ty {
        "u8" => u8::MAX.into(),
        "u16" => u16::MAX.into(),
        "u32" | "usize" => u32::MAX.into(),
        "u64" => u64::MAX.into(),
        _ => u128::MAX,
    };
    number <= max
}

fn position(span: Span) -> usize {
    span.byte_range().start
}

/// Advances past leading whitespace, non-outer comments (including `//!` and
/// `/*! ... */` inner doc comments), and `#![doc = ...]` inner attributes at
/// the top of a block, stopping before any outer doc comment (`///` or
/// `/** ... */`) belonging to the first inner item or statement.
fn after_inner_doc_attrs(source: &str, start: usize, limit: usize) -> usize {
    let mut offset = start;
    while offset < limit {
        let rest = &source[offset..limit];
        let tok = rustc_lexer::first_token(rest);
        match tok.kind {
            TokenKind::Whitespace => {
                offset += tok.len;
                continue;
            }
            TokenKind::LineComment => {
                let comment = &rest[..tok.len];
                // `///` (but not `////`) is an outer doc comment for the next item.
                if comment.starts_with("///") && !comment.starts_with("////") {
                    break;
                }
                offset += tok.len;
                continue;
            }
            TokenKind::BlockComment { .. } => {
                let comment = &rest[..tok.len];
                // `/** ... */` (but not `/**/` or `/*** ... */`) is an outer doc comment.
                if comment.starts_with("/**") && !comment.starts_with("/***") && comment != "/**/" {
                    break;
                }
                offset += tok.len;
                continue;
            }
            _ => {}
        }
        // Rust accepts trivia between all three tokens of an inner attribute.
        let bounded = &source[..limit];
        let mut cursor = offset + 1;
        if rest.starts_with('#')
            && let Some((TokenKind::Not, _, _)) = next_non_trivia(bounded, &mut cursor)
            && let Some((TokenKind::OpenBracket, _, _)) = next_non_trivia(bounded, &mut cursor)
        {
            let mut depth = 1usize;
            while let Some((kind, _, _)) = next_token_raw(bounded, &mut cursor) {
                match kind {
                    TokenKind::OpenBracket => depth += 1,
                    TokenKind::CloseBracket => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            offset = cursor;
            continue;
        }
        break;
    }
    offset
}

fn is_safe_checked_attr(attr: &syn::Attribute) -> bool {
    let p = attr.path();
    p.is_ident("doc")
        || p.is_ident("inline")
        || p.is_ident("must_use")
        || p.is_ident("cold")
        || p.is_ident("track_caller")
        || p.is_ident("allow")
        || p.is_ident("expect")
        || p.is_ident("warn")
        || p.is_ident("deny")
}

// Entry checks need one insertion, tail checks wrap the expression in two.
// Store both inline instead of allocating a vector per clause.
struct ContractEdit {
    start: usize,
    end: usize,
    prefix: String,
    suffix: String,
}

fn check_clause(
    source: &str,
    function: &syn::ItemFn,
    clause: &Clause<'_>,
    binding_risk: bool,
) -> Option<ContractEdit> {
    if !clause.qualifier.is_empty() || !matches!(clause.kind, "requires" | "ensures") {
        return None;
    }
    // No generated statements inside const/async/foreign functions, or signatures
    // whose gates or macros can change the contract's evaluation context.
    // Standard doc/lint/hint attributes do not alter contract evaluation semantics.
    let sig = &function.sig;
    if sig.constness.is_some()
        || sig.asyncness.is_some()
        || sig.abi.is_some()
        || sig.generics.lt_token.is_some()
        || function
            .attrs
            .iter()
            .any(|attr| !is_safe_checked_attr(attr))
    {
        return None;
    }
    let mut terms = clause.proposition.split_whitespace();
    let (Some(name), Some("≡"), Some(decimal), None) =
        (terms.next(), terms.next(), terms.next(), terms.next())
    else {
        return None;
    };
    let number = parse_decimal_u128(decimal)?;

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
        let open_end = function.block.brace_token.span.open().byte_range().end;
        let has_inner_doc = function
            .attrs
            .iter()
            .any(|attr| matches!(attr.style, syn::AttrStyle::Inner(_)));
        let at = if has_inner_doc {
            let close_start = function.block.brace_token.span.close().byte_range().start;
            after_inner_doc_attrs(source, open_end, close_start)
        } else {
            open_end
        };
        let prefix = if binding_risk {
            format!(
                "\n    {{ ::core::assert!(::core::convert::identity::<::core::primitive::{ty}>({name}) == {number}{ty}, \"UnRattle requires failed\"); }}\n"
            )
        } else {
            let cast = contract_cast(&ty);
            format!(
                "\n    {{ let value: ::core::primitive::{ty} = {name}; ::core::assert!(value{cast} == {number}u128, \"UnRattle requires failed\"); }}\n"
            )
        };
        return Some(ContractEdit {
            start: at,
            end: at,
            prefix,
            suffix: String::new(),
        });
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
    // A successful unsigned equality determines the exact return value.
    // identity supplies the original type context and evaluates the tail once.
    let (prefix, suffix) = if binding_risk {
        (
            format!("{{ ::core::assert!(::core::convert::identity::<::core::primitive::{ty}>("),
            format!(") == {number}{ty}, \"UnRattle ensures failed\"); {number}{ty} }}"),
        )
    } else {
        let cast = contract_cast(&ty);
        (
            format!("{{ let value: ::core::primitive::{ty} = "),
            format!(
                "; ::core::assert!(value{cast} == {number}u128, \"UnRattle ensures failed\"); value }}"
            ),
        )
    };
    Some(ContractEdit {
        start,
        end,
        prefix,
        suffix,
    })
}

fn contract_cast(ty: &str) -> &'static str {
    if ty == "u128" {
        ""
    } else {
        " as ::core::primitive::u128"
    }
}

fn is_ident(text: &str) -> bool {
    let text = text.strip_prefix("r#").unwrap_or(text);
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
        && text != "_"
}

fn has_send_bound(source: &str, tokens: &[Token]) -> bool {
    let text = |i: usize| tokens.get(i).map(|t| t.text(source));
    tokens.iter().enumerate().any(|(i, token)| {
        let prev = i.checked_sub(1).and_then(text);
        let tok = token.text(source);
        (tok == "Send" && matches!(prev, Some("+" | ":"))) || (tok == "spawn" && prev == Some(":"))
    })
}

fn non_send_marker(source: &str, slice: &[Token]) -> Option<&'static str> {
    for (i, token) in slice.iter().enumerate() {
        let prev = i
            .checked_sub(1)
            .and_then(|k| slice.get(k))
            .map(|t| t.text(source));
        let next = slice.get(i + 1).map(|t| t.text(source));
        match token.text(source) {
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

fn split_top_level_commas<'a>(source: &str, slice: &'a [Token]) -> Vec<&'a [Token]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, token) in slice.iter().enumerate() {
        match token.text(source) {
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

fn unwrap_parens<'a>(source: &str, slice: &'a [Token]) -> Option<&'a [Token]> {
    if slice.len() >= 2 && slice.first()?.text(source) == "(" && slice.last()?.text(source) == ")" {
        let mut depth = 0usize;
        for (i, token) in slice.iter().enumerate() {
            match token.text(source) {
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

fn find_stmt_end(source: &str, tokens: &[Token], start: usize, limit: usize) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i < limit {
        match tokens[i].text(source) {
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

fn is_plain_assign(source: &str, tokens: &[Token], i: usize) -> bool {
    if tokens[i].text(source) != "=" {
        return false;
    }
    let prev = i
        .checked_sub(1)
        .and_then(|k| tokens.get(k))
        .map(|t| t.text(source));
    let next = tokens.get(i + 1).map(|t| t.text(source));
    !matches!(
        prev,
        Some("=" | "!" | "<" | ">" | "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^")
    ) && !matches!(next, Some("=" | ">"))
}

fn find_fn_body_open(
    source: &str,
    tokens: &[Token],
    start: usize,
    limit: usize,
    matcher: &mut DelimMatcher,
) -> Option<usize> {
    let mut j = start;
    while j < limit {
        match tokens[j].text(source) {
            "(" => {
                j = matcher
                    .find_close(source, tokens, j, "(", ")")
                    .map_or(limit, |end| end + 1);
            }
            "[" => {
                j = matcher
                    .find_close(source, tokens, j, "[", "]")
                    .map_or(limit, |end| end + 1);
            }
            "{" => return Some(j),
            ";" => return None,
            _ => j += 1,
        }
    }
    None
}

/// Scans past `|...|` closure parameters starting at `open_pipe`, respecting
/// nested delimiters (e.g. `|a: [u8; 1 | 2]|`), returning the token index
/// immediately after the closing `|`.
fn closure_body_start(
    source: &str,
    tokens: &[Token],
    open_pipe: usize,
    end: usize,
) -> Option<usize> {
    if tokens.get(open_pipe).map(|t| t.text(source)) != Some("|") {
        return None;
    }
    let mut k = open_pipe + 1;
    let mut pdepth = 0usize;
    while k < end {
        match tokens[k].text(source) {
            "(" | "[" | "{" => pdepth += 1,
            ")" | "]" | "}" => pdepth = pdepth.saturating_sub(1),
            "|" if pdepth == 0 => return Some(k + 1),
            _ => {}
        }
        k += 1;
    }
    None
}

/// Scans to the end of an expression-bodied closure (`async [move] |...| expr`),
/// stopping at a top-level `,`, `;`, or enclosing closing delimiter.
fn find_expr_closure_end(source: &str, tokens: &[Token], body_start: usize, end: usize) -> usize {
    let mut expr_depth = 0usize;
    let mut m = body_start;
    while m < end {
        match tokens[m].text(source) {
            "(" | "[" | "{" => expr_depth += 1,
            ")" | "]" | "}" => {
                if expr_depth == 0 {
                    return m;
                }
                expr_depth -= 1;
            }
            "," | ";" if expr_depth == 0 => return m,
            _ => {}
        }
        m += 1;
    }
    end
}

/// Detects Rattle-vs-rustc async `Send` mismatches where a `mut` local holding a
/// `!Send` value (such as `Rc` or a raw pointer) is reassigned after an `.await`.
/// Rattle uses precise liveness and allows this when moved out before `.await`,
/// whereas `rustc` conservatively keeps the local in the generator's `Send` check.
fn async_send_reassignments(
    source: &str,
    lines: &mut LazyLines,
    tokens: &[Token],
    matcher: &mut DelimMatcher,
) -> Vec<AsyncSendIssue> {
    let mut issues = Vec::new();
    let token_at = |i: usize| tokens.get(i).map(|t| t.text(source));
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text(source) != "async" {
            i += 1;
            continue;
        }
        let body_span = if token_at(i + 1) == Some("fn") {
            find_fn_body_open(source, tokens, i + 2, tokens.len(), matcher).and_then(|open| {
                matcher
                    .find_close(source, tokens, open, "{", "}")
                    .map(|close| (open + 1, close))
            })
        } else if token_at(i + 1) == Some("{") {
            matcher
                .find_close(source, tokens, i + 1, "{", "}")
                .map(|close| (i + 2, close))
        } else if token_at(i + 1) == Some("move") && token_at(i + 2) == Some("{") {
            matcher
                .find_close(source, tokens, i + 2, "{", "}")
                .map(|close| (i + 3, close))
        } else {
            let mut k = i + 1;
            if token_at(k) == Some("move") {
                k += 1;
            }
            if let Some(body_start) = closure_body_start(source, tokens, k, tokens.len()) {
                if token_at(body_start) == Some("{") {
                    matcher
                        .find_close(source, tokens, body_start, "{", "}")
                        .map(|close| (body_start + 1, close))
                } else if token_at(body_start) == Some("-") && token_at(body_start + 1) == Some(">")
                {
                    find_fn_body_open(source, tokens, body_start + 2, tokens.len(), matcher)
                        .and_then(|open| {
                            matcher
                                .find_close(source, tokens, open, "{", "}")
                                .map(|close| (open + 1, close))
                        })
                } else if body_start < tokens.len() {
                    let expr_end = find_expr_closure_end(source, tokens, body_start, tokens.len());
                    Some((body_start, expr_end))
                } else {
                    None
                }
            } else {
                None
            }
        };
        let Some((body_start, body_end)) = body_span else {
            i += 1;
            continue;
        };
        scan_async_body(
            source,
            lines,
            tokens,
            body_start,
            body_end,
            matcher,
            &mut issues,
        );
        i = body_start;
    }
    issues
}

/// If `tokens[j]` starts a nested async block/fn/closure (braced or expression-bodied)
/// or nested synchronous `fn` item, returns the token index immediately after it.
fn skip_nested_async_or_fn(
    source: &str,
    tokens: &[Token],
    j: usize,
    end: usize,
    matcher: &mut DelimMatcher,
) -> Option<usize> {
    let text = tokens[j].text(source);
    if text == "async" {
        let next = tokens.get(j + 1).map(|t| t.text(source));
        if next == Some("{") {
            return matcher
                .find_close(source, tokens, j + 1, "{", "}")
                .map(|close| (close + 1).min(end));
        }
        if next == Some("move") && tokens.get(j + 2).map(|t| t.text(source)) == Some("{") {
            return matcher
                .find_close(source, tokens, j + 2, "{", "}")
                .map(|close| (close + 1).min(end));
        }
        if next == Some("fn") {
            let open = find_fn_body_open(source, tokens, j + 2, end, matcher)?;
            return matcher
                .find_close(source, tokens, open, "{", "}")
                .map(|close| (close + 1).min(end));
        }
        let mut k = j + 1;
        if tokens.get(k).map(|t| t.text(source)) == Some("move") {
            k += 1;
        }
        if let Some(body_start) = closure_body_start(source, tokens, k, end) {
            let after = tokens.get(body_start).map(|t| t.text(source));
            if after == Some("{") {
                return matcher
                    .find_close(source, tokens, body_start, "{", "}")
                    .map(|close| (close + 1).min(end));
            }
            if after == Some("-") && tokens.get(body_start + 1).map(|t| t.text(source)) == Some(">")
            {
                let open = find_fn_body_open(source, tokens, body_start + 2, end, matcher)?;
                return matcher
                    .find_close(source, tokens, open, "{", "}")
                    .map(|close| (close + 1).min(end));
            }
            // Expression-bodied `async [move] |...| expr`: scan to `,`, `;`, or enclosing closer.
            return Some(find_expr_closure_end(source, tokens, body_start, end));
        }
    } else if text == "fn"
        && tokens.get(j + 1).is_some_and(|t| is_ident(t.text(source)))
        && let Some(open) = find_fn_body_open(source, tokens, j + 2, end, matcher)
        && let Some(close) = matcher.find_close(source, tokens, open, "{", "}")
    {
        return Some((close + 1).min(end));
    }
    None
}

/// Finds the first `.await` directly inside `tokens[start..end]` (skipping any
/// nested async blocks/closures/functions and nested sync functions).
fn first_direct_await(
    source: &str,
    tokens: &[Token],
    start: usize,
    end: usize,
    matcher: &mut DelimMatcher,
) -> Option<usize> {
    let mut k = start;
    while k < end {
        if let Some(next_k) = skip_nested_async_or_fn(source, tokens, k, end, matcher) {
            k = next_k;
            continue;
        }
        if tokens[k].text(source) == "." && k + 1 < end && tokens[k + 1].text(source) == "await" {
            return Some(tokens[k + 1].start());
        }
        k += 1;
    }
    None
}

fn scan_async_body(
    source: &str,
    lines: &mut LazyLines,
    tokens: &[Token],
    start: usize,
    end: usize,
    matcher: &mut DelimMatcher,
    issues: &mut Vec<AsyncSendIssue>,
) {
    struct Binding<'a> {
        name: &'a str,
        depth: usize,
        non_send: Option<&'static str>,
        saw_await: Option<usize>,
        reported: bool,
    }

    let mut bindings: Vec<Binding<'_>> = Vec::new();
    let mut depth = 0usize;
    let mut stmt_start = start;
    let mut j = start;
    while j < end {
        if let Some(next_j) = skip_nested_async_or_fn(source, tokens, j, end, matcher) {
            j = next_j;
            continue;
        }
        let text = tokens[j].text(source);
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
            "." if tokens.get(j + 1).map(|t| t.text(source)) == Some("await") => {
                let offset = tokens[j + 1].start();
                for binding in &mut bindings {
                    if binding.saw_await.is_none() {
                        binding.saw_await = Some(offset);
                    }
                }
            }
            "let" => {
                let stmt_end = find_stmt_end(source, tokens, j + 1, end);
                // Split `let <pat> [: <ty>] [= <init>] ;`
                let mut eq_pos = None;
                let mut colon_pos = None;
                let mut pdepth = 0usize;
                for k in j + 1..stmt_end {
                    match tokens[k].text(source) {
                        "(" | "[" | "{" => pdepth += 1,
                        ")" | "]" | "}" => pdepth = pdepth.saturating_sub(1),
                        ":" if pdepth == 0
                            && colon_pos.is_none()
                            && eq_pos.is_none()
                            && tokens.get(k + 1).map(|t| t.text(source)) != Some(":") =>
                        {
                            colon_pos = Some(k);
                        }
                        "=" if pdepth == 0 && is_plain_assign(source, tokens, k) => {
                            eq_pos = Some(k);
                            break;
                        }
                        _ => {}
                    }
                }
                // Any direct `.await` inside the initializer executes before the new
                // binding is introduced, so it marks previously declared bindings.
                if let Some(eq) = eq_pos
                    && let Some(await_off) =
                        first_direct_await(source, tokens, eq + 1, stmt_end, matcher)
                {
                    for binding in &mut bindings {
                        if binding.saw_await.is_none() {
                            binding.saw_await = Some(await_off);
                        }
                    }
                }
                let pat_end = colon_pos.or(eq_pos).unwrap_or(stmt_end);
                let pat = &tokens[j + 1..pat_end];
                let ty_slice = colon_pos.map(|c| &tokens[c + 1..eq_pos.unwrap_or(stmt_end)]);
                let init_slice = eq_pos.map(|e| &tokens[e + 1..stmt_end]);

                if let (Some(pat_inner), Some(init_inner)) = (
                    unwrap_parens(source, pat),
                    init_slice.and_then(|s| unwrap_parens(source, s)),
                ) {
                    let pat_parts = split_top_level_commas(source, pat_inner);
                    let init_parts = split_top_level_commas(source, init_inner);
                    let ty_parts = ty_slice
                        .and_then(|s| unwrap_parens(source, s))
                        .map(|s| split_top_level_commas(source, s));
                    for (idx, part) in pat_parts.iter().enumerate() {
                        for k in 0..part.len() {
                            if part[k].text(source) == "mut"
                                && let Some(name) = part.get(k + 1)
                                && is_ident(name.text(source))
                            {
                                let non_send = init_parts
                                    .get(idx)
                                    .and_then(|s| non_send_marker(source, s))
                                    .or_else(|| {
                                        ty_parts
                                            .as_ref()
                                            .and_then(|tp| tp.get(idx))
                                            .and_then(|s| non_send_marker(source, s))
                                    });
                                bindings.push(Binding {
                                    name: name.text(source),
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
                        .and_then(|s| non_send_marker(source, s))
                        .or_else(|| ty_slice.and_then(|s| non_send_marker(source, s)));
                    for k in 0..pat.len() {
                        if pat[k].text(source) == "mut"
                            && let Some(name) = pat.get(k + 1)
                            && is_ident(name.text(source))
                        {
                            bindings.push(Binding {
                                name: name.text(source),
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
            "=" if is_plain_assign(source, tokens, j) => {
                let lhs = &tokens[stmt_start..j];
                let stmt_end = find_stmt_end(source, tokens, j + 1, end);
                let rhs = &tokens[j + 1..stmt_end];
                if let (Some(lhs_inner), Some(rhs_inner)) =
                    (unwrap_parens(source, lhs), unwrap_parens(source, rhs))
                {
                    let lhs_parts = split_top_level_commas(source, lhs_inner);
                    let rhs_parts = split_top_level_commas(source, rhs_inner);
                    for (idx, part) in lhs_parts.iter().enumerate() {
                        let rhs_ns = rhs_parts.get(idx).and_then(|s| non_send_marker(source, s));
                        if part.len() == 1 && is_ident(part[0].text(source)) {
                            let target = part[0].text(source);
                            for b in bindings.iter_mut().rev() {
                                if b.name == target {
                                    if !b.reported
                                        && let Some(await_off) = b.saw_await
                                        && let Some(ns) = b.non_send.or(rhs_ns)
                                    {
                                        b.reported = true;
                                        let idx = lines.get(source);
                                        let (await_line, await_col) =
                                            idx.line_col_at(source, await_off);
                                        issues.push(AsyncSendIssue {
                                            await_line,
                                            await_col,
                                            name: b.name.to_owned(),
                                            assign_line: idx.line_at(part[0].start()),
                                            non_send_type: ns,
                                        });
                                    }
                                    break;
                                }
                            }
                        }
                    }
                } else if lhs.len() == 1 && is_ident(lhs[0].text(source)) {
                    let target = lhs[0].text(source);
                    let rhs_ns = non_send_marker(source, rhs);
                    for b in bindings.iter_mut().rev() {
                        if b.name == target {
                            if !b.reported
                                && let Some(await_off) = b.saw_await
                                && let Some(ns) = b.non_send.or(rhs_ns)
                            {
                                b.reported = true;
                                let idx = lines.get(source);
                                let (await_line, await_col) = idx.line_col_at(source, await_off);
                                issues.push(AsyncSendIssue {
                                    await_line,
                                    await_col,
                                    name: b.name.to_owned(),
                                    assign_line: idx.line_at(lhs[0].start()),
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
fn rattle_pin_param_offsets(
    source: &str,
    tokens: &[Token],
    matcher: &mut DelimMatcher,
) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text(source) == "fn" {
            let mut j = i + 1;
            while j < tokens.len() && !matches!(tokens[j].text(source), "(" | "{" | ";") {
                j += 1;
            }
            if j < tokens.len()
                && tokens[j].text(source) == "("
                && let Some(close) = matcher.find_close(source, tokens, j, "(", ")")
            {
                let mut depth = 0usize;
                for k in j + 1..close {
                    match tokens[k].text(source) {
                        "(" | "[" | "{" => depth += 1,
                        ")" | "]" | "}" => depth = depth.saturating_sub(1),
                        "pin"
                            if depth == 0
                                && matches!(tokens[k - 1].text(source), "(" | ",")
                                && (tokens.get(k + 1).map(|t| t.text(source)) == Some("self")
                                    || (tokens.get(k + 1).map(|t| t.text(source))
                                        == Some("mut")
                                        && tokens.get(k + 2).map(|t| t.text(source))
                                            == Some("self"))
                                    || (tokens
                                        .get(k + 1)
                                        .is_some_and(|t| is_ident(t.text(source)))
                                        && tokens.get(k + 2).map(|t| t.text(source))
                                            == Some(":"))) =>
                        {
                            offsets.push(tokens[k].start());
                        }
                        _ => {}
                    }
                }
                i = close + 1;
                continue;
            }
            if j >= tokens.len() {
                break;
            }
        }
        i += 1;
    }
    offsets
}

/// Detects Rattle's named impl alias syntax (`impl ... for ... as Name {`).
fn rattle_named_impl_offsets(source: &str, tokens: &[Token]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text(source) == "impl" {
            let mut j = i + 1;
            let mut saw_for = false;
            let mut depth = 0usize;
            while j < tokens.len() {
                let text = tokens[j].text(source);
                let is_arrow = text == ">"
                    && j > 0
                    && matches!(tokens[j - 1].text(source), "-" | "=")
                    && tokens[j - 1].end() == tokens[j].start();
                match text {
                    "(" | "[" | "<" => depth += 1,
                    ")" | "]" => depth = depth.saturating_sub(1),
                    ">" if !is_arrow => depth = depth.saturating_sub(1),
                    "for" if depth == 0 => saw_for = true,
                    "as" if depth == 0 && saw_for => {
                        offsets.push(tokens[j].start());
                        break;
                    }
                    "{" | ";" if depth == 0 => break,
                    _ => {}
                }
                j += 1;
            }
            if j >= tokens.len() {
                break;
            }
            i = j + 1;
            continue;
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
    fn trivia_fast_path_matches_raw_lexer_offsets() {
        for gap in [
            " ",
            "\t\r\n",
            "\u{b}\u{c}",
            "\u{85}",
            "\u{200e}",
            "\u{2028}",
            " /*a*/ //b\n ",
            "\u{a0}",
        ] {
            let source = format!("{gap}雪{gap}::{gap}r#name{gap}({gap}c\"a b\"){gap}");
            let (mut raw, mut fast) = (0, 0);
            loop {
                let expected = std::iter::from_fn(|| next_token_raw(&source, &mut raw))
                    .find(|(kind, _, _)| !trivia(*kind));
                assert_eq!(next_non_trivia(&source, &mut fast), expected);
                assert_eq!(fast, raw);
                if expected.is_none() {
                    break;
                }
            }
        }
    }

    #[test]
    fn only_path_segments_continue_through_a_separator() {
        for keyword in [
            "if", "match", "while", "break", "else", "unsafe", "move", "static", "ref", "loop",
            "async", "await", "yield", "return", "as", "impl", "fn", "struct", "true", "false",
        ] {
            let source = format!("{keyword} ::ext::K");
            assert_eq!(
                path_root_location(&source, "ext"),
                Some((1, keyword.len() + 4)),
                "{source}"
            );
        }
        for builtin in ["self", "std", "core", "alloc", "proc_macro", "test"] {
            assert_eq!(
                path_root_location(&format!("extern crate {builtin};"), builtin),
                None
            );
        }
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
    fn cfg_attr_path_is_retained_when_module_path_is_valid() {
        let source = "#[cfg_attr(unix, path = \"unix.rs\")]\nmod platform;\n";
        let result = convert(source, false, false, Mode::Strict);
        assert!(
            result
                .findings
                .iter()
                .all(|finding| finding.code != "UR4006"),
            "supported cfg_attr path was rejected: {:?}",
            result
                .findings
                .iter()
                .map(|f| &f.message)
                .collect::<Vec<_>>()
        );
        assert!(result.module_refs.iter().any(|reference| matches!(
            reference,
            ModuleRef::ConditionalPaths { raw_paths, .. }
                if raw_paths.iter().any(|(_, _, path)| path == "unix.rs")
        )));
    }

    #[test]
    fn conditional_path_errors_distinguish_duplicates_from_non_literals() {
        for (args, message) in [
            (
                r#"path = "ok.rs", path = "other.rs""#,
                "Duplicate path attributes",
            ),
            ("path = 42", "requires a string literal path"),
        ] {
            let source = format!("#[cfg_attr(unix, {args})]\nmod child;");
            let result = convert(&source, false, false, Mode::Strict);
            let error = result.findings.iter().find(|f| f.code == "UR4006").unwrap();
            assert!(error.message.contains(message), "{}", error.message);
        }
    }

    #[test]
    fn mixed_cfg_attr_paths_reject_atomically_without_partial_reference() {
        let source = "#[cfg_attr(unix, path = \"unix.rs\", path = concat!(\"b\", \".rs\"))]\nmod platform;\n";
        let result = convert(source, false, false, Mode::Strict);
        assert!(
            result
                .findings
                .iter()
                .any(|finding| finding.code == "UR4006")
        );
        assert!(
            !result
                .findings
                .iter()
                .any(|finding| finding.code == "UR5101"),
            "findings: {:?}",
            result
                .findings
                .iter()
                .map(|finding| (finding.code, finding.line, finding.col))
                .collect::<Vec<_>>()
        );
        assert!(
            !result
                .module_refs
                .iter()
                .any(|reference| matches!(reference, ModuleRef::ConditionalPaths { .. }))
        );
    }

    #[test]
    fn expression_attribute_locations() {
        let source = "fn f<T>() where T: Copy { let _ = {
  # /* gap */ ![allow(unused)] fn nested() { #![allow(unused)] } mod m { #![allow(unused)] } }; match 1 { _ => { #![allow(unused)] } }; }";
        let result = convert(source, false, true, Mode::Strict);
        let hits: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.code == "UR5102")
            .map(|f| (f.line, f.col))
            .collect();
        assert_eq!(
            hits,
            [
                (2, Some(3)),
                (
                    2,
                    Some(source.lines().nth(1).unwrap().rfind('#').unwrap() + 1)
                )
            ]
        );
    }

    #[test]
    fn stable_inner_attribute_positions() {
        let source = "fn f() { #![allow(unused)] unsafe { #![allow(unused)] } async move { #![allow(unused)] }; const { #![allow(unused)] }; loop { #![allow(unused)] break; } drop({ #![allow(unused)] }); }";
        assert!(
            !convert(source, false, true, Mode::Strict)
                .findings
                .iter()
                .any(|f| f.code == "UR5102")
        );
    }

    #[test]
    fn closure_inner_attributes_are_rejected_with_exact_location() {
        let src = "#![dialect(Rust)]\nfn main() {\n    let f = || {\n        # ![allow(dead_code)]\n        1\n    };\n    fn nested() {\n        #![allow(dead_code)]\n    }\n}\n";
        let result = convert(src, true, true, Mode::Strict);
        let finding = result
            .findings
            .iter()
            .find(|f| f.code == "UR5102")
            .expect("closure inner attribute diagnostic");
        assert_eq!(finding.line, 4);
        assert_eq!(finding.col, Some(9));
        assert!(finding.snippet.as_deref().unwrap().contains("# ![allow"));
        assert!(
            finding
                .suggestion
                .as_deref()
                .unwrap()
                .contains("helper function")
        );
        assert!(
            !result
                .findings
                .iter()
                .any(|f| f.code == "UR5102" && f.line == 8)
        );
    }

    #[test]
    fn closure_inner_attribute_after_const_generic_return_type_is_located() {
        let src = "#![dialect(Rust)]\nstruct Foo<const N: usize>;\nfn main() {\n    let f = || -> Foo<{3}> { #![allow(dead_code)] Foo };\n}\n";
        let result = convert(src, true, true, Mode::Strict);
        let found: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.code == "UR5102")
            .collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 4);
        assert_eq!(found[0].col, Some(30));
    }

    #[test]
    fn closure_inner_attributes_in_nested_return_type_closures_are_both_flagged() {
        let src = "#![dialect(Rust)]\nfn main() {\n    let f = || -> [u8; { let _g = || { #![allow(dead_code)] 1 }; 3 }] {\n        #![allow(dead_code)]\n        [0; 3]\n    };\n}\n";
        let result = convert(src, true, true, Mode::Strict);
        let mut found: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.code == "UR5102")
            .map(|f| (f.line, f.col))
            .collect();
        found.sort();
        assert_eq!(found, [(3, Some(40)), (4, Some(9))]);
    }

    #[test]
    fn closure_inner_attribute_scanner_handles_expression_and_return_forms() {
        let cases = [
            (
                "fn main() { let f = |x| x + 1; fn ok() { #![allow(dead_code)] } }",
                false,
            ),
            (
                "fn main() { let f = |x: i32| -> Result<(), ()> { #![allow(dead_code)] Ok(()) }; }",
                true,
            ),
            (
                "fn main() { let f = move || { # ![allow(dead_code)] 1 }; }",
                true,
            ),
            (
                "fn main() { let f = async || { #![allow(dead_code)] 1 }; }",
                true,
            ),
            (
                "fn main() { let f = || { fn nested() { #![allow(dead_code)] } 1 }; }",
                false,
            ),
            (
                "fn main() { let _ = x | y; fn ok() { #![allow(dead_code)] } }",
                false,
            ),
            (
                "fn main() { let f = |x: u8| -> [u8; 3] { #![allow(dead_code)] [x; 3] }; }",
                true,
            ),
            (
                "fn main() { let f = |x: u8| -> Box<dyn Fn(u8) -> u8> { #![allow(dead_code)] Box::new(move |y| x + y) }; }",
                true,
            ),
            (
                "fn main() { let f = |g: fn(u8) -> u8| { #![allow(dead_code)] g(1) }; }",
                true,
            ),
            (
                "fn main() { let f = || { let g = |x: u8| { #![allow(dead_code)] x }; g(1) }; }",
                true,
            ),
            (
                "fn main() { let f = async move || { #![allow(dead_code)] 1 }; }",
                true,
            ),
            (
                "fn main() { let f = |x: u8| x; mod m { #![allow(dead_code)] } }",
                false,
            ),
            (
                "struct S; fn main() { let f = |x: u8| x; impl S { fn g(&self) { #![allow(dead_code)] } } }",
                false,
            ),
            (
                "fn main() { let f = || { mod m { #![allow(dead_code)] } 1 }; }",
                false,
            ),
            (
                "fn main() { let f = || { let s = \"#![allow(dead_code)]\"; /* #![allow(x)] */ 1 }; }",
                false,
            ),
            (
                "fn main() { let f = || -> [u8; { 1 + 2 }] { #![allow(dead_code)] [0; 3] }; }",
                true,
            ),
            (
                "fn main() { let f = || -> Foo<Bar<{ 1 }>> { #![allow(dead_code)] Foo }; }",
                true,
            ),
            (
                "fn main() { let f = || -> [u8; 1 << 1] { #![allow(dead_code)] [0; 2] }; }",
                true,
            ),
            (
                "fn main() { let f = || -> Box<dyn Fn(Foo<{ 2 }>) -> u8> { #![allow(dead_code)] todo!() }; }",
                true,
            ),
            (
                "fn main() { let f = || -> Foo<{3}> { Foo }; fn ok() { #![allow(dead_code)] } }",
                false,
            ),
            (
                "fn main() { let f = || -> Foo<{let _g = || 1; 3}> { #![allow(dead_code)] Foo }; }",
                true,
            ),
            (
                "fn main() { let f = || -> [u8; { let _g = || { 1 }; 3 }] { #![allow(dead_code)] [0;3] }; }",
                true,
            ),
            (
                "macro_rules! ty { ($t:ty) => {$t} } fn main() { let f = || -> ty!{u8} { #![allow(dead_code)] 1 }; }",
                true,
            ),
            (
                "fn main() { let f = || -> ! { #![allow(dead_code)] panic!() }; }",
                true,
            ),
            (
                "fn main() { let f = || -> [u8; { let _g = || { 1 }; 3 }] { [0;3] }; fn ok() { #![allow(dead_code)] } }",
                false,
            ),
        ];
        for (source, expected) in cases {
            let result = convert(source, false, true, Mode::Strict);
            assert_eq!(
                result.findings.iter().any(|f| f.code == "UR5102"),
                expected,
                "{source}"
            );
        }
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
        assert_eq!(names, vec!["match", "テスト", "win_only"]);
    }

    #[test]
    fn stack_safety_guard_rejects_deep_nesting_without_false_positives() {
        for (label, src) in [
            (
                "parens",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ let _ = {}1{}; }}\n",
                    "(".repeat(300),
                    ")".repeat(300)
                ),
            ),
            (
                "blocks",
                format!(
                    "#![dialect(Rust)]\nfn main() {}1;{}\n",
                    "{".repeat(300),
                    "}".repeat(300)
                ),
            ),
            (
                "generics_closed",
                format!(
                    "#![dialect(Rust)]\ntype T = {}u8{};\nfn main() {{}}\n",
                    "Option<".repeat(300),
                    ">".repeat(300)
                ),
            ),
            (
                "generics_unclosed",
                format!(
                    "#![dialect(Rust)]\ntype T = {}u8;\nfn main() {{}}\n",
                    "Option<".repeat(300)
                ),
            ),
            (
                "inline_mods",
                format!(
                    "#![dialect(Rust)]\n{}pub const X: u8 = 1;{}\nfn main() {{}}\n",
                    (0..300).map(|i| format!("mod m{i} {{")).collect::<String>(),
                    "}".repeat(300)
                ),
            ),
            (
                "unary_chain",
                format!(
                    "#![dialect(Rust)]\ntype T = {}u8;\nfn main() {{}}\n",
                    "&".repeat(200)
                ),
            ),
        ] {
            let res = convert(&src, true, true, Mode::Strict);
            let rej = res
                .findings
                .iter()
                .find(|f| f.disposition == Disposition::Rejected)
                .unwrap_or_else(|| panic!("{label}: expected stack-safety rejection"));
            assert!(
                rej.message.contains("stack-safety limit"),
                "{label}: {}",
                rej.message
            );
            assert!(rej.col.is_some() && rej.snippet.is_some(), "{label}");
        }

        // Valid wide/flat constructs must never trigger false positives.
        let tuple_cmp = format!(
            "#![dialect(Rust)]\nfn f(a: u8, b: u8) {{ let _ = ({}); }}\n",
            vec!["a < b"; 200].join(", ")
        );
        assert!(
            !convert(&tuple_cmp, true, false, Mode::Strict)
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        );
        let struct_cmp = format!(
            "#![dialect(Rust)]\nfn f(a: u8, b: u8) {{ let _ = S {{ {} }}; }}\n",
            (0..200)
                .map(|i| format!("f{i}: a < b"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        assert!(
            !convert(&struct_cmp, true, false, Mode::Strict)
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        );
    }

    #[test]
    fn raw_c_strings_inner_docs_usize_parity_nested_async_and_masked_unicode_cols() {
        // Raw C string hides keywords while non-string `cr#ident` is not treated as a raw C string.
        assert!(is_raw_c_str_start("cr\"ok\""));
        assert!(is_raw_c_str_start("cr##\"ok\"##"));
        assert!(!is_raw_c_str_start("cr#ident"));
        assert!(!is_raw_c_str_start("cr##"));
        let raw_c = "#![dialect(Rust)]\nfn main() {\n    let _ = cr#\"unsafe requires /* not a comment */\"#;\n    let _ = cr##\"ghost &pin mut\"##;\n}\n";
        let res = convert(raw_c, true, true, Mode::Strict);
        assert!(
            !res.findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected),
            "{:?}",
            res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
        );

        // Checked contracts with inner doc comments (`//!` and `/*! ... */`) lower cleanly.
        let inner_doc = "#![dialect(Rust)]\nfn 核验(数量: u8) -> u8\n    requires { 数量 ≡ 7 }\n    ensures { result ≡ 7 }\n{\n    //! Inner doc comment.\n    /*! Block inner doc. */\n    数量\n}\n";
        let res_doc = convert(inner_doc, true, false, Mode::Checked);
        assert!(
            !res_doc
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected),
            "{:?}",
            res_doc
                .findings
                .iter()
                .map(|f| &f.message)
                .collect::<Vec<_>>()
        );
        assert!(syn::parse_file(&res_doc.rust).is_ok(), "{}", res_doc.rust);

        // Portable usize bound (> u32::MAX) rejects identically on 64-bit native and 32-bit WASM.
        let big_usize =
            "#![dialect(Rust)]\nfn big(n: usize) -> usize requires { n ≡ 5000000000 } { n }\n";
        assert!(
            convert(big_usize, true, false, Mode::Checked)
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        );

        // Nested `async fn` and sync `fn` inside `async fn` must not cause false Send rejections.
        let nested_async = "use std::rc::Rc;\nasync fn ready() {}\nasync fn outer() {\n    let mut x = Rc::new(1);\n    async fn inner() { ready().await; }\n    fn sync_helper() { let mut y = Rc::new(2); y = Rc::new(3); let _ = y; }\n    x = Rc::new(2);\n    let _ = (x, inner, sync_helper);\n}\n";
        let async_res = convert(nested_async, false, false, Mode::Strict);
        assert!(
            async_res.traits.async_send_issues.is_empty(),
            "unexpected async_send_issues: {}",
            async_res.traits.async_send_issues.len()
        );

        // Multi-byte UTF-8 (`≡`) masked on the same line must not skew `dyn Trait` column.
        let same_line_dyn = "#![dialect(Rust)]\ntrait AsyncT { async fn go(&self); }\nfn f(x: u8) requires { x ≡ 1 } { let _: Option<&dyn AsyncT> = None; let _ = x; }\n";
        let dyn_res = convert(same_line_dyn, true, false, Mode::Checked);
        let expected_col = same_line_dyn
            .lines()
            .nth(2)
            .unwrap()
            .split("dyn AsyncT")
            .next()
            .unwrap()
            .chars()
            .count()
            + 1;
        assert_eq!(
            dyn_res.traits.objects,
            vec![(3, expected_col, "AsyncT".into())]
        );

        // Shebang line must not shift byte offsets of subsequent diagnostics.
        let shebang_src = "#!/usr/bin/env rattle\n#![dialect(Rust)]\nmod missing;\nfn main() {}\n";
        let shebang_res = convert(shebang_src, true, true, Mode::Strict);
        match shebang_res.module_refs.first() {
            Some(ModuleRef::Standard {
                line, col, name, ..
            }) => {
                assert_eq!((*line, *col, name.as_str()), (3, 5, "missing"));
            }
            other => panic!("unexpected module_refs: {other:?}"),
        }
    }

    #[test]
    fn stack_safety_handles_alternating_chains_and_accepts_flat_rust() {
        for (label, src) in [
            (
                "and_mut_500",
                format!(
                    "#![dialect(Rust)]\nfn f(mut x: i32) {{ let _ = {}x; }}\n",
                    "&mut ".repeat(500)
                ),
            ),
            (
                "and_lt_500",
                format!(
                    "#![dialect(Rust)]\ntype T<'a> = {}i32;\n",
                    "&'a ".repeat(500)
                ),
            ),
            (
                "ptr_const_500",
                format!(
                    "#![dialect(Rust)]\ntype T = {}i32;\n",
                    "*const ".repeat(500)
                ),
            ),
            (
                "ptr_mut_500",
                format!("#![dialect(Rust)]\ntype T = {}i32;\n", "*mut ".repeat(500)),
            ),
            (
                "fn_arrow_500",
                format!(
                    "#![dialect(Rust)]\ntype T = {}();\n",
                    "fn() -> ".repeat(500)
                ),
            ),
            (
                "hrtb_fn_500",
                format!(
                    "#![dialect(Rust)]\ntype T = {}();\n",
                    "for<'a> fn() -> ".repeat(500)
                ),
            ),
            (
                "return_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ {}(); }}\n",
                    "return ".repeat(500)
                ),
            ),
            (
                "break_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ loop {{ {}; }} }}\n",
                    "break ".repeat(500)
                ),
            ),
            (
                "closure_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                    "|| ".repeat(500)
                ),
            ),
            (
                "closure_arg_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                    "|x: u8| ".repeat(500)
                ),
            ),
            (
                "interleaved_closure_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                    "1 + || ".repeat(500)
                ),
            ),
            (
                "box_dyn_fn_120",
                format!(
                    "#![dialect(Rust)]\ntype T = {}(){};\n",
                    "Box<dyn Fn() -> ".repeat(120),
                    ">".repeat(120)
                ),
            ),
            (
                "qself_300",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ let _ = {}i32{}; }}\n",
                    "<".repeat(300),
                    " as A>::X".repeat(300)
                ),
            ),
            (
                "range_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                    ".. ".repeat(500)
                ),
            ),
            (
                "assign_500",
                format!(
                    "#![dialect(Rust)]\nfn f(mut a: i32) {{ {}1; }}\n",
                    "a = ".repeat(500)
                ),
            ),
            (
                "add_assign_500",
                format!(
                    "#![dialect(Rust)]\nfn f(mut a: i32) {{ {}1; }}\n",
                    "a += ".repeat(500)
                ),
            ),
            (
                "else_if_5000",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ if true {{}}{} }}\n",
                    " else if true {}".repeat(5000)
                ),
            ),
            (
                "else_if_block_cond_200",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ if true {{}}{} }}\n",
                    " else if { true } {}".repeat(200)
                ),
            ),
        ] {
            let res = convert(&src, true, true, Mode::Strict);
            let rej = res
                .findings
                .iter()
                .find(|f| f.disposition == Disposition::Rejected)
                .unwrap_or_else(|| panic!("{label}: expected stack-safety rejection"));
            assert!(
                rej.message.contains("stack-safety limit"),
                "{label}: {}",
                rej.message
            );
        }

        // Valid flat Rust constructs must never be misclassified as deep nesting.
        for (label, src) in [
            (
                "closures_130",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ let _: [fn(i32) -> bool; 130] = [{}]; }}\n",
                    vec!["|x: i32| x < 0"; 130].join(", ")
                ),
            ),
            (
                "shift_after_as_70",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ let x: u32 = 1; let _ = (x as u64){}; }}\n",
                    " << 0".repeat(70)
                ),
            ),
            (
                "struct_lit_shift_70",
                format!(
                    "#![dialect(Rust)]\nstruct S {{ f: u32 }}\nfn main() {{ let x: u32 = 1; let _ = S {{ f: {} }}; }}\n",
                    vec!["(x << 0)"; 70].join(" + ")
                ),
            ),
            (
                "slice_as_cmp_130",
                format!(
                    "#![dialect(Rust)]\nfn sink(_: &[bool]) {{}}\nfn main() {{ let x: i32 = 1; sink(&[{}]); }}\n",
                    (0..130)
                        .map(|i| format!("(x as u32) < {i}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
            (
                "for_loops_200",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ {} }}\n",
                    "for _ in 0..10 {} ".repeat(200)
                ),
            ),
            (
                "if_let_200",
                format!(
                    "#![dialect(Rust)]\nfn f(o: Option<u8>) {{ {} }}\n",
                    "if let Some(_) = o {} ".repeat(200)
                ),
            ),
            (
                "else_if_100_allowed",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ if true {{}}{} else {{}} }}\n",
                    " else if true {}".repeat(100)
                ),
            ),
            (
                "seq_if_else_if_200",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ {} }}\n",
                    "if true {} else if false {} else {} ".repeat(200)
                ),
            ),
            (
                "match_range_or_pat_150",
                format!(
                    "#![dialect(Rust)]\nfn f(x: u32) -> u8 {{ match x {{ {} => 1, _ => 0 }} }}\n",
                    (0..150)
                        .map(|i| format!("{}..={}", i * 2, i * 2 + 1))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ),
            ),
            (
                "if_let_chain_140",
                format!(
                    "#![dialect(Rust)]\nfn f(x: Option<u8>) -> bool {{ if {} {{ v == 1 }} else {{ false }} }}\n",
                    vec!["let Some(v) = x"; 140].join(" && ")
                ),
            ),
            (
                "qself_const_lt_130",
                format!(
                    "#![dialect(Rust)]\ntrait Val {{ const N: u32 = 1; }}\nimpl Val for u32 {{}}\nfn f() -> [bool; 130] {{ [{}] }}\n",
                    (0..130)
                        .map(|i| format!("<u32 as Val>::N < {i}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
        ] {
            let res = convert(&src, true, true, Mode::Strict);
            assert!(
                !res.findings
                    .iter()
                    .any(|f| f.disposition == Disposition::Rejected),
                "{label}: unexpected rejection: {:?}",
                res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn shebang_path_attrs_outer_doc_checked_async_expr_and_pipe_chain() {
        // ASCII and multi-byte UTF-8 shebangs preserve exact byte offsets in `insert_mod_path_attrs`
        // and `extract_rs_module_refs`.
        for (label, rust) in [
            (
                "ascii_shebang",
                "#!/usr/bin/env rattle\nmod 数学;\nfn main() {}\n",
            ),
            (
                "utf8_shebang",
                "#!/usr/bin/env 编程工具\n// padding comment\nmod 数学;\nfn main() {}\n",
            ),
        ] {
            let mut out_lines = (1..=rust.lines().count()).collect();
            let mut findings = vec![Finding {
                line: 2,
                col: Some(1),
                snippet: None,
                disposition: Lowered,
                code: "UR4004",
                message: "Added #[path]".into(),
                suggestion: None,
                output_line: None,
            }];
            let refs = convert(rust, false, true, Mode::Strict).module_refs;
            let [ModuleRef::Standard { declaration, .. }] = refs.as_slice() else {
                panic!("{label}: {refs:?}");
            };
            let updated = insert_mod_path_attrs(
                rust,
                vec![(declaration.clone(), "数学.rs".into(), 0)],
                &mut out_lines,
                &mut findings,
            )
            .unwrap_or_else(|e| panic!("{label}: {e}"));
            assert!(
                updated.contains("#[path = \"数学.rs\"]\nmod 数学;"),
                "{label}: {updated}"
            );
        }
        let rs_shebang = "#!/usr/bin/env 编程工具\n#[path = \"helper.rs\"]\nmod 数学;\n";
        let rs_refs = extract_rs_module_refs(rs_shebang);
        assert_eq!(rs_refs.len(), 1, "{rs_refs:?}");

        // `--checked` inserts `requires` before outer doc comments (`///` and `/** */`).
        for (label, src, marker) in [
            (
                "outer_line_doc",
                "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires { x ≡ 7 } {\n    //! Inner doc\n    /// Outer doc\n    fn helper(v: u8) -> u8 { v }\n    helper(x)\n}\n",
                "/// Outer doc",
            ),
            (
                "outer_block_doc",
                "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires { x ≡ 7 } {\n    /*! Inner block */\n    /** Outer block */\n    const K: u8 = 0;\n    x + K\n}\n",
                "/** Outer block */",
            ),
        ] {
            let res = convert(src, true, false, Mode::Checked);
            assert!(
                !res.findings
                    .iter()
                    .any(|f| f.disposition == Disposition::Rejected),
                "{label}: {:?}",
                res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
            );
            let assert_pos = res.rust.find("UnRattle requires failed").expect(label);
            let doc_pos = res.rust.find(marker).expect(label);
            assert!(
                assert_pos < doc_pos,
                "{label}: requires assertion must appear before outer doc comment:\n{}",
                res.rust
            );
        }

        // Expression-bodied `async || ready().await` is skipped, while `let _v = ready().await;`
        // marks prior mutable bindings as crossing `.await`.
        let expr_closure = "use std::rc::Rc;\nasync fn ready() {}\nfn hold<F>(_: F) {}\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    hold(async || ready().await);\n    x = Rc::new(2u8);\n    let _ = x;\n}\n";
        assert!(
            convert(expr_closure, false, false, Mode::Strict)
                .traits
                .async_send_issues
                .is_empty()
        );
        let let_await = "use std::rc::Rc;\nasync fn ready() -> u8 { 1 }\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    let _v = ready().await;\n    x = Rc::new(2u8);\n    let _ = x;\n}\n";
        let let_issues = convert(let_await, false, false, Mode::Strict)
            .traits
            .async_send_issues;
        assert_eq!(let_issues.len(), 1);
        assert_eq!(let_issues[0].await_line, 6);
        assert_eq!(let_issues[0].name, "x");

        // Long bitwise `|` chain ending in `always` stays linear-time and succeeds.
        let pipe_chain = format!(
            "#![dialect(Rust)]\nfn main() {{ let always = 1u32; let _ = {}always; }}\n",
            "1 | ".repeat(2000)
        );
        let pipe_res = convert(&pipe_chain, true, true, Mode::Strict);
        assert!(
            !pipe_res
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        );
    }

    #[test]
    fn raw_lifetimes_c_strings_char_literals_as_binary_ops_cfg_mains_and_async_closures() {
        // Rust 2021+/2024 raw lifetimes (`'r#unsafe`, `'r#ghost`, `'r#requires`, `'r#async`, `'r#type`),
        // C-string literals (`c"..."`, `cr#"..."#`), byte/raw-byte strings, char literals containing
        // braces/quotes, const generics, and macro invocations with ()/[]/{} must convert cleanly.
        let src = r##"#![dialect(Rust)]
macro_rules! wrap_vals {
    ($($e:expr),* $(,)?) => { [$($e),*] };
}
struct Fixed<const N: usize>([u8; N]);
fn keep<'r#unsafe, 'r#ghost, 'r#async, 'r#type>(
    a: &'r#unsafe str,
    b: &'r#ghost str,
    c: &'r#async str,
    d: &'r#type str,
) -> usize {
    a.len() + b.len() + c.len() + d.len()
}
#[cfg(unix)]
fn main() -> u8 {
    let cs = c"unsafe ghost requires /* not comment */";
    let rcs = cr#"&pin mut #[total] /* nested */"#;
    let rbs = br#"unsafe { 1 }"#;
    let chars = ['{', '}', '\'', '"', '/'];
    let f = Fixed::<3>([1, 2, 3]);
    let arr1 = wrap_vals!(1usize, 2usize);
    let arr2 = wrap_vals![3usize, 4usize];
    let arr3 = wrap_vals! { 5usize, 6usize };
    let total = keep("a", "b", "c", "d")
        + cs.to_bytes().len()
        + rcs.to_bytes().len()
        + rbs.len()
        + chars.len()
        + f.0.len()
        + arr1[0]
        + arr2[0]
        + arr3[0];
    u8::from(total == 0)
}
#[cfg(not(unix))]
fn main() -> u8 {
    0
}
"##;
        let res = convert(src, true, true, Mode::Strict);
        assert!(
            !res.findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected),
            "{:?}",
            res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
        );
        // Both cfg-gated `fn main() -> u8` items must be lowered to ExitCode.
        assert_eq!(res.rust.matches("::std::process::ExitCode").count(), 4);
        assert!(syn::parse_file(&res.rust).is_ok(), "{}", res.rust);

        // `#![doc = cr#"a" [ b"#]` inside a `--checked` function must not break inner-doc skipping.
        let doc_cr = "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires { x ≡ 7 } {\n    #![doc = cr#\"a\" [ b\"#]\n    x\n}\n";
        let doc_res = convert(doc_cr, true, false, Mode::Checked);
        assert!(
            !doc_res
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected),
            "{:?}",
            doc_res
                .findings
                .iter()
                .map(|f| &f.message)
                .collect::<Vec<_>>()
        );
        assert!(syn::parse_file(&doc_res.rust).is_ok(), "{}", doc_res.rust);

        // `as Type` followed by binary `-`, `*`, `&`, `|`, `>` before `<` must not leak `angle_stack`.
        for (label, expr) in [
            ("as_sub_lt", "x as u32 - y < 5"),
            ("as_mul_lt", "x as u32 * y < 5"),
            ("as_bitand_lt", "x as u32 & y < 5"),
            ("as_bitor_lt", "x as u32 | y < 5"),
            ("as_gt_then_lt", "(x as u32 > y) && (y < 5)"),
        ] {
            let flat = format!(
                "#![dialect(Rust)]\nfn f(x: i32, y: u32) -> [bool; 140] {{ [{}] }}\n",
                vec![expr; 140].join(", ")
            );
            let r = convert(&flat, true, false, Mode::Strict);
            assert!(
                !r.findings
                    .iter()
                    .any(|f| f.disposition == Disposition::Rejected),
                "{label}: unexpected rejection: {:?}",
                r.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
            );
        }

        // Rust 2024 `async || { ... }` and `async move || { ... }` closures must detect
        // `!Send` mutable locals reassigned across `.await`.
        let async_closure = "use std::rc::Rc;\nasync fn ready() {}\nfn f() {\n    let _c = async || {\n        let mut x = Rc::new(1u8);\n        drop(x);\n        ready().await;\n        x = Rc::new(2u8);\n        let _ = x;\n    };\n}\n";
        let ac_res = convert(async_closure, false, false, Mode::Strict);
        assert_eq!(ac_res.traits.async_send_issues.len(), 1);
        assert_eq!(ac_res.traits.async_send_issues[0].await_line, 7);
        assert_eq!(ac_res.traits.async_send_issues[0].name, "x");

        // Nested `async |x: [u8; 1 | 2]| ready().await` inside outer `async fn` skips cleanly.
        let nested_pipe_param = "use std::rc::Rc;\nasync fn ready() {}\nfn hold<F>(_: F) {}\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    hold(async |_: [u8; 1 | 2]| ready().await);\n    x = Rc::new(2u8);\n    let _ = x;\n}\n";
        assert!(
            convert(nested_pipe_param, false, false, Mode::Strict)
                .traits
                .async_send_issues
                .is_empty()
        );

        // Nested `cfg_attr` paths (3 levels) and inline `#[cfg_attr(..., path = "...")] mod inner { mod child; }`.
        let nested_cfg = "#[cfg_attr(unix, cfg_attr(target_pointer_width = \"64\", cfg_attr(all(), path = \"x.rs\")))]\nmod deep;\n#[cfg_attr(unix, path = \"dir_a\")]\nmod inline_cfg {\n    mod child;\n}\n";
        let cfg_res = convert(nested_cfg, false, true, Mode::Strict);
        assert!(
            cfg_res.module_refs.iter().any(|r| matches!(
                r,
                ModuleRef::ConditionalPaths { raw_paths, .. }
                    if raw_paths.iter().any(|(_, _, p)| p == "x.rs")
            )),
            "{:?}",
            cfg_res.module_refs
        );
        // `child` inside cfg_attr-path inline module must not emit an unconditional Standard ref.
        assert!(
            !cfg_res
                .module_refs
                .iter()
                .any(|r| matches!(r, ModuleRef::Standard { name, .. } if name == "child")),
            "{:?}",
            cfg_res.module_refs
        );
    }

    #[test]
    fn worker_b_regressions_cfg_attr_depth_at_chains_as_generic_and_expr_async_closure() {
        // 1. Deeply nested cfg_attr (>= 8 levels) mentioning `path` must reject via
        // `collect_cfg_attr_meta_paths` (not a syntax error), never bypass.
        let deep_escape = format!(
            "#[{}path = \"../../outside.rs\"{}]\nmod escaped {{}}\n",
            "cfg_attr(all(), ".repeat(9),
            ")".repeat(9)
        );
        assert!(
            syn::parse_file(&deep_escape).is_ok(),
            "test fixture must be valid Rust syntax"
        );
        let deep_escape_res = convert(&deep_escape, false, true, Mode::Strict);
        assert!(
            deep_escape_res.findings.iter().any(|f| {
                f.disposition == Disposition::Rejected
                    && f.message == "Conditional #[cfg_attr(..., path = ...)] requires a string literal path."
            }),
            "9-level cfg_attr path escape must reject via cfg_attr guard, got: {:?}",
            deep_escape_res
                .findings
                .iter()
                .map(|f| &f.message)
                .collect::<Vec<_>>()
        );
        let deep_win = format!(
            "#[cfg(unix)]\n#[{}path = r\"C:\\evil.rs\"{}]\nmod evil;\n",
            "cfg_attr(all(), ".repeat(9),
            ")".repeat(9)
        );
        assert!(
            syn::parse_file(&deep_win).is_ok(),
            "test fixture must be valid Rust syntax"
        );
        let deep_win_res = convert(&deep_win, false, true, Mode::Strict);
        assert!(
            deep_win_res.findings.iter().any(|f| {
                f.disposition == Disposition::Rejected
                    && f.message == "Conditional #[cfg_attr(..., path = ...)] requires a string literal path."
            }),
            "#[cfg(unix)] + 9-level cfg_attr Windows path must reject via cfg_attr guard, got: {:?}",
            deep_win_res
                .findings
                .iter()
                .map(|f| &f.message)
                .collect::<Vec<_>>()
        );

        // 2. Chained `@` subpatterns reject at stack-safety limit while 140 flat `@` patterns pass.
        let at_chain_2k = format!(
            "#![dialect(Rust)]\nfn main() {{ let {}b = 1; let _ = b; }}\n",
            "a @ ".repeat(2000)
        );
        let at_rej = convert(&at_chain_2k, true, true, Mode::Strict);
        assert!(
            at_rej.findings.iter().any(|f| {
                f.disposition == Disposition::Rejected && f.message.contains("stack-safety limit")
            }),
            "2000x chained @ must hit stack-safety limit"
        );
        for (label, src) in [
            (
                "flat_let_at_140",
                format!(
                    "#![dialect(Rust)]\nfn main() {{ {} }}\n",
                    (0..140)
                        .map(|i| format!("let a{i} @ _ = {i}; let _ = a{i};"))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
            ),
            (
                "flat_match_at_140",
                format!(
                    "#![dialect(Rust)]\nfn f(x: u32) -> u32 {{ match x {{ {} _ => 0 }} }}\n",
                    (0..140)
                        .map(|i| format!("a @ {i} => a,"))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
            ),
            (
                "flat_or_at_140",
                format!(
                    "#![dialect(Rust)]\nfn f(x: u32) -> bool {{ matches!(x, {}) }}\n",
                    (0..140)
                        .map(|i| format!("_a @ {i}"))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ),
            ),
            (
                "flat_if_let_at_140",
                format!(
                    "#![dialect(Rust)]\nfn f(x: Option<u8>) -> bool {{ if {} {{ a.is_some() }} else {{ false }} }}\n",
                    vec!["let a @ Some(_) = x"; 140].join(" && ")
                ),
            ),
        ] {
            let r = convert(&src, true, true, Mode::Strict);
            assert!(
                !r.findings
                    .iter()
                    .any(|f| f.disposition == Disposition::Rejected),
                "{label}: unexpected rejection: {:?}",
                r.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
            );
        }

        // 3. Flat `as <GenericType>` followed by *, &, |, or < passes (140x), while nested still rejects.
        for (label, src) in [
            (
                "as_generic_mul",
                format!(
                    "#![dialect(Rust)]\ntype Alias<T> = T;\nfn f(x: u8, y: u8) -> [bool; 140] {{ [{}] }}\n",
                    vec!["x as Alias<u8> * y < 100"; 140].join(", ")
                ),
            ),
            (
                "as_generic_bitand",
                format!(
                    "#![dialect(Rust)]\ntype Alias<T> = T;\nfn f(x: u8, y: u8) -> [bool; 140] {{ [{}] }}\n",
                    vec!["x as Alias<u8> & y < 100"; 140].join(", ")
                ),
            ),
            (
                "as_generic_bitor",
                format!(
                    "#![dialect(Rust)]\ntype Alias<T> = T;\nfn f(x: u8, y: u8) -> [bool; 140] {{ [{}] }}\n",
                    vec!["x as Alias<u8> | y < 100"; 140].join(", ")
                ),
            ),
            (
                "as_ptr_generic_lt",
                format!(
                    "#![dialect(Rust)]\nfn f(p: *const Vec<u8>, q: *const Vec<u8>) -> [bool; 140] {{ [{}] }}\n",
                    vec!["p as *const Vec<u8> < q"; 140].join(", ")
                ),
            ),
        ] {
            let r = convert(&src, true, false, Mode::Strict);
            assert!(
                !r.findings
                    .iter()
                    .any(|f| f.disposition == Disposition::Rejected),
                "{label}: unexpected rejection: {:?}",
                r.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
            );
        }
        let nested_as_generic = format!(
            "#![dialect(Rust)]\ntype Alias<T> = T;\nfn f(x: u8) {{ let _ = x as {}u8{}; }}\n",
            "Alias<".repeat(140),
            ">".repeat(140)
        );
        assert!(
            convert(&nested_as_generic, true, false, Mode::Strict)
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected
                    && f.message.contains("stack-safety limit"))
        );

        // 5. Expression-bodied `async || expr` detects Send violations and accepts scoped valid forms.
        let expr_async_bad = "use std::rc::Rc;\nasync fn ready() {}\nfn f() {\n    let _c = async || if true {\n        let mut x = Rc::new(1u8);\n        drop(x);\n        ready().await;\n        x = Rc::new(2u8);\n        let _ = x;\n    };\n}\n";
        let bad_issues = convert(expr_async_bad, false, false, Mode::Strict)
            .traits
            .async_send_issues;
        assert_eq!(bad_issues.len(), 1);
        assert_eq!(bad_issues[0].await_line, 7);
        assert_eq!(bad_issues[0].name, "x");

        let expr_async_ok = "use std::rc::Rc;\nasync fn ready() {}\nfn f() {\n    let _c = async || if true {\n        { let mut x = Rc::new(1u8); drop(x); }\n        ready().await;\n        let mut x = Rc::new(2u8);\n        let _ = x;\n    };\n}\n";
        assert!(
            convert(expr_async_ok, false, false, Mode::Strict)
                .traits
                .async_send_issues
                .is_empty()
        );
    }

    #[test]
    fn sort_by_stable_preserves_order_and_handles_permutations_and_cycles() {
        let mut empty: Vec<u32> = Vec::new();
        sort_by_stable(&mut empty, u32::cmp);
        assert!(empty.is_empty());

        let mut single = vec![42u32];
        sort_by_stable(&mut single, u32::cmp);
        assert_eq!(single, vec![42]);

        // Duplicate keys must preserve original relative order (stability).
        let mut pairs = vec![
            (3, 'a'),
            (1, 'b'),
            (2, 'c'),
            (1, 'd'),
            (3, 'e'),
            (2, 'f'),
            (1, 'g'),
        ];
        sort_by_stable(&mut pairs, |x, y| x.0.cmp(&y.0));
        assert_eq!(
            pairs,
            vec![
                (1, 'b'),
                (1, 'd'),
                (1, 'g'),
                (2, 'c'),
                (2, 'f'),
                (3, 'a'),
                (3, 'e'),
            ]
        );

        // Multi-cycle permutation (disjoint 2-cycle and 3-cycle) + reversed + already sorted.
        let mut cycles = vec![2, 0, 1, 4, 3, 5];
        sort_by_stable(&mut cycles, u32::cmp);
        assert_eq!(cycles, vec![0, 1, 2, 3, 4, 5]);
        sort_by_stable(&mut cycles, u32::cmp);
        assert_eq!(cycles, vec![0, 1, 2, 3, 4, 5]);

        let mut rev: Vec<usize> = (0..100).rev().collect();
        sort_by_stable(&mut rev, usize::cmp);
        assert_eq!(rev, (0..100).collect::<Vec<_>>());
    }

    #[test]
    fn checked_requires_follows_spaced_inner_attributes() {
        for attrs in [
            "# ![doc = \"雪\"]",
            "# /* 雪 */ ! // 東京\r\n [doc = \"[雪]\"] # ! [doc = \"二\"]",
        ] {
            let source =
                format!("#![dialect(Rust)]\nfn f(x:u8)->u8 requires {{ x ≡ 7 }} {{ {attrs} x }}");
            let result = convert(&source, true, true, Mode::Checked);
            assert!(
                result
                    .rust
                    .contains(&format!("{attrs} \n    {{ let value:")),
                "{}",
                result.rust
            );
            syn::parse_file(&result.rust).unwrap();
        }
    }

    #[test]
    fn large_checked_items_keep_source_order_and_exact_unicode_locations() {
        let mut source = String::from("#![dialect(Rust)]\r\n");
        for i in 0..200 {
            source.push_str(&format!(
                "// 東京 {i}\r\npub fn 値{i}(x: u32) requires {{ x ≡ 7 }} {{ let _ = \"雪\"; x }}\r\n"
            ));
        }
        let result = convert(&source, true, true, Mode::Checked);
        assert_eq!(result.rust.matches("UnRattle requires failed").count(), 200);
        let locations: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.code == "UR2102")
            .map(|f| (f.line, f.col))
            .collect();
        let expected: Vec<_> = (0..200)
            .map(|i| (3 + i * 2, Some(18 + i.to_string().len())))
            .collect();
        assert_eq!(locations, expected);
        syn::parse_file(&result.rust).unwrap();
    }

    #[test]
    fn checked_digit_separators_and_targeted_item_validation() {
        let src = "#![dialect(Rust)]\nfn a(r#match: u32) -> u32\n    requires { r#match ≡ 1_000 }\n    ensures { result ≡ 1_000 }\n{ r#match }\nfn b(x: u8) -> u8 ensures { result ≡ 7 } ensures { result ≡ 7 }{x}\nfn main() -> u8 {\n    assert_eq!(a(1_000), 1000);\n    assert_eq!(b(7), 7);\n    0\n}\n";
        let res = convert(src, true, true, Mode::Checked);
        assert!(
            !res.findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected),
            "{:?}",
            res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
        );
        assert!(res.rust.contains("== 1000u128"), "{}", res.rust);
        assert!(
            res.rust.contains("::std::process::ExitCode"),
            "{}",
            res.rust
        );
        assert!(syn::parse_file(&res.rust).is_ok(), "{}", res.rust);

        // Leading underscore in decimal proposition must still be rejected.
        let bad = "#![dialect(Rust)]\nfn bad(x: u32) -> u32 requires { x ≡ _1000 } { x }\n";
        assert!(
            convert(bad, true, false, Mode::Checked)
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        );
    }

    #[test]
    fn attributed_use_extern_crate_and_vt_ff_leading_ws_line_mapping() {
        // Attributed `use` and `extern crate` items must still be visited for
        // `main` references and `dyn AsyncTrait` objects inside attribute values.
        let use_main_ref =
            "#![dialect(Rust)]\n#[doc = main]\nuse core::fmt;\nfn main() -> u8 { 0 }\n";
        let res_use_main = convert(use_main_ref, true, true, Mode::Strict);
        assert!(
            res_use_main
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected
                    && f.message.contains("numeric main exit status")),
            "{:?}",
            res_use_main
                .findings
                .iter()
                .map(|f| (&f.disposition, &f.message))
                .collect::<Vec<_>>()
        );

        let extern_main_ref =
            "#![dialect(Rust)]\n#[doc = main]\nextern crate core;\nfn main() -> u8 { 0 }\n";
        let res_ext_main = convert(extern_main_ref, true, true, Mode::Strict);
        assert!(
            res_ext_main
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected
                    && f.message.contains("numeric main exit status")),
            "{:?}",
            res_ext_main
                .findings
                .iter()
                .map(|f| (&f.disposition, &f.message))
                .collect::<Vec<_>>()
        );

        let use_dyn_async = "#![dialect(Rust)]\ntrait AsyncT { async fn go(&self); }\n#[doc = |x: &dyn AsyncT| x]\nuse core::fmt;\nfn main() {}\n";
        let res_use_dyn = convert(use_dyn_async, true, true, Mode::Strict);
        assert_eq!(res_use_dyn.traits.definitions, vec!["AsyncT".to_owned()]);
        assert_eq!(res_use_dyn.traits.objects.len(), 1);
        assert_eq!(res_use_dyn.traits.objects[0].2, "AsyncT");

        let extern_dyn_async = "#![dialect(Rust)]\ntrait AsyncT { async fn go(&self); }\n#[doc = |x: &dyn AsyncT| x]\nextern crate core;\nfn main() {}\n";
        let res_ext_dyn = convert(extern_dyn_async, true, true, Mode::Strict);
        assert_eq!(res_ext_dyn.traits.objects.len(), 1);
        assert_eq!(res_ext_dyn.traits.objects[0].2, "AsyncT");

        // Leading ASCII FF (`\x0c`) and VT (`\x0b`) whitespace must match `str::trim_start()`
        // when anchoring output lines after multiline `--checked` insertions.
        for ws in ['\x0c', '\x0b'] {
            let src = format!(
                "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires {{ x ≡ 7 }} {{\n    //! inner\n{ws}#[allow(dead_code)]\n    fn h() {{}}\n    x\n}}\n"
            );
            let res = convert(&src, true, false, Mode::Checked);
            assert!(
                !res.findings
                    .iter()
                    .any(|f| f.disposition == Disposition::Rejected),
                "{:?}",
                res.findings.iter().map(|f| &f.message).collect::<Vec<_>>()
            );
            let actual_attr_line = res
                .rust
                .lines()
                .position(|l| l.contains("#[allow(dead_code)]"))
                .unwrap()
                + 1;
            assert_eq!(res.output_lines[3], actual_attr_line);
        }
    }
}
