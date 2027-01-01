//! Project-level conversion: turns a set of input files into a Cargo project
//! and a MIGRATION.md report. Paths are relative to the input; the caller does
//! all reading and writing, so the CLI and the WebAssembly build share this code.

use crate::convert::{self, Conversion, DirStep, Disposition, Mode, ModuleRef, sort_by_stable};
use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// One input file, relative to the input directory (or the file name for a
/// single-file input). `text` is `Err` with a reason when it could not be read
/// as UTF-8.
pub struct SourceFile {
    pub path: PathBuf,
    pub text: Result<String, SourceError>,
}

#[derive(Clone, Debug)]
pub struct SourceError {
    pub line: usize,
    pub message: String,
}

impl From<String> for SourceError {
    fn from(message: String) -> Self {
        Self { line: 1, message }
    }
}

pub fn decode_source(bytes: Vec<u8>) -> Result<String, SourceError> {
    String::from_utf8(bytes).map_err(|error| {
        let valid = error.utf8_error().valid_up_to();
        SourceError {
            line: 1 + error.as_bytes()[..valid]
                .iter()
                .filter(|&&b| b == b'\n')
                .count(),
            message: "invalid UTF-8".into(),
        }
    })
}

fn unreadable_source(error: &SourceError) -> Conversion {
    Conversion {
        traits: Default::default(),
        rust: String::new(),
        unchanged_source: false,
        output_lines: Vec::new(),
        main: false,
        findings: vec![convert::Finding::at_line(
            None,
            None,
            error.line,
            None,
            Disposition::Rejected,
            "UR5006",
            format!("Cannot read source as UTF-8: {}.", error.message),
            Some("Re-save the file as UTF-8 and retry.".into()),
        )],
        modules: Vec::new(),
        module_refs: Vec::new(),
    }
}

pub struct Input {
    /// A directory (crate) input, as opposed to one standalone file.
    pub directory: bool,
    /// `.rt`, `.rs` and `.antt` files in any order.
    pub files: Vec<SourceFile>,
    /// Contents of `BUILD.bazel` at the input root, if any.
    pub build_bazel: Option<String>,
    /// Cargo package name for the generated project.
    pub package: String,
}

/// A located report entry, for tools that highlight source lines.
pub struct Entry {
    pub file: String,
    /// Generated path (as shown in the output selector) and one-based line.
    pub output: Option<(String, usize)>,
    pub line: Option<usize>,
    pub col: Option<usize>,
    pub snippet: Option<String>,
    pub label: &'static str,
    pub code: &'static str,
    pub message: String,
    pub suggestion: Option<String>,
}

pub fn escape_display_path(path: &str) -> String {
    if path.is_ascii() && !path.bytes().any(|b| b.is_ascii_control()) {
        return path.to_owned();
    }
    let mut out = String::with_capacity(path.len());
    for ch in path.chars() {
        let code = ch as u32;
        if ch.is_control()
            || matches!(code,
                0x00ad | 0x061c | 0x06dd | 0x070f | 0x180e | 0x200b..=0x200f
                | 0x2028..=0x202e | 0x2060..=0x206f | 0xfeff | 0xfff9..=0xfffb
                | 0x0890..=0x0891 | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a
                | 0xe0001 | 0xe0020..=0xe007f)
        {
            let _ = write!(out, "\\u{{{code:X}}}");
        } else {
            out.push(ch);
        }
    }
    out
}

impl Entry {
    pub fn severity(&self) -> &'static str {
        match self.label {
            "rejected" => "blocker",
            "lowered" | "retained" => "review",
            _ => "info",
        }
    }

    pub fn category(&self) -> &'static str {
        convert::diagnostic_category(self.code)
    }

    /// True when a formal Rattle contract/proof obligation was degraded into a
    /// runtime-only check (formal proofs are NOT carried over to Rust).
    pub fn is_degraded(&self) -> bool {
        self.label == "lowered" && self.code == "UR2102"
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn located_owned(
        file: String,
        line: Option<usize>,
        col: Option<usize>,
        snippet: Option<String>,
        label: &'static str,
        code: &'static str,
        message: String,
        suggestion: Option<String>,
    ) -> Self {
        Self {
            file: escape_display_path(&file),
            output: None,
            line,
            col,
            snippet,
            label,
            code,
            message,
            suggestion,
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn located(
        file: impl Into<String>,
        line: Option<usize>,
        col: Option<usize>,
        snippet: Option<String>,
        label: &'static str,
        code: &'static str,
        message: impl Into<String>,
        suggestion: impl Into<Option<String>>,
    ) -> Self {
        Self::located_owned(
            file.into(),
            line,
            col,
            snippet,
            label,
            code,
            message.into(),
            suggestion.into(),
        )
    }
}

fn severity_rank(label: &str) -> u8 {
    match label {
        "rejected" => 0,
        "lowered" => 1,
        "retained" => 2,
        _ => 3,
    }
}

/// Per-file aggregated readiness status across compatible, review, and blocked files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReadiness {
    pub file: String,
    pub status: &'static str,
    pub blockers: usize,
    pub reviews: usize,
}

/// Blocker or review diagnostic entry in a grouped readiness report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessItem {
    pub line: Option<usize>,
    pub col: Option<usize>,
    pub snippet: Option<String>,
    pub label: &'static str,
    pub code: &'static str,
    pub category: &'static str,
    pub message: String,
    pub suggestion: Option<String>,
}

/// Aggregated blocker/review diagnostic counts for one diagnostic category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryCount {
    pub category: &'static str,
    pub blockers: usize,
    pub reviews: usize,
}

/// Blocker diagnostics grouped by file path.
pub type FileBlockers = BTreeMap<String, Vec<ReadinessItem>>;

/// Review/lowered diagnostics grouped by file path.
pub type FileReviews = BTreeMap<String, Vec<ReadinessItem>>;

/// Aggregated migration readiness metrics and file-grouped findings, shared by
/// the CLI (`convert`, `convert --json`) and the browser/WASM Playground.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    pub ready_to_compile: bool,
    pub convertible_files: usize,
    pub compatible_files: usize,
    pub review_files: usize,
    pub blocked_files: usize,
    pub total_source_files: usize,
    pub proof_files: usize,
    pub project_issues: usize,
    pub convertible_pct: u8,
    pub review_items: usize,
    /// Contract/proof items degraded to runtime-only checks (formal proofs NOT carried over).
    pub degraded_items: usize,
    /// Non-degraded automated rewrites and retained attributes requiring semantic verification.
    pub semantic_review_items: usize,
    pub blocker_items: usize,
    pub categories: Vec<CategoryCount>,
    pub files: Vec<FileReadiness>,
    pub blockers_by_file: FileBlockers,
    pub reviews_by_file: FileReviews,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredFile {
    pub path: String,
    pub reason: String,
}

pub struct Migration {
    /// Whether the mode allows writing output (audit always does).
    pub write: bool,
    pub summary: String,
    /// Convertible sources, blocked sources, AnTT files and project issues.
    pub counts: [usize; 4],
    pub report: String,
    pub manifest: String,
    /// Generated sources, relative to the project's `src/`.
    pub files: Vec<(PathBuf, String)>,
    /// Additional generated project files relative to the project root (such as
    /// converted local path-dependency crates under `crates/<name>/`).
    pub extra_files: Vec<(PathBuf, String)>,
    /// Input source files examined during migration, in deterministic sorted order.
    pub source_files: Vec<String>,
    pub ignored_files: Vec<IgnoredFile>,
    pub entries: Vec<Entry>,
}

/// Appends a UTF-8 string as a valid JSON string literal directly into `out`.
pub fn push_json_quoted(out: &mut String, text: &str) {
    use std::fmt::Write;
    out.push('"');
    let bytes = text.as_bytes();
    let mut chunk_start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let escaped = match b {
            b'"' => Some("\\\""),
            b'\\' => Some("\\\\"),
            b'\n' => Some("\\n"),
            b'\r' => Some("\\r"),
            b'\t' => Some("\\t"),
            0x00..=0x1f => {
                if chunk_start < i {
                    out.push_str(&text[chunk_start..i]);
                }
                let _ = write!(out, "\\u{b:04x}");
                chunk_start = i + 1;
                continue;
            }
            _ => None,
        };
        if let Some(esc) = escaped {
            if chunk_start < i {
                out.push_str(&text[chunk_start..i]);
            }
            out.push_str(esc);
            chunk_start = i + 1;
        }
    }
    if chunk_start < text.len() {
        out.push_str(&text[chunk_start..]);
    }
    out.push('"');
}

/// Formats a UTF-8 string as a valid JSON string literal.
pub fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    push_json_quoted(&mut out, text);
    out
}

/// Serializes `entries` as a JSON array directly into `out`, shared by CLI `--json`
/// and the WebAssembly Playground so both emit byte-identical diagnostic schemas.
pub fn push_entries_json(out: &mut String, entries: &[Entry]) {
    use std::fmt::Write;
    out.push('[');
    for (idx, entry) in entries.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"file\":");
        push_json_quoted(out, &entry.file);
        out.push_str(",\"line\":");
        match entry.line {
            Some(line) => {
                let _ = write!(out, "{line}");
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"col\":");
        match entry.col {
            Some(col) => {
                let _ = write!(out, "{col}");
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"snippet\":");
        match &entry.snippet {
            Some(snippet) => push_json_quoted(out, snippet),
            None => out.push_str("null"),
        }
        out.push_str(",\"label\":");
        push_json_quoted(out, entry.label);
        out.push_str(",\"severity\":");
        push_json_quoted(out, entry.severity());
        out.push_str(",\"code\":");
        push_json_quoted(out, entry.code);
        out.push_str(",\"category\":");
        push_json_quoted(out, entry.category());
        out.push_str(",\"message\":");
        push_json_quoted(out, &entry.message);
        out.push_str(",\"suggestion\":");
        match &entry.suggestion {
            Some(suggestion) => push_json_quoted(out, suggestion),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push(']');
}

/// Lightweight summary counts for CLI output without cloning per-entry strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadinessCounts {
    pub ready_to_compile: bool,
    pub convertible_files: usize,
    pub compatible_files: usize,
    pub review_files: usize,
    pub blocked_files: usize,
    pub total_source_files: usize,
    pub proof_files: usize,
    pub project_issues: usize,
    pub convertible_pct: u8,
    pub review_items: usize,
    pub degraded_items: usize,
    pub semantic_review_items: usize,
    pub blocker_items: usize,
}

/// Serializes `Readiness` + pre-rendered Markdown as a JSON object directly into
/// `out`, shared by CLI `--json` and the WebAssembly Playground.
pub fn push_readiness_json(out: &mut String, readiness: &Readiness, markdown: &str) {
    let counts = ReadinessCounts {
        ready_to_compile: readiness.ready_to_compile,
        convertible_files: readiness.convertible_files,
        compatible_files: readiness.compatible_files,
        review_files: readiness.review_files,
        blocked_files: readiness.blocked_files,
        total_source_files: readiness.total_source_files,
        proof_files: readiness.proof_files,
        project_issues: readiness.project_issues,
        convertible_pct: readiness.convertible_pct,
        review_items: readiness.review_items,
        degraded_items: readiness.degraded_items,
        semantic_review_items: readiness.semantic_review_items,
        blocker_items: readiness.blocker_items,
    };
    let files: Vec<(&str, &'static str, usize, usize)> = readiness
        .files
        .iter()
        .map(|f| (f.file.as_str(), f.status, f.blockers, f.reviews))
        .collect();
    push_readiness_counts_json(out, counts, &readiness.categories, &files, markdown);
}

fn push_readiness_counts_json(
    out: &mut String,
    r: ReadinessCounts,
    categories: &[CategoryCount],
    files: &[(&str, &'static str, usize, usize)],
    markdown: &str,
) {
    let _ = write!(
        out,
        "{{\"ready_to_compile\":{},\"convertible_files\":{},\"compatible_files\":{},\"review_files\":{},\"blocked_files\":{},\"total_source_files\":{},\"proof_files\":{},\"project_issues\":{},\"convertible_pct\":{},\"review_items\":{},\"degraded_items\":{},\"semantic_review_items\":{},\"blocker_items\":{},\"categories\":[",
        r.ready_to_compile,
        r.convertible_files,
        r.compatible_files,
        r.review_files,
        r.blocked_files,
        r.total_source_files,
        r.proof_files,
        r.project_issues,
        r.convertible_pct,
        r.review_items,
        r.degraded_items,
        r.semantic_review_items,
        r.blocker_items,
    );
    for (idx, cat) in categories.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"category\":");
        push_json_quoted(out, cat.category);
        let _ = write!(
            out,
            ",\"blockers\":{},\"reviews\":{}}}",
            cat.blockers, cat.reviews
        );
    }
    out.push_str("],\"files\":[");
    for (idx, &(file, status, blockers, reviews)) in files.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"file\":");
        push_json_quoted(out, file);
        out.push_str(",\"status\":");
        push_json_quoted(out, status);
        let _ = write!(out, ",\"blockers\":{blockers},\"reviews\":{reviews}}}");
    }
    out.push_str("],\"markdown\":");
    push_json_quoted(out, markdown);
    out.push('}');
}

/// Serializes a `Migration`'s readiness JSON directly from borrowed `entries`,
/// avoiding intermediate `ReadinessItem` string clones in CLI `--json` and WASM.
pub fn push_migration_readiness_json(out: &mut String, migration: &Migration) {
    let (counts, categories, files) = migration.readiness_counts_and_files();
    let md = migration.render_readiness_markdown_borrowed(counts, &files);
    push_readiness_counts_json(out, counts, &categories, &files, &md);
}

fn push_report_entry(entries: &mut String, file: &str, entry: &Entry) {
    use std::fmt::Write;
    let file = escape_display_path(file);
    match entry.line {
        Some(n) => {
            let _ = writeln!(
                entries,
                "    {file}:{n}: {} [{}]",
                entry.message, entry.label
            );
        }
        None => {
            let _ = writeln!(entries, "    {file}: {} [{}]", entry.message, entry.label);
        }
    }
    let cat = entry.category();
    match (entry.line, entry.col) {
        (Some(n), Some(c)) => {
            let _ = writeln!(
                entries,
                "      rule: {} ({cat}) | loc: {file}:{n}:{c}",
                entry.code
            );
        }
        _ => {
            let _ = writeln!(entries, "      rule: {} ({cat})", entry.code);
        }
    }
    if let Some(code) = &entry.snippet {
        match entry.col {
            Some(c) => {
                let _ = writeln!(entries, "      col {c} | {code}");
            }
            None => {
                let _ = writeln!(entries, "      | {code}");
            }
        }
    }
    if let Some(fix) = &entry.suggestion {
        let _ = writeln!(entries, "      fix: {fix}");
    }
}

const CATEGORY_ORDER: [&str; 9] = [
    "proof",
    "contract",
    "unsafe",
    "async",
    "module",
    "syntax",
    "build",
    "dialect",
    "attribute",
];

fn category_slot(cat: &str) -> usize {
    match cat {
        "proof" => 0,
        "contract" => 1,
        "unsafe" => 2,
        "async" => 3,
        "module" => 4,
        "syntax" => 5,
        "build" => 6,
        "dialect" => 7,
        "attribute" => 8,
        _ => 5,
    }
}

impl Migration {
    #[allow(clippy::type_complexity)]
    fn readiness_counts_and_files(
        &self,
    ) -> (
        ReadinessCounts,
        Vec<CategoryCount>,
        Vec<(&str, &'static str, usize, usize)>,
    ) {
        let [
            convertible_files,
            blocked_files,
            proof_files,
            project_issues,
        ] = self.counts;
        let total_source_files = convertible_files + blocked_files;
        let ready_to_compile =
            total_source_files > 0 && blocked_files == 0 && proof_files == 0 && project_issues == 0;
        let convertible_pct = if total_source_files == 0 {
            0
        } else if ready_to_compile {
            100
        } else if blocked_files == 0 {
            let denom = total_source_files + proof_files + project_issues;
            ((convertible_files * 100) / denom).min(99) as u8
        } else {
            ((convertible_files * 100) / total_source_files) as u8
        };
        let mut counts = vec![(0usize, 0usize); self.source_files.len()];
        let mut cat_counts = [(0usize, 0usize); CATEGORY_ORDER.len()];
        let mut review_items = 0;
        let mut degraded_items = 0;
        let mut blocker_items = 0;
        let mut last_idx: Option<usize> = None;
        for entry in &self.entries {
            let is_blocker = entry.label == "rejected";
            let is_review = !is_blocker && matches!(entry.label, "lowered" | "retained");
            if !is_blocker && !is_review {
                continue;
            }
            let slot = category_slot(entry.category());
            if is_blocker {
                blocker_items += 1;
                cat_counts[slot].0 += 1;
            } else {
                review_items += 1;
                cat_counts[slot].1 += 1;
                if entry.is_degraded() {
                    degraded_items += 1;
                }
            }
            let idx = match last_idx {
                Some(i) if self.source_files[i] == entry.file => Some(i),
                _ => self
                    .source_files
                    .binary_search_by(|s| s.as_str().cmp(entry.file.as_str()))
                    .ok(),
            };
            if let Some(i) = idx {
                last_idx = Some(i);
                if is_blocker {
                    counts[i].0 += 1;
                } else {
                    counts[i].1 += 1;
                }
            }
        }
        let mut compatible_files = 0;
        let mut review_files = 0;
        let mut files = Vec::with_capacity(self.source_files.len());
        for (file, (blockers, reviews)) in self.source_files.iter().zip(counts) {
            let status = if blockers > 0 {
                "blocked"
            } else if reviews > 0 {
                review_files += 1;
                "review"
            } else {
                compatible_files += 1;
                "compatible"
            };
            files.push((file.as_str(), status, blockers, reviews));
        }
        let categories: Vec<CategoryCount> = CATEGORY_ORDER
            .iter()
            .zip(cat_counts)
            .filter(|(_, (b, r))| *b > 0 || *r > 0)
            .map(|(&category, (blockers, reviews))| CategoryCount {
                category,
                blockers,
                reviews,
            })
            .collect();
        (
            ReadinessCounts {
                ready_to_compile,
                convertible_files,
                compatible_files,
                review_files,
                blocked_files,
                total_source_files,
                proof_files,
                project_issues,
                convertible_pct,
                review_items,
                degraded_items,
                semantic_review_items: review_items.saturating_sub(degraded_items),
                blocker_items,
            },
            categories,
            files,
        )
    }

    /// Computes readiness counts without allocating per-file diagnostic maps.
    pub fn readiness_counts(&self) -> ReadinessCounts {
        self.readiness_counts_and_files().0
    }

    fn render_readiness_markdown_borrowed(
        &self,
        r: ReadinessCounts,
        files: &[(&str, &'static str, usize, usize)],
    ) -> String {
        let mut md = String::with_capacity(
            320 + (r.blocker_items + r.review_items) * 144 + r.compatible_files * 32,
        );
        push_readiness_md_header(&mut md, r);
        let mut loc = String::new();
        let mut wrote_header = false;
        let mut prev_file: Option<&str> = None;
        for entry in &self.entries {
            if entry.label != "rejected" {
                continue;
            }
            if !wrote_header {
                md.push_str("\n## Blockers (grouped by file:line)\n");
                wrote_header = true;
            }
            if prev_file != Some(entry.file.as_str()) {
                md.push_str("\n### ");
                push_md_code_span(&mut md, &entry.file);
                md.push('\n');
                prev_file = Some(entry.file.as_str());
            }
            push_readiness_md_item(
                &mut md,
                &mut loc,
                &entry.file,
                MdItem {
                    line: entry.line,
                    col: entry.col,
                    snippet: entry.snippet.as_deref(),
                    label: entry.label,
                    code: entry.code,
                    category: entry.category(),
                    message: entry.message.as_str(),
                    suggestion: entry.suggestion.as_deref(),
                },
                true,
            );
        }
        let mut wrote_degraded = false;
        let mut prev_deg_file: Option<&str> = None;
        for entry in &self.entries {
            if !entry.is_degraded() {
                continue;
            }
            if !wrote_degraded {
                md.push_str(
                    "\n## Degraded proof/contract checks (runtime-only — formal proofs NOT preserved)\n",
                );
                wrote_degraded = true;
            }
            if prev_deg_file != Some(entry.file.as_str()) {
                md.push_str("\n### ");
                push_md_code_span(&mut md, &entry.file);
                md.push('\n');
                prev_deg_file = Some(entry.file.as_str());
            }
            push_readiness_md_item(
                &mut md,
                &mut loc,
                &entry.file,
                MdItem {
                    line: entry.line,
                    col: entry.col,
                    snippet: entry.snippet.as_deref(),
                    label: entry.label,
                    code: entry.code,
                    category: entry.category(),
                    message: entry.message.as_str(),
                    suggestion: entry.suggestion.as_deref(),
                },
                false,
            );
        }
        let mut wrote_reviews = false;
        let mut prev_rev_file: Option<&str> = None;
        for entry in &self.entries {
            if !matches!(entry.label, "lowered" | "retained") || entry.is_degraded() {
                continue;
            }
            if !wrote_reviews {
                md.push_str("\n## Automated rewrites & review items\n");
                wrote_reviews = true;
            }
            if prev_rev_file != Some(entry.file.as_str()) {
                md.push_str("\n### ");
                push_md_code_span(&mut md, &entry.file);
                md.push('\n');
                prev_rev_file = Some(entry.file.as_str());
            }
            push_readiness_md_item(
                &mut md,
                &mut loc,
                &entry.file,
                MdItem {
                    line: entry.line,
                    col: entry.col,
                    snippet: entry.snippet.as_deref(),
                    label: entry.label,
                    code: entry.code,
                    category: entry.category(),
                    message: entry.message.as_str(),
                    suggestion: entry.suggestion.as_deref(),
                },
                false,
            );
        }
        push_readiness_md_footer(
            &mut md,
            files
                .iter()
                .filter_map(|&(file, status, _, _)| (status == "compatible").then_some(file)),
        );
        md
    }

    /// Computes readiness percentage, review item counts, and findings grouped
    /// by `file:line` for CLI summaries, JSON output, and the Playground UI.
    pub fn readiness(&self) -> Readiness {
        let (counts, categories, file_rows) = self.readiness_counts_and_files();
        let mut blockers_by_file: FileBlockers = BTreeMap::new();
        let mut reviews_by_file: FileReviews = BTreeMap::new();

        for entry in &self.entries {
            if entry.label == "rejected" {
                blockers_by_file
                    .entry(entry.file.clone())
                    .or_default()
                    .push(ReadinessItem {
                        line: entry.line,
                        col: entry.col,
                        snippet: entry.snippet.clone(),
                        label: entry.label,
                        code: entry.code,
                        category: entry.category(),
                        message: entry.message.clone(),
                        suggestion: entry.suggestion.clone(),
                    });
            } else if matches!(entry.label, "lowered" | "retained") {
                reviews_by_file
                    .entry(entry.file.clone())
                    .or_default()
                    .push(ReadinessItem {
                        line: entry.line,
                        col: entry.col,
                        snippet: entry.snippet.clone(),
                        label: entry.label,
                        code: entry.code,
                        category: entry.category(),
                        message: entry.message.clone(),
                        suggestion: entry.suggestion.clone(),
                    });
            }
        }

        let files = file_rows
            .into_iter()
            .map(|(file, status, blockers, reviews)| FileReadiness {
                file: file.to_owned(),
                status,
                blockers,
                reviews,
            })
            .collect();

        Readiness {
            ready_to_compile: counts.ready_to_compile,
            convertible_files: counts.convertible_files,
            compatible_files: counts.compatible_files,
            review_files: counts.review_files,
            blocked_files: counts.blocked_files,
            total_source_files: counts.total_source_files,
            proof_files: counts.proof_files,
            project_issues: counts.project_issues,
            convertible_pct: counts.convertible_pct,
            review_items: counts.review_items,
            degraded_items: counts.degraded_items,
            semantic_review_items: counts.semantic_review_items,
            blocker_items: counts.blocker_items,
            categories,
            files,
            blockers_by_file,
            reviews_by_file,
        }
    }

    /// Renders a structured Markdown readiness report from an already-computed
    /// `Readiness`, avoiding redundant grouping work in CLI/WASM serializers.
    pub fn readiness_markdown_from(r: &Readiness) -> String {
        let counts = ReadinessCounts {
            ready_to_compile: r.ready_to_compile,
            convertible_files: r.convertible_files,
            compatible_files: r.compatible_files,
            review_files: r.review_files,
            blocked_files: r.blocked_files,
            total_source_files: r.total_source_files,
            proof_files: r.proof_files,
            project_issues: r.project_issues,
            convertible_pct: r.convertible_pct,
            review_items: r.review_items,
            degraded_items: r.degraded_items,
            semantic_review_items: r.semantic_review_items,
            blocker_items: r.blocker_items,
        };
        let mut md = String::with_capacity(
            320 + (counts.blocker_items + counts.review_items) * 144 + counts.compatible_files * 32,
        );
        push_readiness_md_header(&mut md, counts);
        let mut loc = String::new();
        if !r.blockers_by_file.is_empty() {
            md.push_str("\n## Blockers (grouped by file:line)\n");
            for (file, items) in &r.blockers_by_file {
                md.push_str("\n### ");
                push_md_code_span(&mut md, file);
                md.push('\n');
                for item in items {
                    push_readiness_md_item(
                        &mut md,
                        &mut loc,
                        file,
                        MdItem {
                            line: item.line,
                            col: item.col,
                            snippet: item.snippet.as_deref(),
                            label: item.label,
                            code: item.code,
                            category: item.category,
                            message: item.message.as_str(),
                            suggestion: item.suggestion.as_deref(),
                        },
                        true,
                    );
                }
            }
        }
        let mut wrote_degraded = false;
        for (file, items) in &r.reviews_by_file {
            let mut wrote_file = false;
            for item in items {
                if !(item.label == "lowered" && item.code == "UR2102") {
                    continue;
                }
                if !wrote_degraded {
                    md.push_str(
                        "\n## Degraded proof/contract checks (runtime-only — formal proofs NOT preserved)\n",
                    );
                    wrote_degraded = true;
                }
                if !wrote_file {
                    md.push_str("\n### ");
                    push_md_code_span(&mut md, file);
                    md.push('\n');
                    wrote_file = true;
                }
                push_readiness_md_item(
                    &mut md,
                    &mut loc,
                    file,
                    MdItem {
                        line: item.line,
                        col: item.col,
                        snippet: item.snippet.as_deref(),
                        label: item.label,
                        code: item.code,
                        category: item.category,
                        message: item.message.as_str(),
                        suggestion: item.suggestion.as_deref(),
                    },
                    false,
                );
            }
        }
        let mut wrote_reviews = false;
        for (file, items) in &r.reviews_by_file {
            let mut wrote_file = false;
            for item in items {
                if item.label == "lowered" && item.code == "UR2102" {
                    continue;
                }
                if !wrote_reviews {
                    md.push_str("\n## Automated rewrites & review items\n");
                    wrote_reviews = true;
                }
                if !wrote_file {
                    md.push_str("\n### ");
                    push_md_code_span(&mut md, file);
                    md.push('\n');
                    wrote_file = true;
                }
                push_readiness_md_item(
                    &mut md,
                    &mut loc,
                    file,
                    MdItem {
                        line: item.line,
                        col: item.col,
                        snippet: item.snippet.as_deref(),
                        label: item.label,
                        code: item.code,
                        category: item.category,
                        message: item.message.as_str(),
                        suggestion: item.suggestion.as_deref(),
                    },
                    false,
                );
            }
        }
        push_readiness_md_footer(
            &mut md,
            r.files
                .iter()
                .filter_map(|f| (f.status == "compatible").then_some(f.file.as_str())),
        );
        md
    }

    /// Renders a structured Markdown readiness report with blockers and review
    /// items grouped by `file:line`, suitable for PR descriptions or issues.
    pub fn readiness_markdown(&self) -> String {
        let (counts, _, files) = self.readiness_counts_and_files();
        self.render_readiness_markdown_borrowed(counts, &files)
    }
}

struct MdItem<'a> {
    line: Option<usize>,
    col: Option<usize>,
    snippet: Option<&'a str>,
    label: &'static str,
    code: &'static str,
    category: &'static str,
    message: &'a str,
    suggestion: Option<&'a str>,
}

/// Appends `text` as a CommonMark/GFM-safe inline code span using a backtick
/// fence strictly longer than any contiguous backtick run inside `text`.
fn push_md_code_span(out: &mut String, text: &str) {
    let mut max_run = 0usize;
    let mut run = 0usize;
    for &b in text.as_bytes() {
        if b == b'`' {
            run += 1;
            if run > max_run {
                max_run = run;
            }
        } else {
            run = 0;
        }
    }
    let fence_len = max_run + 1;
    let needs_pad = text.starts_with('`')
        || text.ends_with('`')
        || (text.starts_with(' ') && text.ends_with(' ') && text.bytes().any(|b| b != b' '));
    for _ in 0..fence_len {
        out.push('`');
    }
    if needs_pad {
        out.push(' ');
    }
    out.push_str(text);
    if needs_pad {
        out.push(' ');
    }
    for _ in 0..fence_len {
        out.push('`');
    }
}

fn md_code_span(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    push_md_code_span(&mut out, text);
    out
}

pub(crate) fn md_prose_path(text: &str) -> String {
    if text.contains(['`', '<', '[', '*']) {
        md_code_span(text)
    } else {
        text.to_owned()
    }
}

fn push_readiness_md_header(md: &mut String, r: ReadinessCounts) {
    let status = if r.ready_to_compile {
        "Ready to compile"
    } else {
        "Blocked — manual migration required"
    };
    md.push_str("# UnRattle Migration Readiness\n\n");
    let _ = writeln!(md, "- **Status:** {status}");
    let _ = writeln!(
        md,
        "- **Directly convertible:** {}/{} source file(s) ({}%)",
        r.convertible_files, r.total_source_files, r.convertible_pct
    );
    if r.compatible_files > 0 {
        let _ = writeln!(
            md,
            "- **Clean compatible files (no edits needed):** {}",
            r.compatible_files
        );
    }
    if r.degraded_items > 0 {
        let _ = writeln!(
            md,
            "- **Degraded proof/contract checks (runtime-only, formal proofs NOT preserved):** {}",
            r.degraded_items
        );
    }
    let _ = writeln!(
        md,
        "- **Items to confirm (lowered/retained):** {} ({} semantic review, {} runtime-degraded contract)",
        r.review_items, r.semantic_review_items, r.degraded_items
    );
    let _ = writeln!(md, "- **Blockers:** {}", r.blocker_items);
    if r.proof_files > 0 {
        let _ = writeln!(md, "- **AnTT proof files:** {}", r.proof_files);
    }
    if r.project_issues > 0 {
        let _ = writeln!(md, "- **Project issues:** {}", r.project_issues);
    }
}

fn push_readiness_md_item(
    md: &mut String,
    loc: &mut String,
    file: &str,
    item: MdItem<'_>,
    is_blocker: bool,
) {
    loc.clear();
    loc.push_str(file);
    if let Some(n) = item.line {
        let _ = write!(loc, ":{n}");
        if let Some(c) = item.col {
            let _ = write!(loc, ":{c}");
        }
    }
    md.push_str("- ");
    push_md_code_span(md, loc);
    if is_blocker {
        let _ = writeln!(md, " — {}", item.message);
    } else {
        let _ = writeln!(md, " (`{}`) — {}", item.label, item.message);
    }
    let _ = writeln!(md, "  - Rule: `{}` (`{}`)", item.code, item.category);
    if let Some(snippet) = item.snippet {
        md.push_str("  - Code: ");
        push_md_code_span(md, snippet);
        md.push('\n');
    }
    if let Some(fix) = item.suggestion {
        if is_blocker {
            let _ = writeln!(md, "  - Fix: {fix}");
        } else {
            let _ = writeln!(md, "  - Next: {fix}");
        }
    }
}

fn push_readiness_md_footer<'a>(md: &mut String, compatible_files: impl Iterator<Item = &'a str>) {
    let mut wrote_header = false;
    for file in compatible_files {
        if !wrote_header {
            md.push_str("\n## Compatible files (no edits needed)\n\n");
            wrote_header = true;
        }
        md.push_str("- ");
        push_md_code_span(md, file);
        md.push('\n');
    }
    md.push_str("\n> Generated Rust carries none of Rattle's formal proofs. Verify with `cargo check`, `cargo clippy --all-targets`, and `cargo test`.\n");
}

pub const MAX_PATH_DEPTH: usize = 256;

pub fn extension(path: &Path) -> Option<&str> {
    path.extension().and_then(OsStr::to_str)
}

/// Report paths use `/` on every platform so MIGRATION.md is identical across hosts.
pub fn slash_cow(path: &Path) -> std::borrow::Cow<'_, str> {
    if std::path::MAIN_SEPARATOR == '\\' {
        std::borrow::Cow::Owned(path.to_string_lossy().replace('\\', "/"))
    } else {
        path.to_string_lossy()
    }
}

/// Report paths use `/` on every platform so MIGRATION.md is identical across hosts.
pub fn slash(path: &Path) -> String {
    slash_cow(path).into_owned()
}

fn is_reserved_package_name(name: &str) -> bool {
    if matches!(
        name,
        "std"
            | "core"
            | "alloc"
            | "test"
            | "proc_macro"
            | "proc-macro"
            | "build"
            | "as"
            | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "gen"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "try"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
    ) {
        return true;
    }
    reserved_device(name)
}

pub fn reserved_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com¹"
            | "com²"
            | "com³"
            | "lpt¹"
            | "lpt²"
            | "lpt³"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

/// A valid Cargo package name, or the generic fallback.
pub fn package_name(name: Option<&str>) -> String {
    match name {
        Some(name)
            if name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && !is_reserved_package_name(name) =>
        {
            name.to_owned()
        }
        _ => "migrated-rattle".to_owned(),
    }
}

#[inline]
fn path_set_contains(sorted: &[PathBuf], key: &Path) -> bool {
    sorted.binary_search_by(|p| p.as_path().cmp(key)).is_ok()
}

fn path_set_insert(sorted: &mut Vec<PathBuf>, key: PathBuf) -> bool {
    match sorted.binary_search_by(|p| p.as_path().cmp(key.as_path())) {
        Ok(_) => false,
        Err(pos) => {
            sorted.insert(pos, key);
            true
        }
    }
}

#[inline]
fn str_set_contains(sorted: &[String], key: &str) -> bool {
    sorted.binary_search_by(|s| s.as_str().cmp(key)).is_ok()
}

fn str_set_insert(sorted: &mut Vec<String>, key: String) -> bool {
    match sorted.binary_search_by(|s| s.as_str().cmp(key.as_str())) {
        Ok(_) => false,
        Err(pos) => {
            sorted.insert(pos, key);
            true
        }
    }
}

fn count_path_inc(sorted: &mut Vec<(PathBuf, usize)>, key: PathBuf) {
    match sorted.binary_search_by(|(p, _)| p.as_path().cmp(key.as_path())) {
        Ok(idx) => sorted[idx].1 += 1,
        Err(pos) => sorted.insert(pos, (key, 1)),
    }
}

#[inline]
fn count_path_get(sorted: &[(PathBuf, usize)], key: &Path) -> Option<usize> {
    sorted
        .binary_search_by(|(p, _)| p.as_path().cmp(key))
        .ok()
        .map(|idx| sorted[idx].1)
}

fn build_path_counts(mut items: Vec<PathBuf>) -> Vec<(PathBuf, usize)> {
    sort_by_stable(&mut items, PathBuf::cmp);
    let mut out: Vec<(PathBuf, usize)> = Vec::with_capacity(items.len());
    for item in items {
        if let Some(last) = out.last_mut()
            && last.0 == item
        {
            last.1 += 1;
        } else {
            out.push((item, 1));
        }
    }
    out
}

// Match the Playground's NFC-then-lowercase key without changing the paths
// used for module resolution, output or diagnostics.
fn lower_path_key(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.nfc().collect::<String>().to_lowercase()
    }
}

#[derive(Clone, Copy)]
enum PathCollision {
    Case,
    Unicode,
}

fn destination_collisions(destinations: &[(PathBuf, usize)]) -> BTreeMap<String, PathCollision> {
    let mut first: BTreeMap<String, &Path> = BTreeMap::new();
    let mut collisions = BTreeMap::new();
    for (path, _) in destinations {
        let raw = slash_cow(path);
        let key = lower_path_key(&raw);
        if let Some(previous) = first.get(&key) {
            if raw.to_lowercase() != slash_cow(previous).to_lowercase() {
                collisions.insert(key, PathCollision::Unicode);
            } else {
                collisions.entry(key).or_insert(PathCollision::Case);
            }
        } else {
            first.insert(key, path);
        }
    }
    collisions
}

fn has_root(sorted_files: &[PathBuf], dir: &Path) -> bool {
    ["main.rt", "main.rs", "lib.rt", "lib.rs"]
        .iter()
        .any(|name| path_set_contains(sorted_files, &dir.join(name)))
}

fn source_layout<'a>(
    input: &'a Path,
    nested_src: &'a Path,
    sorted_files: &[PathBuf],
) -> (&'a Path, Option<PathBuf>) {
    if has_root(sorted_files, nested_src) {
        return (nested_src, None);
    }
    if has_root(sorted_files, input) {
        return (input, None);
    }
    for base in [nested_src, input] {
        let mut candidates = sorted_files.iter().filter(|file| {
            file.parent() == Some(base) && matches!(extension(file), Some("rt" | "rs"))
        });
        if let (Some(file), None) = (candidates.next(), candidates.next()) {
            return (base, Some(file.clone()));
        }
    }
    (input, None)
}

fn cargo_target(path: &Path, binary: bool) -> Option<String> {
    let path = path.to_str()?;
    if path.chars().any(char::is_control) {
        return None;
    }
    let path = path.replace('\\', "\\\\").replace('"', "\\\"");
    let section = if binary {
        "[[bin]]\nname = \"PACKAGE\""
    } else {
        "[lib]"
    };
    Some(format!("\n{section}\npath = \"src/{path}\"\n"))
}

/// Library crates nested in the input tree, such as Bazel dependencies under
/// `below/src/lib.rs`, keyed by their Rust crate name.
fn nested_crates(input: &Path, base: &Path, files: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut crates: Vec<(String, PathBuf)> = Vec::new();
    for file in files {
        if file.starts_with(base) || !matches!(extension(file), Some("rt" | "rs")) {
            continue;
        }
        if file.file_stem() == Some(OsStr::new("lib"))
            && let Some(src) = file.parent().filter(|dir| dir.ends_with("src"))
            && let Some(root) = src.parent()
            && let Some(name) = root.file_name().and_then(OsStr::to_str)
        {
            let relative = root.strip_prefix(input).unwrap_or(root).to_path_buf();
            let key = name.replace('-', "_");
            match crates.binary_search_by(|(k, _)| k.as_str().cmp(key.as_str())) {
                Ok(idx) => crates[idx].1 = relative,
                Err(pos) => crates.insert(pos, (key, relative)),
            }
        }
    }
    crates
}

fn is_direct_nested_crate(relative: &Path) -> bool {
    let mut comps = relative.components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

fn strip_profiles(manifest: &str) -> String {
    match manifest.find("\n[profile.") {
        Some(pos) => format!("{}\n", manifest[..pos].trim_end()),
        None => manifest.to_owned(),
    }
}

/// Keep target predicates symbolic. A junction is all when its identity is
/// true, any when false. No host cfg values enter CLI or WASM decisions.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CfgExpr {
    Const(bool),
    Atom(String),
    Not(Box<Self>),
    Junction(bool, Vec<Self>),
}

impl CfgExpr {
    fn negate(self) -> Self {
        match self {
            Self::Const(b) => Self::Const(!b),
            Self::Not(inner) => *inner,
            other => Self::Not(Box::new(other)),
        }
    }

    fn junction(all: bool, terms: Vec<Self>) -> Self {
        let mut items = Vec::new();
        for term in terms {
            match term {
                Self::Const(b) if b != all => return Self::Const(!all),
                Self::Const(_) => {}
                Self::Junction(op, nested) if op == all => items.extend(nested),
                term => items.push(term),
            }
        }
        sort_by_stable(&mut items, Self::cmp);
        items.dedup();
        // A positive group of the same kind was flattened above. Its
        // negation still conflicts when all its children are present.
        let contains = |term: &Self| items.binary_search(term).is_ok();
        for item in &items {
            if let Self::Not(inner) = item {
                let complement = match inner.as_ref() {
                    Self::Junction(op, group) if *op == all => group.iter().all(contains),
                    term => contains(term),
                };
                if complement {
                    return Self::Const(!all);
                }
            }
        }
        match items.len() {
            0 => Self::Const(all),
            1 => items.pop().unwrap(),
            _ => Self::Junction(all, items),
        }
    }

    fn atoms<'a>(&'a self, keys: &mut Vec<&'a str>) {
        if keys.len() > 64 {
            return;
        }
        match self {
            Self::Atom(key) if !keys.contains(&key.as_str()) => keys.push(key),
            Self::Not(inner) => inner.atoms(keys),
            Self::Junction(_, terms) => {
                for term in terms {
                    term.atoms(keys);
                }
            }
            _ => {}
        }
    }

    fn eval(&self, keys: &[&str], bits: u64) -> bool {
        match self {
            Self::Const(b) => *b,
            Self::Atom(key) => keys
                .iter()
                .position(|k| k == key)
                .is_some_and(|position| bits & (1 << position) != 0),
            Self::Not(inner) => !inner.eval(keys, bits),
            Self::Junction(true, terms) => terms.iter().all(|term| term.eval(keys, bits)),
            Self::Junction(false, terms) => terms.iter().any(|term| term.eval(keys, bits)),
        }
    }

    /// A conflict needs a live shared assignment and implication in either
    /// direction. Mere overlap (e.g. two independent features) is insufficient.
    fn conflicts(&self, other: &Self) -> bool {
        let mut keys = Vec::new();
        self.atoms(&mut keys);
        other.atoms(&mut keys);
        let same_guard = self == other;
        if keys.len() > 64 {
            return same_guard && self.may_hold();
        }
        // Project the target families and OS onto just the atoms in these
        // guards. Pick at most one OS, including an unmentioned OS (None).
        let (mut unix, mut windows, mut wasm) = (0, 0, 0);
        let mut os_choices = vec![(0, ANY_PLATFORM)];
        let mut free = Vec::new();
        let mut groups = [0u64; CFG_TARGET_PROPERTIES];
        for (i, key) in keys.iter().enumerate() {
            let bit = 1 << i;
            match *key {
                "unix" => unix = bit,
                "windows" => windows = bit,
                "target_family=wasm" => wasm = bit,
                _ => match cfg_target_property(key) {
                    Some((TARGET_OS, os)) => os_choices.push((bit, os_platforms(os))),
                    property => {
                        if let Some((group, _)) = property {
                            groups[group] |= bit;
                        }
                        free.push(bit);
                    }
                },
            }
        }
        if free.len() > 8 {
            return same_guard && self.may_hold();
        }
        let mut families = [
            (NEITHER, 0),
            (UNIX, unix),
            (WINDOWS, windows),
            (WASM, wasm),
            (UNIX_WASM, unix | wasm),
            (WINDOWS_WASM, windows | wasm),
        ];
        // Avoid evaluating the same projected family assignment repeatedly.
        for i in 0..families.len() {
            let (mask, bits) = families[i];
            if let Some((prior_mask, _)) =
                families[..i].iter_mut().find(|(_, prior)| *prior == bits)
            {
                *prior_mask |= mask;
                families[i].0 = 0;
            }
        }
        let (mut both, mut left_only, mut right_only) = (false, false, false);
        for assignment in 0..1usize << free.len() {
            let bits = free.iter().enumerate().fold(0, |bits, (i, bit)| {
                if assignment & (1 << i) == 0 {
                    bits
                } else {
                    bits | bit
                }
            });
            if groups.iter().any(|mask| (bits & mask).count_ones() > 1) {
                continue;
            }
            for &(os_bit, platforms) in &os_choices {
                for (platform, family_bit) in families {
                    if platforms & platform == 0 {
                        continue;
                    }
                    let bits = bits | os_bit | family_bit;
                    match (self.eval(&keys, bits), other.eval(&keys, bits)) {
                        (true, true) => {
                            if same_guard {
                                return true;
                            }
                            both = true;
                        }
                        (true, false) => left_only = true,
                        (false, true) => right_only = true,
                        _ => {}
                    }
                    if left_only && right_only {
                        return false;
                    }
                }
            }
        }
        both
    }

    /// A budget-limited search must never discard a possibly live module.
    pub(crate) fn may_hold(&self) -> bool {
        match self {
            Self::Const(value) => return *value,
            Self::Atom(_) => return true,
            _ => {}
        }
        const NODE_BUDGET: usize = 65_536;
        let mut budget = NODE_BUDGET;
        let mut assigned = std::collections::HashMap::new();
        let mut domain = CfgDomain {
            platforms: ANY_PLATFORM,
            properties: [None; CFG_TARGET_PROPERTIES],
        };
        let mut decisions = Vec::new();
        'search: loop {
            match self.eval_partial(&assigned, domain, &mut budget) {
                PartialCfg::Known(true) => return true,
                // Preserve duplicate reporting for identical guards if the
                // search budget cannot establish either result.
                PartialCfg::BudgetExhausted => return true,
                PartialCfg::Unknown(key) => {
                    decisions.push((key, domain, true));
                    assigned.insert(key, true);
                    domain = domain.with(key, true).expect("unassigned cfg decision");
                }
                PartialCfg::Known(false) => {
                    while let Some((key, prior, positive)) = decisions.pop() {
                        assigned.remove(key);
                        if positive {
                            decisions.push((key, prior, false));
                            assigned.insert(key, false);
                            domain = prior.with(key, false).expect("unassigned cfg decision");
                            continue 'search;
                        }
                    }
                    return false;
                }
            }
        }
    }

    fn eval_partial<'a>(
        &'a self,
        assigned: &std::collections::HashMap<&'a str, bool>,
        domain: CfgDomain<'a>,
        budget: &mut usize,
    ) -> PartialCfg<'a> {
        let Some(remaining) = budget.checked_sub(1) else {
            return PartialCfg::BudgetExhausted;
        };
        *budget = remaining;
        match self {
            Self::Const(value) => PartialCfg::Known(*value),
            Self::Atom(key) => {
                if let Some(&value) = assigned.get(key.as_str()) {
                    PartialCfg::Known(value)
                } else if domain.with(key, true).is_none() {
                    PartialCfg::Known(false)
                } else if domain.with(key, false).is_none() {
                    PartialCfg::Known(true)
                } else {
                    PartialCfg::Unknown(key)
                }
            }
            Self::Not(expr) => match expr.eval_partial(assigned, domain, budget) {
                PartialCfg::Known(value) => PartialCfg::Known(!value),
                result => result,
            },
            Self::Junction(all, terms) => {
                let mut undecided = PartialCfg::Known(*all);
                for term in terms {
                    match term.eval_partial(assigned, domain, budget) {
                        PartialCfg::Known(value) if value == *all => {}
                        PartialCfg::Unknown(_) if matches!(undecided, PartialCfg::Unknown(_)) => {}
                        candidate @ PartialCfg::Unknown(_) => undecided = candidate,
                        result => return result,
                    }
                }
                undecided
            }
        }
    }

    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Self> {
        use syn::{LitBool, LitStr, Token, parenthesized};
        if input.peek(LitBool) {
            return Ok(Self::Const(input.parse::<LitBool>()?.value));
        }
        let name = input.parse::<syn::Ident>()?.to_string();
        let name = name.strip_prefix("r#").unwrap_or(&name);
        if input.peek(syn::token::Paren) {
            let body;
            parenthesized!(body in input);
            let terms = body
                .parse_terminated(Self::parse, Token![,])?
                .into_iter()
                .collect::<Vec<_>>();
            return match name {
                "all" | "any" => Ok(Self::junction(name == "all", terms)),
                "not" if terms.len() == 1 => Ok(terms.into_iter().next().unwrap().negate()),
                "not" => Err(body.error("`not(...)` requires exactly one predicate")),
                _ => Err(body.error("expected `all(...)`, `any(...)`, or `not(...)`")),
            };
        }
        if input.peek(Token![=]) {
            input.parse::<Token![=]>()?;
            let literal = input.parse::<LitStr>()?;
            if !literal.suffix().is_empty() {
                return Err(syn::Error::new(
                    literal.span(),
                    "expected an unsuffixed string literal",
                ));
            }
            return Ok(Self::key_value(name, &literal.value()));
        }
        Ok(Self::Atom(name.to_owned()))
    }

    fn key_value(name: &str, value: &str) -> Self {
        if name == "target_family" && matches!(value, "unix" | "windows") {
            return Self::Atom(value.to_owned());
        }
        Self::Atom(format!("{name}={value}"))
    }

    pub(crate) fn module_guard(source: &str, attr: &syn::Attribute) -> syn::Result<Self> {
        // Common platform predicates need no nested token buffer. Restrict
        // this path to plain words and strings and parse all other forms below.
        if let syn::Meta::List(list) = &attr.meta
            && let syn::MacroDelimiter::Paren(paren) = &list.delimiter
            && let Some(args) = source.get(paren.span.join().byte_range())
            && let Some(args) = args.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
        {
            let predicate = args.trim_ascii();
            if matches!(predicate, "unix" | "windows" | "test") {
                return Ok(Self::Atom(predicate.to_owned()));
            }
            if let Some((name, value)) = predicate.split_once('=')
                && let name = name.trim_ascii()
                && matches!(name, "target_family" | "target_os")
                && let Some(value) = value
                    .trim_ascii()
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Ok(Self::key_value(name, value));
            }
        }
        Self::guard(attr)
    }

    pub(crate) fn guard(attr: &syn::Attribute) -> syn::Result<Self> {
        if !matches!(&attr.meta, syn::Meta::List(list) if matches!(list.delimiter, syn::MacroDelimiter::Paren(_)))
        {
            return Err(syn::Error::new(
                attr.pound_token.span,
                "expected `#[cfg(predicate)]`",
            ));
        }
        attr.parse_args_with(|input: syn::parse::ParseStream<'_>| {
            let mut terms = input
                .parse_terminated(Self::parse, syn::Token![,])?
                .into_iter();
            match (terms.next(), terms.next()) {
                (Some(expr), None) => Ok(expr),
                _ => Err(input.error("`cfg(...)` requires exactly one predicate")),
            }
        })
    }
}

enum PartialCfg<'a> {
    Known(bool),
    Unknown(&'a str),
    BudgetExhausted,
}

const TARGET_OS: usize = 0;
const CFG_TARGET_PROPERTIES: usize = 6;

fn cfg_target_property(key: &str) -> Option<(usize, &str)> {
    let (name, value) = key.split_once('=')?;
    let index = match name {
        "target_os" => TARGET_OS,
        "target_arch" => 1,
        "target_env" => 2,
        "target_endian" => 3,
        "target_pointer_width" => 4,
        "target_vendor" => 5,
        _ => return None,
    };
    Some((index, value))
}

#[derive(Clone, Copy)]
struct CfgDomain<'a> {
    platforms: u8,
    properties: [Option<&'a str>; CFG_TARGET_PROPERTIES],
}

impl<'a> CfgDomain<'a> {
    fn with(mut self, key: &'a str, enabled: bool) -> Option<Self> {
        let family_mask = match key {
            "unix" => UNIX | UNIX_WASM,
            "windows" => WINDOWS | WINDOWS_WASM,
            "target_family=wasm" => WASM | UNIX_WASM | WINDOWS_WASM,
            _ => 0,
        };
        if family_mask != 0 {
            self.platforms &= if enabled { family_mask } else { !family_mask };
        } else if let Some((group, value)) = cfg_target_property(key) {
            if let Some(current) = self.properties[group]
                && enabled != (current == value)
            {
                return None;
            }
            if enabled {
                self.properties[group] = Some(value);
                if group == TARGET_OS {
                    self.platforms &= os_platforms(value);
                }
            }
        }
        (self.platforms != 0).then_some(self)
    }
}

const NEITHER: u8 = 1;
const UNIX: u8 = 2;
const WINDOWS: u8 = 4;
const WASM: u8 = 8;
const UNIX_WASM: u8 = 16;
const WINDOWS_WASM: u8 = 32;
const ANY_PLATFORM: u8 = NEITHER | UNIX | WINDOWS | WASM | UNIX_WASM | WINDOWS_WASM;

// Verified with rustc --print cfg across the built-in target list. Each bit is
// a possible combination of unix, windows, and wasm family membership.
fn os_platforms(os: &str) -> u8 {
    match os {
        "aix" | "android" | "cygwin" | "dragonfly" | "espidf" | "freebsd" | "fuchsia" | "haiku"
        | "hurd" | "illumos" | "ios" | "l4re" | "lynxos178" | "macos" | "managarm" | "netbsd"
        | "nto" | "nuttx" | "openbsd" | "qnx" | "qurt" | "redox" | "rtems" | "solaris" | "tvos"
        | "visionos" | "vita" | "vxworks" | "watchos" => UNIX,
        "windows" => WINDOWS,
        "amdhsa" | "cuda" | "helenos" | "hermit" | "hyperlight" | "motor" | "ps3" | "psp"
        | "psx" | "qtee" | "solid_asp3" | "teeos" | "trusty" | "uefi" | "vexos" | "xous"
        | "zkvm" => NEITHER,
        "emscripten" => UNIX_WASM,
        "wasi" => WASM,
        "linux" => UNIX | UNIX_WASM,
        "none" | "unknown" => NEITHER | WASM,
        "horizon" => NEITHER | UNIX,
        _ => ANY_PLATFORM,
    }
}

/// Track names per lexical module independently of the file a path loads.
pub(crate) struct ModuleScope {
    parent: CfgExpr,
    declared: std::collections::HashMap<String, Vec<CfgExpr>>,
}

impl Default for ModuleScope {
    fn default() -> Self {
        Self::under(CfgExpr::Const(true))
    }
}

impl ModuleScope {
    pub(crate) fn under(parent: CfgExpr) -> Self {
        Self {
            parent,
            declared: Default::default(),
        }
    }

    pub(crate) fn guard(&self, mut predicates: Vec<CfgExpr>) -> CfgExpr {
        if self.parent != CfgExpr::Const(true) {
            predicates.push(self.parent.clone());
        }
        CfgExpr::junction(true, predicates)
    }

    pub(crate) fn duplicate(&mut self, name: &str, guard: &CfgExpr) -> bool {
        if *guard == CfgExpr::Const(false) {
            return false;
        }
        let previous = self.declared.entry(name.to_owned()).or_default();
        // Implication is directional: a third declaration can imply a
        // previously rejected guard without implying the first declaration.
        let duplicate = previous.iter().any(|prior| guard.conflicts(prior));
        previous.push(guard.clone());
        duplicate
    }
}

// Roots have no incoming loads. Check unconditional reachability separately
// so no symbolic search limit or alias order can hide a mandatory load.
fn unconditional_route(parents: &[Vec<(usize, CfgExpr)>], node: usize) -> bool {
    let mut seen = vec![false; parents.len()];
    let mut todo = vec![node];
    seen[node] = true;
    while let Some(node) = todo.pop() {
        if parents[node].is_empty() {
            return true;
        }
        for (parent, edge) in &parents[node] {
            if *edge == CfgExpr::Const(true) && !seen[*parent] {
                seen[*parent] = true;
                todo.push(*parent);
            }
        }
    }
    false
}

// None means inactive, Some(true) conditional, Some(false) unconditional.
fn unicode_guard(parents: &[Vec<(usize, CfgExpr)>], node: usize, guard: CfgExpr) -> Option<bool> {
    if parents[node].is_empty() {
        return guard.may_hold().then_some(guard != CfgExpr::Const(true));
    }
    if guard == CfgExpr::Const(true) && unconditional_route(parents, node) {
        return Some(false);
    }
    // Only conditional routes remain. Deduplicate normalized conjunctions
    // at joins and bound work for graphs with many distinct conditions.
    let mut seen = vec![Vec::new(); parents.len()];
    let mut todo = vec![(node, guard)];
    let mut budget = parents.len().saturating_mul(4).max(256);
    while let Some((node, guard)) = todo.pop() {
        if seen[node].contains(&guard) || !guard.may_hold() {
            continue;
        }
        if parents[node].is_empty() {
            return Some(true);
        }
        for (parent, edge) in &parents[node] {
            if budget == 0 {
                return Some(true);
            }
            budget -= 1;
            todo.push((
                *parent,
                CfgExpr::junction(true, vec![guard.clone(), edge.clone()]),
            ));
        }
        seen[node].push(guard);
    }
    None
}

/// Where Cargo looks for `mod` files declared in `file`, relative to the source root.
fn module_dir(file: &Path, crate_root: bool, path_loaded: bool) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new("")).to_path_buf();
    if crate_root || path_loaded || file.file_stem() == Some(OsStr::new("mod")) {
        parent
    } else {
        parent.join(file.file_stem().unwrap_or_default())
    }
}

/// Normalizes a relative `#[path = "..."]` against `base_dir` (both relative
/// to the crate's source root). Rejects absolute paths, Windows separators,
/// control characters, escapes above the source root, hidden/target segments,
/// empty paths, and `.rt` targets.
fn normalize_local_path(
    base_dir: &Path,
    raw: &str,
    allow_dir: bool,
) -> Result<PathBuf, &'static str> {
    normalize_module_path(base_dir, raw, allow_dir, |_| true)
}

// Discovery only has a partial inventory. Once all referenced files are
// loaded, validate every directory rustc must enter before following "..".
fn normalize_module_path(
    base_dir: &Path,
    raw: &str,
    allow_dir: bool,
    directory_exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf, &'static str> {
    if raw.trim().is_empty() || raw.chars().any(char::is_control) {
        return Err("path must be a non-empty relative path without control characters");
    }
    if raw.starts_with('/') || raw.contains('\\') || raw.contains(':') {
        return Err("path must be a relative path inside the crate source root");
    }
    if !allow_dir && matches!(raw.rsplit('/').next(), Some("" | "." | "..")) {
        return Err("module path must end in a file name");
    }
    let mut parts: Vec<String> = base_dir
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !parts.is_empty() && !directory_exists(&parts.iter().collect::<PathBuf>()) {
                    return Err(
                        "missing intermediate directory before `..`; remove the detour or include a source file in that directory",
                    );
                }
                if parts.pop().is_none() {
                    return Err("path escapes the crate source root");
                }
            }
            other => {
                if other.starts_with('.') || other == "target" {
                    return Err("path cannot reference hidden or target paths");
                }
                if reserved_device(other)
                    || other.ends_with(['.', ' '])
                    || other.contains(['|', '?', '*', '<', '>', '"'])
                {
                    return Err(
                        "use portable file names without reserved device names, trailing dots or spaces, or Windows-invalid characters",
                    );
                }
                parts.push(other.to_owned());
            }
        }
    }
    if parts.is_empty() {
        return Err("path resolves to the source root directory instead of a module path");
    }
    let mut out = PathBuf::new();
    for part in parts {
        out.push(part);
    }
    if !allow_dir && extension(&out) == Some("rt") {
        return Err("Rattle reads #[path] targets as .rs and forbids .rt targets");
    }
    Ok(out)
}

fn resolve_dir_steps(
    file_dir: &Path,
    submod_dir: &Path,
    steps: &[DirStep],
    for_explicit_path: bool,
) -> Result<PathBuf, &'static str> {
    if steps.is_empty() {
        return Ok(if for_explicit_path {
            file_dir.to_path_buf()
        } else {
            submod_dir.to_path_buf()
        });
    }
    let mut cur = match &steps[0] {
        DirStep::InlineMod(name) => submod_dir.join(name),
        DirStep::InlinePath(raw) => normalize_local_path(file_dir, raw, true)?,
    };
    for step in &steps[1..] {
        match step {
            DirStep::InlineMod(name) => cur = cur.join(name),
            DirStep::InlinePath(raw) => {
                cur = normalize_local_path(&cur, raw, true)?;
            }
        }
    }
    Ok(cur)
}

/// Discovers candidate non-`.rt`/`.rs` relative file paths (relative to the input
/// directory) referenced by `#[path = "..."]` or `#[cfg_attr(..., path = "...")]`
/// in `.rs` sources, so the CLI can load local module files like `parts/table.in`.
pub fn extra_path_targets(files: &[(PathBuf, String)]) -> Vec<PathBuf> {
    let entries: Vec<(&Path, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_path(), t.as_str()))
        .collect();
    extra_path_targets_slice(&entries, 0, false)
}

/// Zero-copy discovery variant for `SourceFile` slices where all `.rs` files in
/// the tree have already been collected, scanning only files at `start_idx..`
/// and skipping files whose `#[path]` attributes only point to `.rs` files.
pub fn extra_path_targets_from_sources(files: &[SourceFile], start_idx: usize) -> Vec<PathBuf> {
    let entries: Vec<(&Path, &str)> = files
        .iter()
        .map(|f| (f.path.as_path(), f.text.as_deref().unwrap_or("")))
        .collect();
    extra_path_targets_slice(&entries, start_idx, true)
}

fn extra_path_targets_slice(
    files: &[(&Path, &str)],
    start_idx: usize,
    rs_already_loaded: bool,
) -> Vec<PathBuf> {
    let has_candidates = files.iter().skip(start_idx).any(|(path, text)| {
        !matches!(extension(path), Some("rt" | "antt"))
            && if rs_already_loaded {
                convert::has_non_rs_path_attr(text)
            } else {
                text.contains('#') && text.contains("path") && text.contains('"')
            }
    });
    if !has_candidates {
        return Vec::new();
    }
    let root = Path::new("");
    let nested_src = PathBuf::from("src");
    let mut paths: Vec<PathBuf> = files.iter().map(|(p, _)| (*p).to_path_buf()).collect();
    sort_by_stable(&mut paths, PathBuf::cmp);
    paths.dedup();
    let (base, custom_root) = source_layout(root, &nested_src, &paths);
    let nested_src_roots: Vec<PathBuf> = nested_crates(root, base, &paths)
        .into_iter()
        .filter(|(_, sub_root)| is_direct_nested_crate(sub_root))
        .map(|(_, sub_root)| sub_root.join("src"))
        .collect();
    let mut discovered: Vec<PathBuf> = Vec::new();
    for (path, text) in files.iter().skip(start_idx) {
        if matches!(extension(path), Some("rt" | "antt")) {
            continue;
        }
        let might_need_parse = if rs_already_loaded {
            convert::has_non_rs_path_attr(text)
        } else {
            text.contains('#') && text.contains("path") && text.contains('"')
        };
        if !might_need_parse {
            continue;
        }
        let (file_base, relative, custom) = if let Ok(rel) = path.strip_prefix(base) {
            (base, rel, custom_root.as_deref() == Some(*path))
        } else if let Some((sub_base, rel)) = nested_src_roots.iter().find_map(|sub_base| {
            path.strip_prefix(sub_base)
                .ok()
                .map(|r| (sub_base.as_path(), r))
        }) {
            (sub_base, rel, false)
        } else {
            continue;
        };
        let crate_root =
            relative == Path::new("main.rs") || relative == Path::new("lib.rs") || custom;
        let file_dir = relative.parent().unwrap_or(Path::new(""));
        let refs = convert::extract_rs_module_refs(text);
        // Check both path_loaded=false and path_loaded=true submod dirs so discovery
        // does not miss nested modules inside a #[path]-loaded file.
        for path_loaded in [false, true] {
            let submod_dir = module_dir(relative, crate_root, path_loaded);
            for mref in &refs {
                match mref {
                    ModuleRef::ExplicitPath {
                        steps, raw_path, ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true)
                            && let Ok(norm) = normalize_local_path(&dir, raw_path, false)
                        {
                            let full = file_base.join(norm);
                            if !path_set_contains(&paths, &full) {
                                path_set_insert(&mut discovered, full);
                            }
                        }
                    }
                    ModuleRef::ConditionalPaths {
                        steps, raw_paths, ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true) {
                            for (_, _, raw_path) in raw_paths {
                                if let Ok(norm) = normalize_local_path(&dir, raw_path, false) {
                                    let full = file_base.join(norm);
                                    if !path_set_contains(&paths, &full) {
                                        path_set_insert(&mut discovered, full);
                                    }
                                }
                            }
                        }
                    }
                    ModuleRef::Standard { .. } | ModuleRef::InlinePathDir { .. } => {}
                }
            }
        }
    }
    discovered
}

struct PendingFile {
    display: PathBuf,
    relative: PathBuf,
    target: PathBuf,
    crate_root: bool,
    custom: bool,
    is_rt: bool,
    source_text: Option<String>,
    converted: Conversion,
}

fn check_nested_crate_refs(
    conv: &mut Conversion,
    src_opt: Option<&str>,
    crates: &[(String, PathBuf)],
    eligible_nested: &[(String, PathBuf)],
    local_nested: &mut Vec<String>,
) {
    if crates.is_empty() {
        return;
    }
    let src_for_idx = src_opt.unwrap_or(conv.rust.as_str());
    let src_for_idx = src_for_idx.strip_prefix('\u{feff}').unwrap_or(src_for_idx);
    let mut lazy_idx: Option<convert::LineIndex> = None;
    if !src_for_idx.contains("::") {
        return;
    }
    // nested_crates is sorted and unique. Keep first offsets in that order
    // so dependency and diagnostic ordering is independent of source order.
    let mut offsets = vec![None; crates.len()];
    // Store only the first hit per (module, crate). A later binding
    // invalidates that hit, but cannot hide an absolute path or a sibling.
    let mut scoped = Vec::new();
    convert::scan_paths(src_for_idx, &mut |ident, start, usage| {
        let Ok(i) = crates.binary_search_by(|(key, _)| key.as_str().cmp(ident)) else {
            return;
        };
        let scope = match usage {
            convert::PathUse::Binding(scope) | convert::PathUse::Relative(scope) => scope,
            convert::PathUse::Absolute => {
                offsets[i].get_or_insert(start);
                return;
            }
        };
        let hit = matches!(usage, convert::PathUse::Relative(_)).then_some(start);
        let key = (scope, i);
        match scoped.binary_search_by_key(&key, |&(key, _)| key) {
            Ok(pos) if hit.is_none() => scoped[pos].1 = None,
            Ok(_) => {}
            Err(pos) => scoped.insert(pos, (key, hit)),
        }
    });
    for ((_, i), hit) in scoped {
        if let Some(start) = hit {
            offsets[i] = Some(start.min(offsets[i].unwrap_or(start)));
        }
    }
    for ((name, root), offset) in crates.iter().zip(offsets) {
        let Some(offset) = offset else { continue };
        if eligible_nested
            .binary_search_by(|(k, _)| k.as_str().cmp(name.as_str()))
            .is_ok()
        {
            local_nested.push(name.clone());
        } else {
            let idx = lazy_idx.get_or_insert_with(|| convert::LineIndex::new(src_for_idx));
            let (line, col) = idx.line_col_at(src_for_idx, offset);
            let root_slash = slash(root);
            let root_dir = format!("{root_slash}/");
            let root_prose = md_prose_path(&root_dir);
            let root_code = md_code_span(&root_dir);
            conv.findings.push(convert::Finding::at_line(
                    Some(src_for_idx),
                    Some(idx),
                    line,
                    Some(col),
                    Disposition::Rejected,
                    "UR4010",
                    format!(
                        "uses crate `{name}` from {root_prose}, a separate crate UnRattle does not convert as a dependency; convert it on its own and add it to Cargo.toml as a path dependency."
                    ),
                    Some(format!(
                        "Convert {root_code} separately and add `{name} = {{ path = \"../{name}-rs\" }}` under `[dependencies]` in `Cargo.toml`."
                    )),
                ));
        }
    }
}

pub fn migrate(input: Input, mode: Mode) -> Migration {
    migrate_inner(input, mode, 0)
}

fn migrate_inner(input: Input, mode: Mode, depth: usize) -> Migration {
    let root = Path::new("");
    let kind_is_dir = input.directory;
    let mut nested_bazels: Vec<(PathBuf, Result<String, SourceError>)> = Vec::new();
    let mut raw_files: Vec<(PathBuf, Option<Result<String, SourceError>>)> =
        Vec::with_capacity(input.files.len());
    for file in input.files {
        if kind_is_dir
            && file.path.file_name() == Some(OsStr::new("BUILD.bazel"))
            && let Some(parent) = file.path.parent()
            && !parent.as_os_str().is_empty()
        {
            let key = parent.to_path_buf();
            match nested_bazels.binary_search_by(|(p, _)| p.as_path().cmp(key.as_path())) {
                Ok(idx) => nested_bazels[idx].1 = file.text,
                Err(pos) => nested_bazels.insert(pos, (key, file.text)),
            }
            continue;
        }
        raw_files.push((file.path, Some(file.text)));
    }
    sort_by_stable(&mut raw_files, |a, b| a.0.cmp(&b.0));
    let mut file_paths: Vec<PathBuf> = Vec::with_capacity(raw_files.len());
    let mut file_texts: Vec<Option<Result<String, SourceError>>> =
        Vec::with_capacity(raw_files.len());
    for (path, text) in raw_files {
        if file_paths.last() == Some(&path) {
            *file_texts.last_mut().unwrap() = text;
        } else {
            file_paths.push(path);
            file_texts.push(text);
        }
    }
    let nested_src = PathBuf::from("src");
    let (base, custom_root) = if kind_is_dir {
        source_layout(root, &nested_src, &file_paths)
    } else {
        (root, None)
    };
    let has_conventional_root = kind_is_dir && has_root(&file_paths, base);

    let mut raw_destinations: Vec<PathBuf> = Vec::new();
    let mut rs_relatives: Vec<PathBuf> = Vec::new();
    let mut has_rt_source = false;
    if kind_is_dir {
        raw_destinations.reserve(file_paths.len());
        for file in &file_paths {
            if matches!(extension(file), Some("rt" | "rs"))
                && let Ok(relative) = file.strip_prefix(base)
            {
                if extension(file) == Some("rt") {
                    has_rt_source = true;
                } else {
                    rs_relatives.push(relative.to_path_buf());
                }
                let dest = relative.with_extension("rs");
                raw_destinations.push(dest);
            }
        }
    }
    let mut destinations = build_path_counts(raw_destinations);
    sort_by_stable(&mut rs_relatives, PathBuf::cmp);
    rs_relatives.dedup();

    let crates = if kind_is_dir {
        nested_crates(root, base, &file_paths)
    } else {
        Vec::new()
    };
    let package = input.package;
    let eligible_nested: Vec<(String, PathBuf)> = if kind_is_dir && depth == 0 {
        crates
            .iter()
            .filter(|(name, sub_root)| {
                is_direct_nested_crate(sub_root)
                    && package_name(Some(name.as_str())) == *name
                    && *name != package
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let mut nested_inputs: Vec<(String, Vec<SourceFile>)> = Vec::new();
    for (name, sub_root) in &eligible_nested {
        let mut sub_files = Vec::new();
        for (idx, file) in file_paths.iter().enumerate() {
            if let Ok(rel) = file.strip_prefix(sub_root) {
                let text = if extension(file) == Some("antt") {
                    file_texts[idx].clone()
                } else {
                    file_texts[idx].take()
                };
                if let Some(text) = text {
                    sub_files.push(SourceFile {
                        path: rel.to_path_buf(),
                        text,
                    });
                }
            }
        }
        nested_inputs.push((name.clone(), sub_files));
    }

    let mut located = Vec::new();
    let mut source_files_seen: Vec<String> = Vec::with_capacity(file_paths.len());
    let mut ignored_files: Vec<IgnoredFile> = Vec::new();
    let mut output = Vec::with_capacity(file_paths.len());
    let mut project_extra_files = Vec::new();
    let mut project_issues = 0;
    let mut entries = String::with_capacity(file_paths.len() * 64);
    let mut manifest = MANIFEST.replace("migrated-rattle", &package);
    let mut migrated = 0;
    let mut blocked = 0;
    let mut proof_files = 0;
    let mut saw_source = false;
    let mut pending: Vec<PendingFile> = Vec::with_capacity(file_paths.len());
    let mut extra_files: Vec<(PathBuf, PathBuf, Result<String, SourceError>)> = Vec::new();
    let mut definitions: Vec<String> = Vec::new();
    let mut has_send_bound = false;
    let mut referenced_nested: Vec<String> = Vec::new();
    // In a Rattle crate directory, `#![dialect(Rust)]` on the crate root `.rt`
    // applies to submodule `.rt` files in the same crate.
    let root_has_rust_dialect = kind_is_dir
        && [base.join("main.rt"), base.join("lib.rt")]
            .into_iter()
            .chain(custom_root.clone())
            .any(|root_file| {
                extension(&root_file) == Some("rt")
                    && file_paths
                        .binary_search_by(|p| p.as_path().cmp(root_file.as_path()))
                        .ok()
                        .and_then(|idx| file_texts[idx].as_ref())
                        .and_then(|res| res.as_ref().ok())
                        .is_some_and(|src| convert::has_rust_dialect(src))
            });
    struct SourceJob {
        display: PathBuf,
        relative: PathBuf,
        single_library: bool,
        custom: bool,
        entry: bool,
        crate_root: bool,
        is_rt: bool,
        inherited_dialect: bool,
        source: Result<String, SourceError>,
    }
    let mut jobs: Vec<SourceJob> = Vec::with_capacity(file_paths.len());
    for (file, text_slot) in file_paths.into_iter().zip(file_texts) {
        let display = if kind_is_dir {
            file.as_path()
        } else {
            Path::new(file.file_name().unwrap_or(file.as_os_str()))
        };
        if extension(&file) == Some("antt") {
            proof_files += 1;
            let msg = "AnTT proof/specification file requires manual migration; keep it as a specification reference, run --audit to inspect all blockers, and migrate proof obligations manually.";
            let suggestion = "Keep this `.antt` file beside the crate as a specification reference and encode its properties as `#[test]` or Kani checks.";
            let antt_src = text_slot
                .as_ref()
                .and_then(|res| res.as_ref().ok())
                .map(|s| s.strip_prefix('\u{feff}').unwrap_or(s));
            let (col, snippet) = match antt_src {
                Some(src) => {
                    let idx = convert::LineIndex::new(src);
                    (idx.first_non_ws_col(src, 1), idx.snippet_at(src, 1))
                }
                None => (Some(1), None),
            };
            let disp = slash(display);
            let entry = Entry::located(
                disp.clone(),
                Some(1),
                col,
                snippet,
                "rejected",
                "UR2001",
                msg,
                Some(suggestion.into()),
            );
            push_report_entry(&mut entries, &disp, &entry);
            located.push(entry);
            continue;
        }
        let Ok(relative) = file.strip_prefix(base) else {
            if !eligible_nested
                .iter()
                .any(|(_, sub_root)| file.starts_with(sub_root))
            {
                let _ = writeln!(
                    entries,
                    "    {}: outside the selected source root. [excluded]",
                    escape_display_path(&slash(display))
                );
                ignored_files.push(IgnoredFile {
                    path: escape_display_path(&slash(display)),
                    reason: "outside the selected source root".into(),
                });
            }
            continue;
        };
        let is_rt = extension(&file) == Some("rt");
        let is_rs = extension(&file) == Some("rs");
        if kind_is_dir && !is_rt && !is_rs {
            let source = text_slot.expect("every listed file has a text");
            extra_files.push((relative.to_path_buf(), display.to_owned(), source));
            continue;
        }
        saw_source = true;
        let stem = relative.file_stem();
        let single_library = !kind_is_dir && stem == Some(OsStr::new("lib"));
        let custom = custom_root.as_ref() == Some(&file);
        let entry = (!kind_is_dir && !single_library)
            || relative.with_extension("rs") == Path::new("main.rs")
            || custom;
        let crate_root =
            entry || single_library || relative.with_extension("rs") == Path::new("lib.rs");
        let inherited_dialect = kind_is_dir && !crate_root && is_rt && root_has_rust_dialect;
        let source = text_slot.expect("every listed file has a text");
        jobs.push(SourceJob {
            display: display.to_owned(),
            relative: relative.to_path_buf(),
            single_library,
            custom,
            entry,
            crate_root,
            is_rt,
            inherited_dialect,
            source,
        });
    }

    let run_job = |job: SourceJob, allow_parallel: bool| -> (PendingFile, Vec<String>) {
        let mut local_nested = Vec::new();
        let (converted, retained_source) = match job.source {
            Ok(source) => {
                let (mut conv, src_opt) = convert::convert_owned_with_dialect(
                    source,
                    job.is_rt,
                    job.entry,
                    mode,
                    job.inherited_dialect,
                    allow_parallel,
                );
                check_nested_crate_refs(
                    &mut conv,
                    src_opt.as_deref(),
                    &crates,
                    &eligible_nested,
                    &mut local_nested,
                );
                (conv, src_opt)
            }
            Err(error) => (unreadable_source(&error), None),
        };
        let stem = job.relative.file_stem();
        let target = if !kind_is_dir {
            PathBuf::from(
                if !job.single_library && (converted.main || stem == Some(OsStr::new("main"))) {
                    "main.rs"
                } else {
                    "lib.rs"
                },
            )
        } else {
            job.relative.with_extension("rs")
        };
        (
            PendingFile {
                display: job.display,
                relative: job.relative,
                target,
                crate_root: job.crate_root,
                custom: job.custom,
                is_rt: job.is_rt,
                source_text: retained_source,
                converted,
            },
            local_nested,
        )
    };

    #[cfg(not(target_arch = "wasm32"))]
    let job_results: Vec<(PendingFile, Vec<String>)> = {
        let mut total_bytes = 0usize;
        let mut max_bytes = 0usize;
        for j in &jobs {
            let len = j.source.as_ref().map_or(0, String::len);
            total_bytes += len;
            if len > max_bytes {
                max_bytes = len;
            }
        }
        let avail = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let rest_bytes = total_bytes.saturating_sub(max_bytes);
        let parallel = jobs.len() >= 4
            && (jobs.len() >= 20 || (total_bytes >= 64_000 && rest_bytes >= 16_384))
            && avail > 1;
        if parallel {
            // Size workers to non-dominant work so skewed crates (one large file
            // + a few small modules) do not spawn unnecessary threads/arenas.
            // ~4 KiB of source is ~0.3 ms of parsing, far above the cost of a
            // scoped thread, so typical 50-file crates (~55 KiB) now use the
            // full worker pool instead of 2 threads.
            let workers = (1 + rest_bytes / 4_096)
                .clamp(2, avail.min(12))
                .min(jobs.len());
            // Longest-processing-time-first work queue for balanced multi-core scaling
            // on skewed file sizes, re-ordered by original index for deterministic output.
            let mut indexed: Vec<(usize, SourceJob)> = jobs.into_iter().enumerate().collect();
            indexed.sort_by_key(|(_, j)| j.source.as_ref().map_or(0, String::len));
            let job_count = indexed.len();
            let queue = std::sync::Mutex::new(indexed);
            let drain = || {
                let mut local = Vec::with_capacity(job_count.div_ceil(workers));
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some((idx, job)) = next else { break };
                    // The file pool already owns the available CPUs, including the caller.
                    #[cfg(test)]
                    let pools_before = convert::ITEM_POOLS.get();
                    local.push((idx, run_job(job, false)));
                    #[cfg(test)]
                    assert_eq!(
                        convert::ITEM_POOLS.get(),
                        pools_before,
                        "nested verification pool"
                    );
                }
                local
            };
            // Move results directly into input order without sorting large conversion results.
            let mut ordered: Vec<_> = (0..job_count).map(|_| None).collect();
            std::thread::scope(|scope| {
                let handles: Vec<_> = (1..workers).map(|_| scope.spawn(drain)).collect();
                for (idx, result) in drain() {
                    ordered[idx] = Some(result);
                }
                for handle in handles {
                    for (idx, result) in handle.join().expect("converter worker thread panicked") {
                        ordered[idx] = Some(result);
                    }
                }
            });
            ordered.into_iter().map(Option::unwrap).collect()
        } else {
            jobs.into_iter().map(|job| run_job(job, true)).collect()
        }
    };
    #[cfg(target_arch = "wasm32")]
    let job_results: Vec<(PendingFile, Vec<String>)> =
        jobs.into_iter().map(|job| run_job(job, true)).collect();

    for (mut item, local_nested) in job_results {
        for n in local_nested {
            str_set_insert(&mut referenced_nested, n);
        }
        definitions.append(&mut item.converted.traits.definitions);
        has_send_bound |= item.converted.traits.send_bound;
        pending.push(item);
    }

    // Discover files loaded via `#[path = "..."]` / `#[cfg_attr(..., path = "...")]`
    // (including non-.rs module files like `parts/table.in`) using an O(N) worklist
    // independent of file order.
    let mut path_loaded: Vec<PathBuf> = Vec::new();
    if kind_is_dir {
        let mut rel_to_idx: Vec<(PathBuf, usize)> = Vec::new();
        let mut worklist: VecDeque<usize> = VecDeque::new();
        for (idx, item) in pending.iter().enumerate() {
            if !item.is_rt {
                rel_to_idx.push((item.relative.clone(), idx));
                if item.converted.module_refs.iter().any(|mref| {
                    matches!(
                        mref,
                        ModuleRef::ExplicitPath { .. } | ModuleRef::ConditionalPaths { .. }
                    )
                }) {
                    worklist.push_back(idx);
                }
            }
        }
        sort_by_stable(&mut rel_to_idx, |a, b| a.0.cmp(&b.0));
        let mut added_extra = false;
        while let Some(idx) = worklist.pop_front() {
            let mut newly_referenced = Vec::new();
            {
                let item = &pending[idx];
                let file_dir = item.relative.parent().unwrap_or(Path::new(""));
                let submod_dir = module_dir(
                    &item.relative,
                    item.crate_root,
                    path_set_contains(&path_loaded, &item.relative),
                );
                for mref in &item.converted.module_refs {
                    match mref {
                        ModuleRef::ExplicitPath {
                            steps, raw_path, ..
                        } => {
                            if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true)
                                && let Ok(norm) = normalize_local_path(&dir, raw_path, false)
                            {
                                newly_referenced.push(norm);
                            }
                        }
                        ModuleRef::ConditionalPaths {
                            steps, raw_paths, ..
                        } => {
                            if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true) {
                                for (_, _, raw_path) in raw_paths {
                                    if let Ok(norm) = normalize_local_path(&dir, raw_path, false) {
                                        newly_referenced.push(norm);
                                    }
                                }
                            }
                        }
                        ModuleRef::Standard { .. } | ModuleRef::InlinePathDir { .. } => {}
                    }
                }
            }
            for norm in newly_referenced {
                if let Some(pos) = extra_files.iter().position(|(k, _, _)| k == &norm) {
                    let (_, display, source) = extra_files.remove(pos);
                    path_set_insert(&mut rs_relatives, norm.clone());
                    count_path_inc(&mut destinations, norm.clone());
                    path_set_insert(&mut path_loaded, norm.clone());
                    let (mut converted, source_text) = match source {
                        Ok(source) => {
                            let (mut conv, src_opt) = convert::convert_owned_with_dialect(
                                source, false, false, mode, false, true,
                            );
                            let mut local_nested = Vec::new();
                            check_nested_crate_refs(
                                &mut conv,
                                src_opt.as_deref(),
                                &crates,
                                &eligible_nested,
                                &mut local_nested,
                            );
                            for n in local_nested {
                                str_set_insert(&mut referenced_nested, n);
                            }
                            (conv, src_opt)
                        }
                        Err(error) => (unreadable_source(&error), None),
                    };
                    definitions.append(&mut converted.traits.definitions);
                    has_send_bound |= converted.traits.send_bound;
                    let new_idx = pending.len();
                    pending.push(PendingFile {
                        display,
                        relative: norm.clone(),
                        target: norm.clone(),
                        crate_root: false,
                        custom: false,
                        is_rt: false,
                        source_text,
                        converted,
                    });
                    match rel_to_idx.binary_search_by(|(p, _)| p.as_path().cmp(norm.as_path())) {
                        Ok(i) => rel_to_idx[i].1 = new_idx,
                        Err(pos) => rel_to_idx.insert(pos, (norm, new_idx)),
                    }
                    worklist.push_back(new_idx);
                    added_extra = true;
                } else if path_set_contains(&rs_relatives, &norm)
                    && path_set_insert(&mut path_loaded, norm.clone())
                    && let Ok(i) =
                        rel_to_idx.binary_search_by(|(p, _)| p.as_path().cmp(norm.as_path()))
                {
                    worklist.push_back(rel_to_idx[i].1);
                }
            }
        }
        for (_, display, _) in extra_files {
            let _ = writeln!(
                entries,
                "    {}: not referenced as a Rust module. [excluded]",
                escape_display_path(&slash(&display))
            );
            ignored_files.push(IgnoredFile {
                path: escape_display_path(&slash(&display)),
                reason: "not referenced as a Rust module".into(),
            });
        }
        if added_extra {
            sort_by_stable(&mut pending, |a, b| a.display.cmp(&b.display));
        }
    }
    sort_by_stable(&mut definitions, String::cmp);
    definitions.dedup();

    // Track which generated source targets themselves declare out-of-line modules,
    // so non-ASCII `mod` lowering only emits `#[path = "..."]` when submodule lookup
    // semantics stay identical.
    let mut targets_with_submods: Vec<PathBuf> = pending
        .iter()
        .filter(|item| {
            item.converted.module_refs.iter().any(|mref| match mref {
                ModuleRef::Standard { guard, .. } => guard.may_hold(),
                ModuleRef::ExplicitPath { .. } | ModuleRef::ConditionalPaths { .. } => true,
                ModuleRef::InlinePathDir { .. } => false,
            })
        })
        .map(|item| item.target.clone())
        .collect();
    sort_by_stable(&mut targets_with_submods, PathBuf::cmp);
    targets_with_submods.dedup();

    // Detect circular module dependencies across `mod` / `#[path]` / `#[cfg_attr(..., path = ...)]`
    // edges using an iterative, stack-safe 3-color DFS (white=0, gray=1, black=2) over pending
    // file indices so diamond DAGs stay allowed and deep module chains never overflow the stack.
    // Use the first pending index for each target. Collisions share a node,
    // leaving their later slots unused and preserving source order.
    let mut parents = vec![Vec::new(); pending.len()];
    let mut node_ids = vec![0; pending.len()];
    let mut cycle_errors: Vec<Vec<(usize, usize, String)>> = Vec::new();
    if kind_is_dir {
        let mut target_to_id: Vec<_> = pending
            .iter()
            .enumerate()
            .map(|(idx, item)| (item.target.clone(), idx))
            .collect();
        sort_by_stable(&mut target_to_id, |a, b| a.0.cmp(&b.0));
        target_to_id.dedup_by(|later, first| {
            if later.0 == first.0 {
                node_ids[later.1] = first.1;
                true
            } else {
                false
            }
        });
        for &(_, id) in &target_to_id {
            node_ids[id] = id;
        }
        let node_count = pending.len();
        cycle_errors.resize_with(node_count, Vec::new);
        let mut adj: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); node_count];
        let mut roots = Vec::new();
        for (item, &node_id) in pending.iter().zip(&node_ids) {
            if item.crate_root {
                roots.push(node_id);
            }
            if item.converted.module_refs.is_empty() {
                continue;
            }
            let file_dir = item.relative.parent().unwrap_or(Path::new(""));
            let submod_dir = module_dir(
                &item.relative,
                item.crate_root,
                path_set_contains(&path_loaded, &item.relative),
            );
            for mref in &item.converted.module_refs {
                match mref {
                    ModuleRef::Standard {
                        line,
                        col,
                        steps,
                        name,
                        guard,
                        ..
                    } => {
                        let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, false) else {
                            continue;
                        };
                        let module = dir.join(name);
                        let file_mod = module.with_extension("rs");
                        let dir_mod = module.join("mod.rs");
                        let has_file_mod = count_path_get(&destinations, &file_mod).is_some();
                        let has_dir_mod = count_path_get(&destinations, &dir_mod).is_some();
                        let target_mod = if has_file_mod && !has_dir_mod {
                            Some(file_mod)
                        } else if !has_file_mod && has_dir_mod {
                            Some(dir_mod)
                        } else {
                            None
                        };
                        if let Some(t) = target_mod
                            && let Ok(j) =
                                target_to_id.binary_search_by(|(p, _)| p.as_path().cmp(t.as_path()))
                        {
                            let child = target_to_id[j].1;
                            parents[child].push((node_id, guard.clone()));
                            if *guard == CfgExpr::Const(true) {
                                adj[node_id].push((child, *line, *col));
                            }
                        }
                    }
                    ModuleRef::ExplicitPath {
                        attr_line,
                        attr_col,
                        steps,
                        raw_path,
                        ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true)
                            && let Ok(norm) = normalize_local_path(&dir, raw_path, false)
                            && path_set_contains(&rs_relatives, &norm)
                            && let Ok(j) = target_to_id
                                .binary_search_by(|(p, _)| p.as_path().cmp(norm.as_path()))
                        {
                            parents[target_to_id[j].1].push((node_id, CfgExpr::Const(true)));
                            adj[node_id].push((target_to_id[j].1, *attr_line, *attr_col));
                        }
                    }
                    ModuleRef::ConditionalPaths {
                        steps,
                        raw_paths,
                        guard,
                        ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true) {
                            for (attr_line, attr_col, raw_path) in raw_paths {
                                if let Ok(norm) = normalize_local_path(&dir, raw_path, false)
                                    && path_set_contains(&rs_relatives, &norm)
                                    && let Ok(j) = target_to_id
                                        .binary_search_by(|(p, _)| p.as_path().cmp(norm.as_path()))
                                {
                                    parents[target_to_id[j].1].push((node_id, guard.clone()));
                                    adj[node_id].push((target_to_id[j].1, *attr_line, *attr_col));
                                }
                            }
                        }
                    }
                    ModuleRef::InlinePathDir { .. } => {}
                }
            }
        }
        let mut color: Vec<u8> = vec![0; node_count];
        let mut dfs_stack: Vec<(usize, usize)> = Vec::new();
        let mut path_stack: Vec<usize> = Vec::new();
        let mut run_dfs = |start: usize| {
            if color[start] != 0 {
                return;
            }
            color[start] = 1;
            path_stack.push(start);
            dfs_stack.push((start, 0));
            while let Some((node, edge_idx)) = dfs_stack.last_mut() {
                let node = *node;
                if *edge_idx < adj[node].len() {
                    let (next, line, col) = adj[node][*edge_idx];
                    *edge_idx += 1;
                    match color[next] {
                        0 => {
                            color[next] = 1;
                            path_stack.push(next);
                            dfs_stack.push((next, 0));
                        }
                        1 => {
                            let start_pos = path_stack.iter().position(|&p| p == next).unwrap_or(0);
                            let cycle: String = path_stack[start_pos..]
                                .iter()
                                .chain(std::iter::once(&next))
                                .map(|&id| slash_cow(&pending[id].display))
                                .collect::<Vec<_>>()
                                .join(" -> ");
                            let cycle_prose = md_prose_path(&cycle);
                            let msg = format!(
                                "circular module dependency detected ({cycle_prose}); Rust forbids cyclic `mod` / `#[path]` graphs."
                            );
                            let list = &mut cycle_errors[node];
                            if !list
                                .iter()
                                .any(|(l, c, m)| *l == line && *c == col && m == &msg)
                            {
                                list.push((line, col, msg));
                            }
                        }
                        _ => {}
                    }
                } else {
                    dfs_stack.pop();
                    path_stack.pop();
                    color[node] = 2;
                }
            }
        };
        for root_id in roots {
            parents[root_id].clear();
            run_dfs(root_id);
        }
        // Visit remaining nodes in deterministic sorted target-path order.
        for &(_, node_id) in &target_to_id {
            run_dfs(node_id);
        }
    }

    // Track unconditional module file loads across the crate so we can emit a
    // `UR4011` (`clippy::duplicate_mod`) advisory when the same file is loaded
    // by multiple `mod` items (e.g. diamond `#[path]` DAGs).
    let mut loaded_mod_targets: Vec<PathBuf> = Vec::new();

    // Resolve modules, dyn Trait async methods, and async Send checks after all
    // files have been visited, independent of filename order.
    // Cargo only receives directories represented by emitted files.
    let directory_exists = |dir: &Path| {
        let index = destinations.partition_point(|(path, _)| path.as_path() <= dir);
        destinations
            .get(index)
            .is_some_and(|(path, _)| path.starts_with(dir))
    };
    let collisions = destination_collisions(&destinations);
    for (item, node_id) in pending.into_iter().zip(node_ids) {
        let PendingFile {
            display,
            relative,
            target,
            crate_root,
            custom,
            source_text,
            mut converted,
            ..
        } = item;
        let src_ref = match source_text.as_deref() {
            Some(s) => Some(s.strip_prefix('\u{feff}').unwrap_or(s)),
            None if converted.unchanged_source => Some(converted.rust.as_str()),
            None => None,
        };
        let mut lazy_lines: Option<convert::LineIndex> = None;
        let mut push_finding = |findings: &mut Vec<convert::Finding>,
                                line: usize,
                                col: Option<usize>,
                                disposition: Disposition,
                                code: &'static str,
                                message: String,
                                suggestion: Option<String>| {
            let idx =
                src_ref.map(|s| &*lazy_lines.get_or_insert_with(|| convert::LineIndex::new(s)));
            findings.push(convert::Finding::at_line(
                src_ref,
                idx,
                line,
                col,
                disposition,
                code,
                message,
                suggestion,
            ));
        };
        let mut had_cycle_at: Vec<(usize, usize)> = Vec::new();
        if kind_is_dir {
            for (line, col, message) in std::mem::take(&mut cycle_errors[node_id]) {
                had_cycle_at.push((line, col));
                push_finding(
                    &mut converted.findings,
                    line,
                    Some(col),
                    Disposition::Rejected,
                    "UR4003",
                    message,
                    Some("Break the cycle by extracting shared items into a third module and importing via `use crate::...`.".into()),
                );
            }
        }
        let display = display.as_path();
        let file_dir = relative.parent().unwrap_or(Path::new(""));
        let submod_dir = module_dir(
            &relative,
            crate_root,
            path_set_contains(&path_loaded, &relative),
        );
        let module_refs = std::mem::take(&mut converted.module_refs);
        let mut non_ascii_mod_paths = Vec::new();
        for mref in module_refs {
            match mref {
                ModuleRef::Standard {
                    line,
                    col,
                    steps,
                    name,
                    display_path,
                    declaration,
                    guard,
                } => {
                    let cfg_gated = if name.is_ascii() {
                        if guard != CfgExpr::Const(true) {
                            continue;
                        }
                        false
                    } else {
                        let Some(gated) = unicode_guard(&parents, node_id, guard) else {
                            continue;
                        };
                        gated
                    };
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, false) else {
                        continue;
                    };
                    let module = dir.join(&name);
                    let file_mod = module.with_extension("rs");
                    let dir_mod = module.join("mod.rs");
                    let has_file_mod =
                        kind_is_dir && count_path_get(&destinations, &file_mod).is_some();
                    let has_dir_mod =
                        kind_is_dir && count_path_get(&destinations, &dir_mod).is_some();
                    // A conditional module need not exist on this target. Only
                    // add a Unicode path when resolution is unambiguous.
                    if cfg_gated && has_file_mod == has_dir_mod {
                        continue;
                    }
                    let found = has_file_mod || has_dir_mod;
                    if !found {
                        let shown = display_path.join("::");
                        let (message, suggestion) = if kind_is_dir {
                            let expected_file = slash(&module.with_extension("rt"));
                            let expected_dir = slash(&module.join("mod.rt"));
                            let expected_file_prose = md_prose_path(&expected_file);
                            let expected_dir_prose = md_prose_path(&expected_dir);
                            let expected_file_code = md_code_span(&format!("src/{expected_file}"));
                            let expected_dir_code = md_code_span(&format!("src/{expected_dir}"));
                            (
                                format!(
                                    "mod {shown}; has no source file; expected {expected_file_prose} or {expected_dir_prose} (.rt or .rs) under the source root."
                                ),
                                format!(
                                    "Add {expected_file_code} (or {expected_dir_code}) to the crate directory, or remove the unused `mod {shown};`."
                                ),
                            )
                        } else {
                            (
                                format!(
                                    "mod {shown}; refers to another file; convert the crate directory instead of this single file."
                                ),
                                "Pass the crate directory to `unrattle convert <dir>` instead of a single file.".into(),
                            )
                        };
                        push_finding(
                            &mut converted.findings,
                            line,
                            Some(col),
                            Disposition::Rejected,
                            "UR4001",
                            message,
                            Some(suggestion),
                        );
                    } else if has_file_mod && has_dir_mod {
                        let shown = display_path.join("::");
                        let file_s = slash(&file_mod);
                        let dir_s = slash(&dir_mod);
                        let file_prose = md_prose_path(&file_s);
                        let dir_prose = md_prose_path(&dir_s);
                        let file_code = md_code_span(&file_s);
                        let dir_code = md_code_span(&dir_s);
                        push_finding(
                            &mut converted.findings,
                            line,
                            Some(col),
                            Disposition::Rejected,
                            "UR4002",
                            format!(
                                "mod {shown}; is ambiguous because both {file_prose} and {dir_prose} exist under the source root (rustc E0761)."
                            ),
                            Some(format!(
                                "Keep only one of {file_code} or {dir_code} and delete or merge the duplicate module."
                            )),
                        );
                    } else {
                        let chosen = if has_file_mod {
                            file_mod.clone()
                        } else {
                            dir_mod.clone()
                        };
                        if !cfg_gated
                            && !had_cycle_at.contains(&(line, col))
                            && !path_set_insert(&mut loaded_mod_targets, chosen.clone())
                        {
                            let chosen_s = slash(&chosen);
                            let chosen_code = md_code_span(&format!("src/{chosen_s}"));
                            push_finding(
                                &mut converted.findings,
                                line,
                                Some(col),
                                Disposition::Retained,
                                "UR4011",
                                format!(
                                    "Module file {chosen_code} is loaded by more than one `mod` item (clippy::duplicate_mod); Rust compiles it separately at each site."
                                ),
                                Some(
                                    "Declare the module once at a shared ancestor and import its items via `use crate::...` to avoid duplicate compilation and `clippy::duplicate_mod`."
                                        .into(),
                                ),
                            );
                        }
                        if !name.is_ascii() {
                            let shown = display_path.join("::");
                            if has_file_mod && path_set_contains(&targets_with_submods, &file_mod) {
                                let file_s = slash(&file_mod);
                                let dir_s = slash(&dir_mod);
                                let file_prose = md_prose_path(&file_s);
                                let dir_prose = md_prose_path(&dir_s);
                                let file_code = md_code_span(&file_s);
                                let dir_code = md_code_span(&dir_s);
                                push_finding(
                                    &mut converted.findings,
                                    line,
                                    Some(col),
                                    if cfg_gated {
                                        Disposition::Retained
                                    } else {
                                        Disposition::Rejected
                                    },
                                    "UR4005",
                                    if cfg_gated {
                                        format!(
                                            "On targets where its cfg is active, non-ASCII module `{shown}` needs #[path] (E0754). Left unchanged because #[path] changes submodule lookup. Move {file_prose} to {dir_prose} and add #[path] pointing to {dir_prose}, or use a mod.rt layout in the source and reconvert."
                                        )
                                    } else {
                                        format!(
                                            "mod {shown}; has a non-ASCII name and out-of-line submodules; Rust (E0754) forbids loading non-ASCII module files without #[path], and #[path] changes submodule lookup. Move {file_prose} to {dir_prose} or rename the module to ASCII."
                                        )
                                    },
                                    Some(format!(
                                        "Use a `mod.rt` layout and reconvert, move {file_code} to {dir_code} and add `#[path]`, or rename `mod {shown}` to ASCII."
                                    )),
                                );
                            } else {
                                let explicit_base =
                                    resolve_dir_steps(file_dir, &submod_dir, &steps, true)
                                        .unwrap_or_else(|_| file_dir.to_path_buf());
                                let rel_str =
                                    chosen.strip_prefix(&explicit_base).ok().map(slash).filter(
                                        |s| !s.is_empty() && !s.chars().any(char::is_control),
                                    );
                                if let Some(rel_path) = rel_str {
                                    non_ascii_mod_paths.push((
                                        declaration,
                                        rel_path.clone(),
                                        converted.findings.len(),
                                    ));
                                    let path_attr = format!("#[path = \"{rel_path}\"]");
                                    let path_prose = md_prose_path(&path_attr);
                                    let path_code = md_code_span(&path_attr);
                                    push_finding(
                                        &mut converted.findings,
                                        line,
                                        Some(col),
                                        Disposition::Lowered,
                                        "UR4004",
                                        format!(
                                            "Added {path_prose} on non-ASCII `mod {shown};` so rustc can load the module file (E0754)."
                                        ),
                                        Some(format!(
                                            "Confirm `rustc` loads {path_code} cleanly with `cargo check --all-targets --offline`."
                                        )),
                                    );
                                } else {
                                    push_finding(
                                        &mut converted.findings,
                                        line,
                                        Some(col),
                                        Disposition::Rejected,
                                        "UR4005",
                                        format!(
                                            "mod {shown}; has a non-ASCII name that rustc rejects without #[path] (E0754); rename the module to ASCII or specify #[path]."
                                        ),
                                        Some(format!(
                                            "Rename `mod {shown}` to an ASCII identifier or place an explicit `#[path = \"...\"]` on a `.rs` module."
                                        )),
                                    );
                                }
                            }
                        }
                    }
                }
                ModuleRef::ExplicitPath {
                    line,
                    col,
                    attr_line,
                    attr_col,
                    steps,
                    raw_path,
                    display_path,
                } => {
                    let path_attr = format!("#[path = {raw_path:?}]");
                    let path_prose = md_prose_path(&path_attr);
                    if !kind_is_dir {
                        let shown = display_path.join("::");
                        push_finding(
                            &mut converted.findings,
                            line,
                            Some(col),
                            Disposition::Rejected,
                            "UR4001",
                            format!(
                                "mod {shown}; with {path_prose} refers to another file; convert the crate directory instead of this single file."
                            ),
                            Some("Pass the parent crate directory to `unrattle convert <dir>` instead of a single file.".into()),
                        );
                        continue;
                    }
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, true) else {
                        continue;
                    };
                    match normalize_module_path(&dir, &raw_path, false, directory_exists) {
                        Err(reason) => {
                            push_finding(
                                &mut converted.findings,
                                attr_line,
                                Some(attr_col),
                                Disposition::Rejected,
                                "UR4006",
                                format!("Unsupported {path_prose}: {reason}."),
                                Some("Use a crate-local relative `.rs` path inside `src/` without `..` escapes or `.rt` targets.".into()),
                            );
                        }
                        Ok(norm) => {
                            if !path_set_contains(&rs_relatives, &norm) {
                                let norm_s = escape_display_path(&slash_cow(&norm));
                                let norm_prose = md_prose_path(&norm_s);
                                let norm_code = md_code_span(&norm_s);
                                let path_code = md_code_span(&path_attr);
                                push_finding(
                                    &mut converted.findings,
                                    attr_line,
                                    Some(attr_col),
                                    Disposition::Rejected,
                                    "UR4006",
                                    format!(
                                        "{path_prose} target {norm_prose} was not found as a .rs or local module file under the source root."
                                    ),
                                    Some(format!(
                                        "Place {norm_code} under the crate source root or update {path_code} to point to an existing local module."
                                    )),
                                );
                            } else if !had_cycle_at.contains(&(attr_line, attr_col))
                                && !path_set_insert(&mut loaded_mod_targets, norm.clone())
                            {
                                let norm_s = escape_display_path(&slash_cow(&norm));
                                let norm_code = md_code_span(&format!("src/{norm_s}"));
                                push_finding(
                                    &mut converted.findings,
                                    attr_line,
                                    Some(attr_col),
                                    Disposition::Retained,
                                    "UR4011",
                                    format!(
                                        "Module file {norm_code} is loaded by more than one `mod` item (clippy::duplicate_mod); Rust compiles it separately at each site."
                                    ),
                                    Some(
                                        "Declare the module once at a shared ancestor and import its items via `use crate::...` to avoid duplicate compilation and `clippy::duplicate_mod`."
                                            .into(),
                                    ),
                                );
                            }
                        }
                    }
                }
                ModuleRef::ConditionalPaths {
                    line,
                    col,
                    steps,
                    raw_paths,
                    name,
                    display_path,
                    cfg_gated,
                    ..
                } => {
                    if !kind_is_dir {
                        let shown = display_path.join("::");
                        push_finding(
                            &mut converted.findings,
                            line,
                            Some(col),
                            Disposition::Rejected,
                            "UR4001",
                            format!(
                                "mod {shown}; refers to another file; convert the crate directory instead of this single file."
                            ),
                            Some("Pass the parent crate directory to `unrattle convert <dir>` instead of a single file.".into()),
                        );
                        continue;
                    }
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, true) else {
                        continue;
                    };
                    let mut any_found = false;
                    let mut any_invalid = false;
                    for (attr_line, attr_col, raw_path) in &raw_paths {
                        match normalize_module_path(&dir, raw_path, false, directory_exists) {
                            Err(reason) => {
                                any_invalid = true;
                                let path_prose = md_prose_path(&format!("#[path = {raw_path:?}]"));
                                push_finding(
                                    &mut converted.findings,
                                    *attr_line,
                                    Some(*attr_col),
                                    Disposition::Rejected,
                                    "UR4006",
                                    format!("Unsupported {path_prose}: {reason}."),
                                    Some("Use a crate-local relative `.rs` path inside `src/` without `..` escapes or `.rt` targets.".into()),
                                );
                            }
                            Ok(norm) => {
                                if path_set_contains(&rs_relatives, &norm) {
                                    any_found = true;
                                }
                            }
                        }
                    }
                    if !any_invalid && !any_found && !cfg_gated {
                        let fallback_dir = resolve_dir_steps(file_dir, &submod_dir, &steps, false);
                        let fallback_found = fallback_dir.is_ok_and(|d| {
                            let module = d.join(&name);
                            [module.with_extension("rs"), module.join("mod.rs")]
                                .iter()
                                .any(|candidate| count_path_get(&destinations, candidate).is_some())
                        });
                        if !fallback_found {
                            let shown = display_path.join("::");
                            push_finding(
                                &mut converted.findings,
                                line,
                                Some(col),
                                Disposition::Rejected,
                                "UR4006",
                                format!(
                                    "mod {shown}; has no matching local module file for any conditional #[path] target under the source root."
                                ),
                                Some("Include at least one matching target module under `src/` or provide a fallback module file.".into()),
                            );
                        }
                    }
                }
                ModuleRef::InlinePathDir {
                    line,
                    col,
                    steps,
                    raw_path,
                } => {
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, true) else {
                        continue;
                    };
                    if let Err(reason) =
                        normalize_module_path(&dir, &raw_path, true, directory_exists)
                    {
                        let path_prose = md_prose_path(&format!("#[path = {raw_path:?}]"));
                        push_finding(
                            &mut converted.findings,
                            line,
                            Some(col),
                            Disposition::Rejected,
                            "UR4006",
                            format!("Unsupported {path_prose}: {reason}."),
                            Some("Point `#[path = \"...\"]` to a relative directory inside the crate source root.".into()),
                        );
                    }
                }
            }
        }
        for (line, col, name) in converted.traits.objects {
            if str_set_contains(&definitions, &name) {
                push_finding(
                    &mut converted.findings,
                    line,
                    Some(col),
                    Disposition::Rejected,
                    "UR3101",
                    format!(
                        "dyn {name} is not dyn-compatible because trait {name} declares an async fn. Return Pin<Box<dyn Future<Output = T> + '_>> or use async-trait."
                    ),
                    Some(format!(
                        "Change `{name}`'s async method to return `std::pin::Pin<Box<dyn std::future::Future<Output = T> + '_>>` (or add the `async-trait` crate)."
                    )),
                );
            }
        }
        if has_send_bound {
            for issue in converted.traits.async_send_issues {
                push_finding(
                    &mut converted.findings,
                    issue.await_line,
                    Some(issue.await_col),
                    Disposition::Rejected,
                    "UR3102",
                    format!(
                        "Rust's async Send check treats `mut {}` (holding non-Send `{}`) as live across `.await` because it is reassigned on line {}, unlike Rattle's precise liveness; shadow it with a fresh `let` binding or move it into an inner block before `.await`.",
                        issue.name, issue.non_send_type, issue.assign_line
                    ),
                    Some(format!(
                        "Scope `let {} = ...;` in `{{ ... }}` before `.await` and bind a fresh `let {} = ...;` after `.await` (verify drop order).",
                        issue.name, issue.name
                    )),
                );
            }
        }
        let display_slash = escape_display_path(&slash_cow(display));
        let target_slash = escape_display_path(&slash_cow(&target));
        source_files_seen.push(display_slash.clone());
        if count_path_get(&destinations, &target).is_some_and(|count| count > 1) {
            push_finding(
                &mut converted.findings,
                1,
                Some(1),
                Disposition::Rejected,
                "UR4007",
                format!("multiple sources map to src/{target_slash}."),
                Some(format!(
                    "Rename or remove one of the colliding `.rt`/`.rs` inputs that both emit `src/{target_slash}`."
                )),
            );
        } else if let Some(collision) = collisions.get(&lower_path_key(&slash_cow(&target))) {
            let target_code = md_code_span(&format!("src/{target_slash}"));
            let (message, fix) = match collision {
                PathCollision::Unicode => (
                    format!(
                        "Unicode-colliding sources map to src/{target_slash}; their Unicode spellings differ but they look the same apart from possible letter case."
                    ),
                    format!(
                        "Rename or remove one of the inputs targeting {target_code} so each output path is unique after Unicode NFC normalization and lowercasing."
                    ),
                ),
                PathCollision::Case => (
                    format!(
                        "case-colliding sources map to src/{target_slash}; files differing only by letter case overwrite each other on macOS and Windows."
                    ),
                    format!(
                        "Rename or remove one of the case-colliding inputs targeting {target_code} so every output path is unique regardless of letter case."
                    ),
                ),
            };
            push_finding(
                &mut converted.findings,
                1,
                Some(1),
                Disposition::Rejected,
                "UR4007",
                message,
                Some(fix),
            );
        }
        if !non_ascii_mod_paths.is_empty()
            && !converted.rust.is_empty()
            && !converted
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        {
            match convert::insert_mod_path_attrs(
                &converted.rust,
                non_ascii_mod_paths,
                &mut converted.output_lines,
                &mut converted.findings,
            ) {
                Ok(updated) => converted.rust = updated,
                Err(error) => {
                    push_finding(
                        &mut converted.findings,
                        1,
                        Some(1),
                        Disposition::Rejected,
                        "UR3208",
                        format!(
                            "Generated Rust did not parse after inserting #[path] on non-ASCII module: {error}."
                        ),
                        Some("Rename the non-ASCII module to ASCII or add `#[path = \"...\"]` manually in a `.rs` file.".into()),
                    );
                }
            }
        }
        // Resolution can reject an attribute provisionally retained by the lexer.
        let rejected_paths: std::collections::BTreeSet<_> = converted
            .findings
            .iter()
            .filter(|f| f.code == "UR4006")
            .map(|f| (f.line, f.col))
            .collect();
        converted
            .findings
            .retain(|f| f.code != "UR5101" || !rejected_paths.contains(&(f.line, f.col)));
        sort_by_stable(&mut converted.findings, |a, b| {
            (
                a.line,
                a.col.unwrap_or(0),
                severity_rank(a.disposition.label()),
                a.disposition.label(),
                a.message.as_str(),
            )
                .cmp(&(
                    b.line,
                    b.col.unwrap_or(0),
                    severity_rank(b.disposition.label()),
                    b.disposition.label(),
                    b.message.as_str(),
                ))
        });
        let mut failed = false;
        for finding in converted.findings {
            failed |= finding.disposition == Disposition::Rejected;
            let entry = Entry {
                file: display_slash.clone(),
                output: (!converted.rust.is_empty()).then(|| {
                    let line = finding
                        .output_line
                        .or_else(|| converted.output_lines.get(finding.line - 1).copied())
                        .unwrap_or(finding.line);
                    (target_slash.clone(), line)
                }),
                line: Some(finding.line),
                col: finding.col,
                snippet: finding.snippet,
                label: finding.disposition.label(),
                code: finding.code,
                message: finding.message,
                suggestion: finding.suggestion,
            };
            push_report_entry(&mut entries, &display_slash, &entry);
            located.push(entry);
        }
        let binary = target == Path::new("main.rs") || (custom && converted.main);
        if !failed && (binary || custom || target == Path::new("lib.rs")) {
            if let Some(section) = cargo_target(&target, binary) {
                manifest.push_str(&section.replace("PACKAGE", &package));
            } else {
                let first_snippet = source_text
                    .as_deref()
                    .or_else(|| (!converted.rust.is_empty()).then_some(converted.rust.as_str()))
                    .map(|s| s.strip_prefix('\u{feff}').unwrap_or(s))
                    .and_then(|s| convert::LineIndex::new(s).snippet_at(s, 1));
                let entry = Entry::located(
                    display_slash.clone(),
                    Some(1),
                    Some(1),
                    first_snippet,
                    "rejected",
                    "UR4008",
                    "Cargo target path needs UTF-8 without control characters.",
                    Some(
                        "Rename the entry file to a plain UTF-8 path without control characters."
                            .into(),
                    ),
                );
                push_report_entry(&mut entries, &display_slash, &entry);
                located.push(entry);
                failed = true;
            }
        }
        if failed {
            blocked += 1;
        } else {
            migrated += 1;
            let _ = writeln!(entries, "    {display_slash} -> src/{target_slash}");
            output.push((target, converted.rust));
        }
    }
    if !saw_source {
        project_issues += 1;
        let entry = Entry::located(
            ".",
            Some(1),
            None,
            None,
            "rejected",
            "UR4008",
            "no .rt or .rs source files found.",
            Some("Point `unrattle` at a `.rt`/`.rs` file or crate directory containing `src/main.rt` or `src/lib.rt`.".into()),
        );
        push_report_entry(&mut entries, ".", &entry);
        located.push(entry);
    } else if kind_is_dir && custom_root.is_none() && !has_conventional_root {
        project_issues += 1;
        let entry = Entry::located(
            ".",
            Some(1),
            None,
            None,
            "rejected",
            "UR4008",
            "directory needs a conventional main/lib entry or exactly one top-level source in the selected source root.",
            Some("Add `src/main.rt` or `src/lib.rt` (or pass a directory with one top-level `.rt`/`.rs` entry).".into()),
        );
        push_report_entry(&mut entries, ".", &entry);
        located.push(entry);
    }
    if kind_is_dir {
        let local_crate_names: Vec<String> =
            eligible_nested.iter().map(|(k, _)| k.clone()).collect();
        let build_bazel_src = input
            .build_bazel
            .as_deref()
            .map(|s| s.strip_prefix('\u{feff}').unwrap_or(s));
        let build = analyze_build_bazel(build_bazel_src, has_rt_source, &local_crate_names);
        for dep_name in build.local_deps {
            str_set_insert(&mut referenced_nested, dep_name);
        }
        if build.edition != "2024" {
            manifest = manifest.replacen(
                "edition = \"2024\"",
                &format!("edition = \"{}\"", build.edition),
                1,
            );
        }
        let bazel_idx = build_bazel_src.map(convert::LineIndex::new);
        for (line, explicit_col, disposition, code, message, suggestion) in build.findings {
            if disposition == Disposition::Rejected {
                project_issues += 1;
            }
            let (col, snippet) = match (build_bazel_src, bazel_idx.as_ref()) {
                (Some(src), Some(idx)) => (
                    explicit_col.or_else(|| idx.first_non_ws_col(src, line)),
                    idx.snippet_at(src, line),
                ),
                _ => (explicit_col, None),
            };
            let entry = Entry::located(
                "BUILD.bazel",
                Some(line),
                col,
                snippet,
                disposition.label(),
                code,
                message,
                Some(suggestion),
            );
            push_report_entry(&mut entries, "BUILD.bazel", &entry);
            located.push(entry);
        }

        // Convert any referenced direct nested library crates as Cargo path dependencies.
        let mut converted_deps = Vec::new();
        for name in referenced_nested {
            let Ok(en_idx) =
                eligible_nested.binary_search_by(|(k, _)| k.as_str().cmp(name.as_str()))
            else {
                continue;
            };
            let sub_root = &eligible_nested[en_idx].1;
            let sub_files = nested_inputs
                .iter_mut()
                .find(|(k, _)| k == &name)
                .map(|(_, v)| std::mem::take(v))
                .unwrap_or_default();
            let (sub_entry_rel, sub_entry_snippet) = sub_files
                .iter()
                .find_map(|f| {
                    let s = slash(&f.path);
                    matches!(
                        s.as_str(),
                        "src/lib.rt" | "src/lib.rs" | "lib.rt" | "lib.rs"
                    )
                    .then(|| {
                        let snip = f.text.as_ref().ok().and_then(|src| {
                            let clean = src.strip_prefix('\u{feff}').unwrap_or(src);
                            convert::LineIndex::new(clean).snippet_at(clean, 1)
                        });
                        (s, snip)
                    })
                })
                .unwrap_or_else(|| ("src/lib.rs".to_owned(), None));
            let sub_bazel = match nested_bazels
                .binary_search_by(|(p, _)| p.as_path().cmp(sub_root.as_path()))
                .ok()
                .map(|idx| &nested_bazels[idx].1)
            {
                Some(Ok(text)) => Some(text.clone()),
                Some(Err(err)) => {
                    project_issues += 1;
                    let file = slash(&sub_root.join("BUILD.bazel"));
                    let entry = Entry::located(
                        file.clone(),
                        Some(err.line),
                        None,
                        None,
                        "rejected",
                        "UR5006",
                        format!("Cannot read nested BUILD.bazel as UTF-8: {}.", err.message),
                        Some(format!(
                            "Re-save {} as valid UTF-8 and retry.",
                            md_code_span(&file)
                        )),
                    );
                    push_report_entry(&mut entries, &file, &entry);
                    located.push(entry);
                    continue;
                }
                None => None,
            };
            let sub_migration = migrate_inner(
                Input {
                    directory: true,
                    files: sub_files,
                    build_bazel: sub_bazel,
                    package: name.clone(),
                },
                mode,
                depth + 1,
            );
            let sub_prefix = slash(sub_root);
            let sub_clean = sub_migration.counts[1] == 0
                && sub_migration.counts[2] == 0
                && sub_migration.counts[3] == 0
                && sub_migration
                    .files
                    .iter()
                    .any(|(p, _)| p == Path::new("lib.rs"));
            let mut sub_blocked_sources: Vec<String> = if sub_clean {
                Vec::new()
            } else {
                sub_migration
                    .entries
                    .iter()
                    .filter(|e| e.label == "rejected")
                    .map(|e| e.file.clone())
                    .collect()
            };
            sort_by_stable(&mut sub_blocked_sources, String::cmp);
            sub_blocked_sources.dedup();
            for sub_src in &sub_migration.source_files {
                if sub_clean || str_set_contains(&sub_blocked_sources, sub_src) {
                    source_files_seen.push(format!("{sub_prefix}/{sub_src}"));
                }
            }
            for mut entry in sub_migration.entries {
                // Skip duplicate .antt entries already reported at root.
                if entry.file.ends_with(".antt") {
                    continue;
                }
                let prefixed = format!("{sub_prefix}/{}", entry.file);
                entry.file = prefixed.clone();
                if let Some((path, _)) = &mut entry.output {
                    *path = format!("crates/{name}/src/{path}");
                }
                if entry.line.is_some() {
                    push_report_entry(&mut entries, &prefixed, &entry);
                }
                located.push(entry);
            }
            if sub_clean {
                migrated += sub_migration.counts[0];
                let crate_dir = PathBuf::from("crates").join(&name);
                project_extra_files.push((
                    crate_dir.join("Cargo.toml"),
                    strip_profiles(&sub_migration.manifest),
                ));
                for (p, rust) in sub_migration.files {
                    let rt_candidate = format!("src/{}", slash(&p.with_extension("rt")));
                    let src_rel = if str_set_contains(&sub_migration.source_files, &rt_candidate) {
                        rt_candidate
                    } else {
                        format!("src/{}", slash(&p))
                    };
                    entries.push_str(&format!(
                        "    {sub_prefix}/{src_rel} -> {}/src/{}\n",
                        slash(&crate_dir),
                        slash(&p)
                    ));
                    project_extra_files.push((crate_dir.join("src").join(p), rust));
                }
                let crate_dir_s = slash(&crate_dir);
                let msg = format!(
                    "Converted local nested library crate `{name}` from {sub_prefix}/ to Cargo path dependency {crate_dir_s}/."
                );
                let fix = format!(
                    "Verify `{crate_dir_s}/` compiles as a Cargo path dependency with `cargo check --all-targets --offline`."
                );
                let report_entry = Entry::located(
                    format!("{sub_prefix}/"),
                    None,
                    None,
                    None,
                    "lowered",
                    "UR4009",
                    msg.clone(),
                    Some(fix.clone()),
                );
                push_report_entry(&mut entries, &format!("{sub_prefix}/"), &report_entry);
                located.push(Entry::located(
                    format!("{sub_prefix}/{sub_entry_rel}"),
                    Some(1),
                    Some(1),
                    sub_entry_snippet,
                    "lowered",
                    "UR4009",
                    msg,
                    Some(fix),
                ));
                converted_deps.push(name);
            } else {
                blocked += sub_migration.counts[1];
                project_issues += sub_migration.counts[3];
                if sub_migration.counts[1] == 0
                    && sub_migration.counts[2] == 0
                    && sub_migration.counts[3] == 0
                {
                    project_issues += 1;
                    let sub_dir = format!("{sub_prefix}/");
                    let sub_prose = md_prose_path(&sub_dir);
                    let sub_lib_code = md_code_span(&format!("{sub_prefix}/src/lib.rt"));
                    let entry = Entry::located(
                        sub_dir,
                        Some(1),
                        None,
                        None,
                        "rejected",
                        "UR4010",
                        format!(
                            "nested library crate `{name}` under {sub_prose} did not produce src/lib.rs."
                        ),
                        Some(format!(
                            "Ensure {sub_lib_code} (or `lib.rs`) exports the library crate cleanly."
                        )),
                    );
                    push_report_entry(&mut entries, &format!("{sub_prefix}/"), &entry);
                    located.push(entry);
                }
            }
        }
        if !converted_deps.is_empty() {
            manifest.push_str("\n[dependencies]\n");
            for dep in converted_deps {
                manifest.push_str(&format!("{dep} = {{ path = \"crates/{dep}\" }}\n"));
            }
        }
    }

    let summary = format!(
        "{migrated} source file(s) convertible, {blocked} blocked, {proof_files} AnTT file(s) requiring review, {project_issues} project issue(s)."
    );
    let mode_name = match mode {
        Mode::Strict => "strict",
        Mode::Checked => "checked",
        Mode::Audit => "audit (strict eligibility)",
    };
    let write = mode == Mode::Audit || (blocked == 0 && proof_files == 0 && project_issues == 0);
    let source_root = if base == nested_src.as_path() {
        "src/"
    } else {
        "."
    };
    let mut blocker_total = 0usize;
    let mut degraded_total = 0usize;
    let mut review_total = 0usize;
    for entry in &located {
        if entry.label == "rejected" {
            blocker_total += 1;
        } else if matches!(entry.label, "lowered" | "retained") {
            if entry.is_degraded() {
                degraded_total += 1;
            } else {
                review_total += 1;
            }
        }
    }
    let readiness_line = format!(
        "Diagnostics: {blocker_total} blocker(s), {degraded_total} degraded proof/contract check(s) (runtime-only, formal proofs NOT preserved), {review_total} semantic review item(s)."
    );
    let report = format!(
        "# UnRattle migration\n\nMode: {mode_name}.\n\n{summary}\n{readiness_line}\n\n\
         Source root: {source_root}. Input paths are relative to the input directory or shown as the input filename. \
         Retained and lowered entries describe eligible edits, including in audits and failed conversions.\n\n\
         Formal proofs and verification guarantees do not carry over to Rust. \
         Runtime assertions only check the listed subset on executed calls. \
         UnRattle checks Rust syntax. Review dependencies, module resolution, Rattle's \
         standard-library behavior, and target-specific assumptions in the generated project.\n\n\
         ## Files\n\n{entries}"
    );
    sort_by_stable(&mut source_files_seen, String::cmp);
    source_files_seen.dedup();
    // Canonical deterministic ordering across multi-file crates so CLI `--json`,
    // WASM `entries`, `output_targets`, and grouped readiness reports match identically.
    sort_by_stable(&mut located, |a, b| {
        (
            a.file.as_str(),
            a.line.unwrap_or(0),
            a.col.unwrap_or(0),
            severity_rank(a.label),
            a.label,
            a.message.as_str(),
        )
            .cmp(&(
                b.file.as_str(),
                b.line.unwrap_or(0),
                b.col.unwrap_or(0),
                severity_rank(b.label),
                b.label,
                b.message.as_str(),
            ))
    });
    Migration {
        write,
        summary,
        counts: [migrated, blocked, proof_files, project_issues],
        report,
        manifest,
        files: output,
        extra_files: project_extra_files,
        source_files: source_files_seen,
        ignored_files,
        entries: located,
    }
}

type BuildFinding = (
    usize,
    Option<usize>,
    Disposition,
    &'static str,
    String,
    String,
);

struct BuildAnalysis {
    edition: &'static str,
    local_deps: Vec<String>,
    findings: Vec<BuildFinding>,
}

/// Strips a `#` comment outside single- or double-quoted Bazel string literals.
fn bazel_strip_comment(raw_line: &str) -> &str {
    let bytes = raw_line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'#' => return &raw_line[..i],
            _ => {}
        }
    }
    raw_line
}

/// Finds the one-based Unicode character column of keyword argument `name = ...`
/// outside string literals and `#` comments on a Bazel line.
fn bazel_clause_col(raw_line: &str, name: &str) -> Option<usize> {
    let code = bazel_strip_comment(raw_line);
    let bytes = code.as_bytes();
    let name_bytes = name.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(b, b'"' | b'\'') {
            quote = Some(b);
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(name_bytes) {
            let before_ok =
                i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
            let after_start = i + name_bytes.len();
            let after_ident_ok = after_start == bytes.len()
                || (!bytes[after_start].is_ascii_alphanumeric() && bytes[after_start] != b'_');
            if before_ok && after_ident_ok {
                let after = code[after_start..].trim_start();
                if after.starts_with('=') && !after.starts_with("==") {
                    let prefix = &code[..i];
                    return Some(if prefix.is_ascii() {
                        prefix.len() + 1
                    } else {
                        prefix.chars().count() + 1
                    });
                }
            }
        }
        i += 1;
    }
    None
}

/// Finds the byte index of the first `]` outside single- or double-quoted
/// Bazel string literals in a comment-stripped line.
fn bazel_find_bracket_close(code: &str) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b']' => return Some(i),
            _ => {}
        }
    }
    None
}

/// Bazel rule settings that affect crate semantics. Supported `crate_edition`
/// values are carried over to `Cargo.toml` when compatible; auxiliary
/// `errors_test(...)` rules (which test separate negative files outside `src/`)
/// do not constrain the crate itself.
fn analyze_build_bazel(
    text: Option<&str>,
    has_rt_source: bool,
    local_crates: &[String],
) -> BuildAnalysis {
    let mut analysis = BuildAnalysis {
        edition: "2024",
        local_deps: Vec::new(),
        findings: Vec::new(),
    };
    let Some(text) = text else {
        return analysis;
    };
    let settings: [(&str, &str, &str); 3] = [
        (
            "crate_features",
            "crate_features turns on cfg features that the generated Cargo.toml does not declare; declare matching [features] in Cargo.toml and pass --features.",
            "Add matching entries under `[features]` in `Cargo.toml` and build with `cargo check --features <name>`.",
        ),
        (
            "crate_env",
            "crate_env supplies env! values that the generated project does not set; emit cargo:rustc-env=KEY=VAL in build.rs or read std::env::var.",
            "Emit `println!(\"cargo:rustc-env=KEY=VAL\");` from `build.rs` or switch to `std::env::var(\"KEY\")`.",
        ),
        (
            "debug_assertions",
            "debug_assertions changes cfg(debug_assertions); Cargo's profiles decide it instead (configure [profile.dev]/[profile.release] debug-assertions and test both profiles).",
            "Configure `debug-assertions = true/false` under `[profile.dev]` / `[profile.release]` in `Cargo.toml` and test both profiles.",
        ),
    ];
    let lines: Vec<&str> = text.lines().collect();
    let mut paren_depth: usize = 0;
    let mut current_rule: Option<(String, usize)> = None;
    let mut saw_edition: Option<&'static str> = None;
    let mut index = 0;
    while index < lines.len() {
        let raw_line = lines[index];
        let code = bazel_strip_comment(raw_line);
        let trimmed = code.trim_start();

        // Update rule context before inspecting attributes on this line if the
        // rule call opens on this line. Track whether `errors_test(` opened on
        // this line even if its closing `)` is on the same line.
        let mut next_rule = current_rule.clone();
        let mut next_depth = paren_depth;
        let saw_errors_test_on_line =
            update_bazel_rule_state(code, &mut next_rule, &mut next_depth);

        let in_errors_test = saw_errors_test_on_line
            || current_rule
                .as_ref()
                .or(next_rule.as_ref())
                .is_some_and(|(name, _)| name == "errors_test");

        if !in_errors_test {
            let mut pending_clauses: VecDeque<(&str, usize, &str)> = bazel_line_clauses(trimmed)
                .into_iter()
                .map(|c| (c, index + 1, raw_line))
                .collect();
            while let Some((clause, clause_line, clause_raw)) = pending_clauses.pop_front() {
                if let Some(value) = clause
                    .strip_prefix("deps")
                    .and_then(|s| s.trim_start().strip_prefix('='))
                {
                    let mut list = value.trim().to_owned();
                    let mut trailing: Option<(&str, usize, &str)> = None;
                    if list.is_empty() {
                        while list.is_empty() && index + 1 < lines.len() {
                            index += 1;
                            let next_code = bazel_strip_comment(lines[index]);
                            update_bazel_rule_state(next_code, &mut next_rule, &mut next_depth);
                            let next_trimmed = next_code.trim();
                            if next_trimmed.is_empty() {
                                continue;
                            }
                            let mut parts = bazel_line_clauses(next_trimmed).into_iter();
                            if let Some(first) = parts.next() {
                                list = first.to_owned();
                                for rest_clause in parts {
                                    pending_clauses.push_back((
                                        rest_clause,
                                        index + 1,
                                        lines[index],
                                    ));
                                }
                            }
                        }
                    }
                    if list.starts_with('[') && bazel_find_bracket_close(&list).is_none() {
                        while index + 1 < lines.len() {
                            index += 1;
                            let next_code = bazel_strip_comment(lines[index]);
                            update_bazel_rule_state(next_code, &mut next_rule, &mut next_depth);
                            if let Some(close_pos) = bazel_find_bracket_close(next_code) {
                                let after = next_code[close_pos + 1..].trim_start();
                                if after.is_empty()
                                    || after.starts_with(',')
                                    || after.starts_with(')')
                                {
                                    let head = next_code[..=close_pos].trim();
                                    if !head.is_empty() {
                                        list.push(' ');
                                        list.push_str(head);
                                    }
                                    let rest = after.strip_prefix(',').unwrap_or(after).trim();
                                    if !rest.is_empty() && rest != ")" {
                                        trailing = Some((rest, index + 1, lines[index]));
                                    }
                                } else {
                                    // Keep non-delimiter continuations after `]` (e.g.
                                    // `] + [":ext"]` or `] + select(...)`) attached to `list`
                                    // up to the first top-level comma so external deps are
                                    // never silently dropped.
                                    let mut parts =
                                        bazel_line_clauses(next_code.trim()).into_iter();
                                    if let Some(first) = parts.next() {
                                        list.push(' ');
                                        list.push_str(first);
                                        for rest_clause in parts {
                                            pending_clauses.push_back((
                                                rest_clause,
                                                index + 1,
                                                lines[index],
                                            ));
                                        }
                                    }
                                }
                                break;
                            }
                            let next = next_code.trim();
                            if !next.is_empty() {
                                list.push(' ');
                                list.push_str(next);
                            }
                        }
                    }
                    match resolve_bazel_deps(&list, local_crates) {
                        Some(matched_local) => analysis.local_deps.extend(matched_local),
                        None => analysis.findings.push((
                            clause_line,
                            bazel_clause_col(clause_raw, "deps"),
                            Disposition::Rejected,
                            "UR5002",
                            "Bazel deps require manual Cargo dependency resolution; convert external crates separately and add them under [dependencies] in Cargo.toml.".into(),
                            "Convert each external crate separately and add `<crate> = { path = \"../<crate>-rs\" }` under `[dependencies]` in `Cargo.toml`.".into(),
                        )),
                    }
                    if let Some((rest, rest_line, rest_raw)) = trailing {
                        for next_clause in bazel_line_clauses(rest) {
                            pending_clauses.push_back((next_clause, rest_line, rest_raw));
                        }
                    }
                    continue;
                }
                if let Some(value) = clause
                    .strip_prefix("crate_edition")
                    .and_then(|s| s.trim_start().strip_prefix('='))
                {
                    let line_no = clause_line;
                    let col_no = bazel_clause_col(clause_raw, "crate_edition");
                    let mut ed_val = value.trim().to_owned();
                    if ed_val.is_empty() {
                        while ed_val.is_empty() && index + 1 < lines.len() {
                            index += 1;
                            let next_code = bazel_strip_comment(lines[index]);
                            update_bazel_rule_state(next_code, &mut next_rule, &mut next_depth);
                            let next_trimmed = next_code.trim();
                            if !next_trimmed.is_empty() {
                                let mut parts = bazel_line_clauses(next_trimmed).into_iter();
                                if let Some(first) = parts.next() {
                                    ed_val = first.to_owned();
                                    for rest_clause in parts {
                                        pending_clauses.push_back((
                                            rest_clause,
                                            index + 1,
                                            lines[index],
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    match parse_cargo_edition(&ed_val) {
                        Some(ed) => {
                            if let Some(prev) = saw_edition
                                && prev != ed
                            {
                                analysis.findings.push((
                                    line_no,
                                    col_no,
                                    Disposition::Rejected,
                                    "UR5005",
                                    format!(
                                        "conflicting crate_edition values ({prev:?} vs {ed:?}) in BUILD.bazel."
                                    ),
                                    "Use a single consistent `crate_edition` per crate or split targets into separate crates.".into(),
                                ));
                            } else if ed != "2024" && has_rt_source {
                                analysis.findings.push((
                                    line_no,
                                    col_no,
                                    Disposition::Rejected,
                                    "UR5005",
                                    format!(
                                        "crate_edition = {ed:?} applies only to .rs files in Rattle while .rt files keep edition 2024; Cargo uses one edition per crate."
                                    ),
                                    "Move older-edition `.rs` files into a separate path-dependency crate, or migrate them to edition 2024.".into(),
                                ));
                            } else {
                                saw_edition = Some(ed);
                                analysis.edition = ed;
                                analysis.findings.push((
                                    line_no,
                                    col_no,
                                    Disposition::Lowered,
                                    "UR5004",
                                    format!(
                                        "crate_edition = {ed:?} carried over to Cargo.toml edition = {ed:?}."
                                    ),
                                    format!(
                                        "Verify compilation under edition `{ed}` with `cargo check --all-targets --offline`."
                                    ),
                                ));
                            }
                        }
                        None => {
                            analysis.findings.push((
                                line_no,
                                col_no,
                                Disposition::Rejected,
                                "UR5005",
                                "crate_edition selects an unsupported Rust edition; expected \"2015\", \"2018\", \"2021\", or \"2024\".".into(),
                                "Set `crate_edition` to a supported Rust edition (`\"2015\"`, `\"2018\"`, `\"2021\"`, or `\"2024\"`).".into(),
                            ));
                        }
                    }
                    continue;
                }
                for (name, message, suggestion) in settings {
                    if clause
                        .strip_prefix(name)
                        .is_some_and(|rest| rest.trim_start().starts_with('='))
                    {
                        analysis.findings.push((
                            clause_line,
                            bazel_clause_col(clause_raw, name),
                            Disposition::Rejected,
                            "UR5003",
                            message.into(),
                            suggestion.into(),
                        ));
                    }
                }
            }
        }
        current_rule = next_rule;
        paren_depth = next_depth;
        index += 1;
    }
    analysis
}

/// Splits a Bazel line into keyword-argument clauses, handling both multi-line
/// attributes (`deps = [...]`) and single-line rule calls (`rule(a = 1, b = 2)`).
fn bazel_line_clauses(trimmed: &str) -> Vec<&str> {
    let bytes = trimmed.as_bytes();
    // Check if the line starts with `<ident>(` (a rule call on one line).
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    let inner = if i > 0 && trimmed[i..].trim_start().starts_with('(') {
        let open = trimmed[i..].find('(').unwrap() + i;
        let rest = &trimmed[open + 1..];
        rest.trim_end().strip_suffix(')').unwrap_or(rest)
    } else {
        trimmed
    };
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let ibytes = inner.as_bytes();
    for (pos, &b) in ibytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                let piece = inner[start..pos].trim();
                if !piece.is_empty() {
                    parts.push(piece);
                }
                start = pos + 1;
            }
            _ => {}
        }
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn update_bazel_rule_state(
    code: &str,
    current_rule: &mut Option<(String, usize)>,
    paren_depth: &mut usize,
) -> bool {
    let bytes = code.as_bytes();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut saw_errors_test = false;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => {
                quote = Some(b);
                i += 1;
            }
            b'(' => {
                *paren_depth += 1;
                i += 1;
            }
            b')' => {
                *paren_depth = paren_depth.saturating_sub(1);
                if let Some((_, depth)) = current_rule
                    && *paren_depth <= *depth
                {
                    *current_rule = None;
                }
                i += 1;
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let ident = &code[start..i];
                let mut k = i;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < bytes.len()
                    && bytes[k] == b'('
                    && current_rule.is_none()
                    && !matches!(ident, "load" | "glob")
                {
                    if ident == "errors_test" {
                        saw_errors_test = true;
                    }
                    *current_rule = Some((ident.to_owned(), *paren_depth));
                }
            }
            _ => i += 1,
        }
    }
    saw_errors_test
}

fn parse_cargo_edition(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim().trim_end_matches([',', ')', ' ', '\t']);
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })?;
    match unquoted {
        "2015" => Some("2015"),
        "2018" => Some("2018"),
        "2021" => Some("2021"),
        "2024" => Some("2024"),
        _ => None,
    }
}

fn resolve_bazel_deps(raw: &str, local_crates: &[String]) -> Option<Vec<String>> {
    let trimmed = raw.trim().trim_end_matches([',', ')', ' ', '\t']);
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))?;
    let mut matched_local = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let dep = item
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| item.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))?;
        if matches!(
            dep,
            "//library/std"
                | "//library/core"
                | "//library/alloc"
                | "@rattle//library/std"
                | "@rattle//library/core"
                | "@rattle//library/alloc"
        ) {
            continue;
        }
        let target = dep
            .rsplit(['/', ':'])
            .next()
            .unwrap_or("")
            .replace('-', "_");
        if !target.is_empty() && str_set_contains(local_crates, &target) {
            matched_local.push(target);
            continue;
        }
        return None;
    }
    Some(matched_local)
}

const MANIFEST: &str = r#"[package]
name = "migrated-rattle"
version = "0.1.0"
edition = "2024"
publish = false

[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
"#;

#[cfg(test)]
mod bazel_tests {
    use crate::convert::Disposition;

    #[test]
    fn unknown_bazel_dependencies_are_located() {
        let none: Vec<String> = Vec::new();
        assert_eq!(
            super::analyze_build_bazel(Some("# deps = []\n deps = [\":other\"],"), false, &none)
                .findings[0]
                .0,
            2
        );
        assert!(
            super::analyze_build_bazel(Some("deps = [\"@rattle//library/std\"],"), false, &none)
                .findings
                .is_empty()
        );
        assert!(
            super::analyze_build_bazel(
                Some("deps = [\n    \"//library/core\",\n    \"//library/std\",\n],"),
                false,
                &none
            )
            .findings
            .is_empty()
        );
        assert!(
            super::analyze_build_bazel(Some("deps = [\"//library/core\"],"), false, &none)
                .findings
                .is_empty()
        );
        assert_eq!(
            super::analyze_build_bazel(
                Some("deps = [\n    \"//library/std\",\n    \"//tests/other/shapes\",\n],"),
                false,
                &none
            )
            .findings[0]
                .0,
            1
        );
        let local: Vec<String> = vec!["shapes".into()];
        let matched = super::analyze_build_bazel(
            Some("deps = [\n    \"//library/std\",\n    \"//tests/dialect/dyn_impls/shapes\",\n],"),
            false,
            &local,
        );
        assert!(matched.findings.is_empty());
        assert_eq!(matched.local_deps, vec!["shapes".to_owned()]);
        // Auxiliary errors_test rules testing the crate itself do not reject the crate.
        let lib_with_err_test = r#"
rattle_library(
    name = "gauges",
    deps = ["//library/std"],
)
errors_test(
    name = "misuses_test",
    src = "misuses.rs",
    deps = [
        ":gauges",
        "//library/std",
    ],
)
"#;
        assert!(
            super::analyze_build_bazel(Some(lib_with_err_test), false, &none)
                .findings
                .is_empty()
        );
        // Edition 2021 lowers for .rs crates, rejects for .rt crates, and rejects unknown editions.
        let rs_ed = super::analyze_build_bazel(Some("crate_edition = \"2021\","), false, &none);
        assert_eq!(rs_ed.edition, "2021");
        assert_eq!(rs_ed.findings[0].2, Disposition::Lowered);
        assert_eq!(rs_ed.findings[0].1, Some(1));
        let rt_ed = super::analyze_build_bazel(Some("crate_edition = \"2021\","), true, &none);
        assert_eq!(rt_ed.findings[0].2, Disposition::Rejected);
        let bad_ed = super::analyze_build_bazel(Some("crate_edition = \"2026\","), false, &none);
        assert_eq!(bad_ed.findings[0].2, Disposition::Rejected);
        // Single-line rule pins exact column of the offending attribute.
        let single_line = super::analyze_build_bazel(
            Some("rattle_library(name = \"below\", debug_assertions = False)"),
            false,
            &none,
        );
        assert_eq!(single_line.findings[0].1, Some(32));
        // Quoted strings containing attribute-like text or `#` must not confuse column lookup or comment stripping (M3).
        let quoted_attr = super::analyze_build_bazel(
            Some("rattle_library(name = \"debug_assertions = False\", debug_assertions = False)"),
            false,
            &none,
        );
        assert_eq!(quoted_attr.findings.len(), 1);
        assert_eq!(quoted_attr.findings[0].1, Some(51));
        let quoted_hash = super::analyze_build_bazel(
            Some("rattle_library(name = \"foo#bar\", debug_assertions = False)"),
            false,
            &none,
        );
        assert_eq!(quoted_hash.findings.len(), 1);
        assert_eq!(quoted_hash.findings[0].1, Some(34));
        let escaped_quote_hash = super::analyze_build_bazel(
            Some("rattle_library(name = \"a\\\"#b\", debug_assertions = False)"),
            false,
            &none,
        );
        assert_eq!(escaped_quote_hash.findings.len(), 1);
        assert_eq!(escaped_quote_hash.findings[0].1, Some(32));
    }

    #[test]
    fn readiness_groups_blockers_and_reviews_honestly() {
        use super::{Input, SourceFile, migrate};
        use crate::convert::Mode;
        use std::path::PathBuf;

        // Clean multi-file project -> 100% ready with review items grouped.
        let clean = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rt"),
                        text: Ok(
                            "#![dialect(Rust)]\nmod helper;\nfn main() -> u8 { helper::v() }\n"
                                .into(),
                        ),
                    },
                    SourceFile {
                        path: PathBuf::from("src/helper.rt"),
                        text: Ok("pub fn v() -> u8 { 0 }\n".into()),
                    },
                ],
                build_bazel: None,
                package: "clean_demo".into(),
            },
            Mode::Strict,
        );
        let r = clean.readiness();
        assert!(r.ready_to_compile);
        assert_eq!(r.convertible_pct, 100);
        assert_eq!(r.convertible_files, 2);
        assert_eq!(r.compatible_files, 1);
        assert_eq!(r.review_files, 1);
        assert_eq!(r.total_source_files, 2);
        assert_eq!(r.blocker_items, 0);
        assert!(r.review_items >= 2);
        assert_eq!(r.files.len(), 2);
        assert_eq!(r.files[0].file, "src/helper.rt");
        assert_eq!(r.files[0].status, "compatible");
        assert_eq!(r.files[1].file, "src/main.rt");
        assert_eq!(r.files[1].status, "review");
        let md = clean.readiness_markdown();
        assert!(md.contains("Ready to compile"), "{md}");
        assert!(md.contains("2/2 source file(s) (100%)"), "{md}");
        assert!(md.contains("## Automated rewrites & review items"), "{md}");
        assert!(md.contains("## Compatible files (no edits needed)"), "{md}");
        assert!(md.contains("- `src/helper.rt`"), "{md}");
        assert!(!md.contains("## Blockers"), "{md}");

        // Mixed project (1 convertible, 1 blocked, 1 AnTT proof) -> 50%, grouped by file:line.
        let mixed = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rt"),
                        text: Ok("#![dialect(Rust)]\nmod bad;\nfn main() { bad::run(); }\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("src/bad.rt"),
                        text: Ok("#[total]\npub fn run() { let _ = unsafe { 1 }; }\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("proofs/spec.antt"),
                        text: Ok("theorem t : True\n".into()),
                    },
                ],
                build_bazel: None,
                package: "mixed_demo".into(),
            },
            Mode::Audit,
        );
        let rm = mixed.readiness();
        assert!(!rm.ready_to_compile);
        assert_eq!(rm.convertible_files, 1);
        assert_eq!(rm.blocked_files, 1);
        assert_eq!(rm.proof_files, 1);
        assert_eq!(rm.convertible_pct, 50);
        assert_eq!(rm.blocker_items, 3);
        assert!(rm.blockers_by_file.contains_key("src/bad.rt"));
        assert!(rm.blockers_by_file.contains_key("proofs/spec.antt"));
        let md = mixed.readiness_markdown();
        assert!(md.contains("### `src/bad.rt`"), "{md}");
        assert!(md.contains("`src/bad.rt:1:1`"), "{md}");
        assert!(md.contains("`src/bad.rt:2:24`"), "{md}");
        assert!(md.contains("Code: `#[total]`"), "{md}");
        assert!(md.contains("Fix: Remove `#[total]`"), "{md}");
        assert!(md.contains("### `proofs/spec.antt`"), "{md}");
        assert!(md.contains("`proofs/spec.antt:1:1`"), "{md}");
        assert!(md.contains("Code: `theorem t : True`"), "{md}");
        assert!(
            mixed.entries.iter().all(|e| e.suggestion.is_some()),
            "every diagnostic should include an actionable suggestion"
        );
    }

    #[test]
    fn package_name_rejects_rust_keywords_and_windows_reserved_names() {
        for bad in [
            "match", "async", "type", "fn", "crate", "self", "NUL", "con", "com1",
        ] {
            assert_eq!(super::package_name(Some(bad)), "migrated-rattle", "{bad}");
        }
        assert_eq!(super::package_name(Some("my_crate-1")), "my_crate-1");
    }

    #[test]
    fn large_checked_modules_share_one_worker_pool() {
        use super::{Input, SourceFile, migrate};
        use crate::convert::{ITEM_POOLS, Mode, convert};

        if std::thread::available_parallelism().map_or(1, usize::from) < 2 {
            return;
        }
        let mut module = String::from("#![dialect(Rust)]\n");
        for i in 0..50 {
            module.push_str(&format!(
                "pub fn f{i}(x:u8)->u8 requires {{ x ≡ 7 }} {{ x }}\n"
            ));
        }
        module.push_str(&format!("//{}", "雪".repeat(12_000)));
        // Establish that the same source actually crosses both verification thresholds.
        ITEM_POOLS.set(0);
        let single = convert(&module, true, false, Mode::Checked);
        assert_eq!(ITEM_POOLS.get(), 1);
        let mut root = String::from("#![dialect(Rust)]\n");
        let mut files = Vec::new();
        for i in 0..23 {
            root.push_str(&format!("pub mod m{i};\n"));
            files.push(SourceFile {
                path: format!("m{i}.rt").into(),
                text: Ok(module.clone()),
            });
        }
        files.push(SourceFile {
            path: "lib.rt".into(),
            text: Ok(root),
        });
        let result = migrate(
            Input {
                directory: true,
                files,
                package: "bounded".into(),
                build_bazel: None,
            },
            Mode::Checked,
        );
        assert!(result.write, "{}", result.report);
        assert_eq!(result.files.len(), 24);
        assert_eq!(
            result
                .files
                .iter()
                .filter(|(_, rust)| *rust == single.rust)
                .count(),
            23
        );
        assert_eq!(ITEM_POOLS.get(), 1);
    }

    #[test]
    fn parallel_multi_file_conversion_is_deterministic_and_preserves_col_snippets() {
        use super::{Input, SourceFile, migrate};
        use crate::convert::Mode;
        use std::path::PathBuf;

        let mut files = Vec::new();
        let mut main_src = String::from("#![dialect(Rust)]\n");
        for i in 0..16 {
            main_src.push_str(&format!("mod m_{i:02};\n"));
            files.push(SourceFile {
                path: PathBuf::from(format!("src/m_{i:02}.rt")),
                text: Ok(format!(
                    "#[inline]\npub fn val_{i:02}() -> u32 {{ {} }}\n",
                    i + 1
                )),
            });
        }
        main_src.push_str("fn main() { let _ = m_00::val_00(); }\n");
        files.push(SourceFile {
            path: PathBuf::from("src/main.rt"),
            text: Ok(main_src),
        });

        let run1 = migrate(
            Input {
                directory: true,
                files: files
                    .iter()
                    .map(|f| SourceFile {
                        path: f.path.clone(),
                        text: f.text.clone(),
                    })
                    .collect(),
                build_bazel: None,
                package: "par_demo".into(),
            },
            Mode::Strict,
        );
        let run2 = migrate(
            Input {
                directory: true,
                files,
                build_bazel: None,
                package: "par_demo".into(),
            },
            Mode::Strict,
        );
        assert!(run1.write);
        assert_eq!(run1.files.len(), 17);
        assert_eq!(run1.report, run2.report);
        assert_eq!(run1.manifest, run2.manifest);
        assert_eq!(run1.files, run2.files);
        let first_entry = run1.entries.first().expect("expected entries");
        assert_eq!(first_entry.col, Some(1));
        assert!(first_entry.snippet.is_some());
    }

    #[test]
    fn multi_file_diagnostics_have_exact_cols_severity_and_input_order_determinism() {
        use super::{Input, SourceFile, migrate};
        use crate::convert::Mode;
        use std::path::PathBuf;

        let make_files = || {
            vec![
                SourceFile {
                    path: PathBuf::from("specs/z_proof.antt"),
                    text: Ok("  theorem ok : True\n".into()),
                },
                SourceFile {
                    path: PathBuf::from("src/clean.rs"),
                    text: Ok("pub fn ok() -> u8 { 1 }\n".into()),
                },
                SourceFile {
                    path: PathBuf::from("src/a.rs"),
                    text: Ok("  #[path = \"b.rs\"]\npub mod b;\n".into()),
                },
                SourceFile {
                    path: PathBuf::from("src/b.rs"),
                    text: Ok("    #[path = \"a.rs\"]\npub mod a;\n".into()),
                },
                SourceFile {
                    path: PathBuf::from("src/main.rt"),
                    text: Ok("#![dialect(Rust)]\nmod clean;\nmod a;\nfn main() { let _ = clean::ok(); }\n".into()),
                },
            ]
        };
        let bazel = Some("rattle_library(name = \"demo\", debug_assertions = False)\n".to_owned());

        let fwd = migrate(
            Input {
                directory: true,
                files: make_files(),
                build_bazel: bazel.clone(),
                package: "det_demo".into(),
            },
            Mode::Audit,
        );
        let mut rev_files = make_files();
        rev_files.reverse();
        let rev = migrate(
            Input {
                directory: true,
                files: rev_files,
                build_bazel: bazel,
                package: "det_demo".into(),
            },
            Mode::Audit,
        );

        assert_eq!(fwd.report, rev.report);
        assert_eq!(fwd.readiness(), rev.readiness());
        assert_eq!(fwd.readiness_markdown(), rev.readiness_markdown());
        let sig = |m: &super::Migration| {
            m.entries
                .iter()
                .map(|e| {
                    (
                        e.file.clone(),
                        e.line,
                        e.col,
                        e.label,
                        e.severity(),
                        e.snippet.clone(),
                        e.message.clone(),
                        e.suggestion.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(sig(&fwd), sig(&rev));

        // Canonical file ordering: BUILD.bazel < specs/z_proof.antt < src/a.rs < src/b.rs < src/main.rt.
        let entry_files: Vec<&str> = fwd.entries.iter().map(|e| e.file.as_str()).collect();
        let mut sorted_files = entry_files.clone();
        sorted_files.sort();
        assert_eq!(entry_files, sorted_files);

        // Exact columns: BUILD.bazel debug_assertions at col 31, cyclic #[path] at col 5 in src/b.rs.
        let bazel_entry = fwd
            .entries
            .iter()
            .find(|e| e.file == "BUILD.bazel")
            .expect("BUILD.bazel entry");
        assert_eq!(bazel_entry.col, Some(31));
        assert_eq!(bazel_entry.severity(), "blocker");
        let cyc_entry = fwd
            .entries
            .iter()
            .find(|e| e.file == "src/b.rs" && e.message.contains("circular module"))
            .expect("cyclic entry");
        assert_eq!(cyc_entry.col, Some(5));
        assert_eq!(cyc_entry.severity(), "blocker");

        // Per-file readiness distinguishes compatible, review, and blocked files cleanly.
        let readiness = fwd.readiness();
        assert_eq!(readiness.compatible_files, 1);
        assert_eq!(readiness.review_files, 2);
        assert!(
            readiness
                .files
                .iter()
                .any(|f| f.file == "src/clean.rs" && f.status == "compatible")
        );
        assert!(
            readiness
                .files
                .iter()
                .any(|f| f.file == "src/main.rt" && f.status == "review")
        );
        assert!(
            readiness
                .files
                .iter()
                .any(|f| f.file == "src/b.rs" && f.status == "blocked")
        );
        assert_eq!(
            readiness.compatible_files + readiness.review_files,
            readiness.convertible_files
        );
        assert_eq!(
            readiness.convertible_files + readiness.blocked_files,
            readiness.total_source_files
        );
        assert_eq!(readiness.files.len(), readiness.total_source_files);
    }

    #[test]
    fn readiness_invariants_exclude_config_files_blocked_subcrates_and_escape_backticks() {
        use super::{Input, SourceFile, migrate};
        use crate::convert::Mode;
        use std::path::PathBuf;

        // M1-1: 1-file .rs crate + BUILD.bazel crate_edition = "2021" must keep
        // compatible_files + review_files == convertible_files == 1 (never counting BUILD.bazel).
        let rs_with_bazel = migrate(
            Input {
                directory: true,
                files: vec![SourceFile {
                    path: PathBuf::from("src/main.rs"),
                    text: Ok("fn main() {}\n".into()),
                }],
                build_bazel: Some(
                    "program_test(name = \"ed\", crate_edition = \"2021\", deps = [\"//library/std\"])\n"
                        .into(),
                ),
                package: "ed_demo".into(),
            },
            Mode::Strict,
        );
        let r1 = rs_with_bazel.readiness();
        assert!(r1.ready_to_compile);
        assert_eq!(r1.total_source_files, 1);
        assert_eq!(r1.convertible_files, 1);
        assert_eq!(r1.compatible_files, 1);
        assert_eq!(r1.review_files, 0);
        assert_eq!(r1.compatible_files + r1.review_files, r1.convertible_files);
        assert_eq!(r1.files.len(), 1);
        assert_eq!(r1.files[0].file, "src/main.rs");
        assert_eq!(r1.review_items, 1);
        assert!(r1.reviews_by_file.contains_key("BUILD.bazel"));

        // M1-2: Blocked nested library crate (below/BUILD.bazel rejects while below/src/lib.rs is clean)
        // must NOT count below/src/lib.rs as compatible or convertible.
        let blocked_sub_bazel = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rs"),
                        text: Ok("fn main() { below::here(); }\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("below/src/lib.rs"),
                        text: Ok("pub fn here() {}\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("below/BUILD.bazel"),
                        text: Ok(
                            "rattle_library(name = \"foo#bar\", debug_assertions = False)\n".into(),
                        ),
                    },
                ],
                build_bazel: None,
                package: "sub_blocked_bazel".into(),
            },
            Mode::Audit,
        );
        let r2 = blocked_sub_bazel.readiness();
        assert_eq!(r2.total_source_files, 1);
        assert_eq!(r2.convertible_files, 1);
        assert_eq!(r2.compatible_files, 1);
        assert_eq!(r2.review_files, 0);
        assert_eq!(r2.compatible_files + r2.review_files, r2.convertible_files);
        assert_eq!(r2.files.len(), 1);
        assert!(!r2.files.iter().any(|f| f.file == "below/src/lib.rs"));
        let md2 = blocked_sub_bazel.readiness_markdown();
        assert!(!md2.contains("below/src/lib.rs"), "{md2}");
        assert!(md2.contains("below/BUILD.bazel:1:34"), "{md2}");

        // M1-3: Blocked nested crate with one blocked file and one clean helper must only
        // include the blocked file in readiness.files, preserving compatible+review==convertible.
        let blocked_sub_src = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rs"),
                        text: Ok("fn main() { sub::here(); }\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("sub/src/lib.rt"),
                        text: Ok("#![dialect(Rust)]\nmod ok;\npub fn here() { let _ = unsafe { ok::v() }; }\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("sub/src/ok.rs"),
                        text: Ok("pub fn v() -> u8 { 1 }\n".into()),
                    },
                ],
                build_bazel: None,
                package: "sub_blocked_src".into(),
            },
            Mode::Audit,
        );
        let r3 = blocked_sub_src.readiness();
        assert_eq!(r3.convertible_files, 1);
        assert_eq!(r3.blocked_files, 1);
        assert_eq!(r3.total_source_files, 2);
        assert_eq!(r3.compatible_files, 1);
        assert_eq!(r3.review_files, 0);
        assert_eq!(r3.compatible_files + r3.review_files, r3.convertible_files);
        assert_eq!(r3.files.len(), 2);
        assert!(
            r3.files
                .iter()
                .any(|f| f.file == "sub/src/lib.rt" && f.status == "blocked")
        );
        assert!(!r3.files.iter().any(|f| f.file == "sub/src/ok.rs"));

        // L1: CommonMark backtick fence escaping for filenames and code snippets containing backticks.
        let backtick_case = migrate(
            Input {
                directory: false,
                files: vec![SourceFile {
                    path: PathBuf::from("a`b.rt"),
                    text: Ok(
                        "#![dialect(Rust)]\nfn main() { /* ``` */ let _ = unsafe { 1 }; }\n".into(),
                    ),
                }],
                build_bazel: None,
                package: "bt".into(),
            },
            Mode::Audit,
        );
        let md_bt = backtick_case.readiness_markdown();
        assert!(md_bt.contains("### ``a`b.rt``"), "{md_bt}");
        assert!(md_bt.contains("- ``a`b.rt:2:31``"), "{md_bt}");
        assert!(
            md_bt.contains("Code: ````fn main() { /* ``` */ let _ = unsafe { 1 }; }````"),
            "{md_bt}"
        );
        // Backticks at start/end get space padding per CommonMark §6.1.
        let mut padded = String::new();
        super::push_md_code_span(&mut padded, "```");
        assert_eq!(padded, "```` ``` ````");

        // Regression: #[path] literals containing backticks (including leading/trailing/triple
        // backticks) must use CommonMark-safe code spans in readiness.md Fix/message lines.
        let path_backtick_case = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rs"),
                        text: Ok(
                            "#[path = \"missing`mod.rs\"]\nmod a;\n#[path = \"`edge```mod.rs`\"]\nmod b;\nfn main() {}\n"
                                .into(),
                        ),
                    },
                    SourceFile {
                        path: PathBuf::from("src/rt_path.rt"),
                        text: Ok(
                            "#![dialect(Rust)]\n#[path = \"`rt```mod.rs`\"]\nmod c;\n".into(),
                        ),
                    },
                ],
                build_bazel: None,
                package: "path_bt".into(),
            },
            Mode::Audit,
        );
        let md_path_bt = path_backtick_case.readiness_markdown();
        assert!(
            md_path_bt.contains(
                "- `src/main.rs:1:1` — ``#[path = \"missing`mod.rs\"]`` target ``missing`mod.rs`` was not found"
            ),
            "{md_path_bt}"
        );
        assert!(
            md_path_bt.contains(
                "  - Fix: Place ``missing`mod.rs`` under the crate source root or update ``#[path = \"missing`mod.rs\"]`` to point to an existing local module."
            ),
            "{md_path_bt}"
        );
        assert!(
            md_path_bt.contains(
                "  - Fix: Place ```` `edge```mod.rs` ```` under the crate source root or update ````#[path = \"`edge```mod.rs`\"]```` to point to an existing local module."
            ),
            "{md_path_bt}"
        );
        assert!(
            md_path_bt.contains(
                "- `src/rt_path.rt:2:1` — Explicit module path ````\"#[path = \\\"`rt```mod.rs`\\\"]\"```` requires manual migration"
            ),
            "{md_path_bt}"
        );
        assert!(
            !md_path_bt.contains("Place `missing`mod.rs`"),
            "must not emit unescaped single-backtick span around path with backticks: {md_path_bt}"
        );
    }

    #[test]
    fn bazel_multiline_closing_paren_newlines_and_single_line_errors_test() {
        let none: Vec<String> = Vec::new();
        // Multi-line deps with comments and `])` on the closing line, plus `crate_edition = "2021")`.
        let bazel_close_paren = r#"
program_test(
    name = "multi_close",
    deps = [
        # standard library
        "//library/std", # inline comment
    ])
rattle_library(
    name = "ed_close",
    deps = ["//library/core"],
    crate_edition = "2021")
errors_test(name = "single_line_err", deps = [":unknown_dep"], debug_assertions = False)
"#;
        let analyzed = super::analyze_build_bazel(Some(bazel_close_paren), false, &none);
        assert_eq!(analyzed.edition, "2021");
        assert!(
            !analyzed
                .findings
                .iter()
                .any(|(_, _, d, _, _, _)| *d == Disposition::Rejected),
            "{:?}",
            analyzed.findings
        );

        // Value starting on the next line after `deps =` and `crate_edition =`.
        let bazel_next_line = r#"
rattle_library(
    name = "next_line",
    deps =
        # comment before list
        [
            "//library/std",
        ],
    crate_edition =
        # comment before edition
        "2021",
)
"#;
        let analyzed2 = super::analyze_build_bazel(Some(bazel_next_line), false, &none);
        assert_eq!(analyzed2.edition, "2021");
        assert!(
            !analyzed2
                .findings
                .iter()
                .any(|(_, _, d, _, _, _)| *d == Disposition::Rejected),
            "{:?}",
            analyzed2.findings
        );

        // Closing `]` line of multi-line `deps` followed by another attribute must keep valid
        // `deps` and analyze the trailing attribute at its exact line & column.
        let trailing_dbg = concat!(
            "rattle_library(\n",
            "    name = \"f2\",\n",
            "    deps = [\n",
            "        \"//library/std\",\n",
            "    ], debug_assertions = False,\n",
            ")\n",
        );
        let analyzed3 = super::analyze_build_bazel(Some(trailing_dbg), false, &none);
        assert_eq!(analyzed3.findings.len(), 1, "{:?}", analyzed3.findings);
        assert_eq!(analyzed3.findings[0].0, 5);
        assert_eq!(analyzed3.findings[0].1, Some(8));
        assert_eq!(analyzed3.findings[0].2, Disposition::Rejected);
        assert_eq!(analyzed3.findings[0].3, "UR5003");
        assert!(
            analyzed3.findings[0].4.contains("debug_assertions"),
            "{}",
            analyzed3.findings[0].4
        );

        let trailing_ed = concat!(
            "rattle_library(\n",
            "    name = \"f3\",\n",
            "    deps = [\n",
            "        \"//library/std\",\n",
            "    ], crate_edition = \"2021\",\n",
            ")\n",
        );
        let analyzed4 = super::analyze_build_bazel(Some(trailing_ed), false, &none);
        assert_eq!(analyzed4.edition, "2021");
        assert_eq!(analyzed4.findings.len(), 1, "{:?}", analyzed4.findings);
        assert_eq!(analyzed4.findings[0].0, 5);
        assert_eq!(analyzed4.findings[0].1, Some(8));
        assert_eq!(analyzed4.findings[0].2, Disposition::Lowered);

        // Bazel list concatenations (`+ [":external_dep"]`, `+ select(...)`) after `]` must
        // never be silently truncated or ignored (single-line, multi-line, and next-line).
        for (label, bazel) in [
            (
                "single_line_concat",
                "rattle_library(\n    name = \"c1\",\n    deps = [\"//library/std\"] + [\":external_dep\"],\n)\n",
            ),
            (
                "multi_line_concat",
                "rattle_library(\n    name = \"c2\",\n    deps = [\n        \"//library/std\",\n    ] + [\":external_dep\"],\n)\n",
            ),
            (
                "next_line_select",
                "rattle_library(\n    name = \"c3\",\n    deps =\n        [\"//library/std\"] + select({\"//conditions:default\": [\":ext\"]}),\n)\n",
            ),
        ] {
            let res = super::analyze_build_bazel(Some(bazel), false, &none);
            assert!(
                res.findings.iter().any(|(_, _, d, code, msg, _)| {
                    *d == Disposition::Rejected
                        && *code == "UR5002"
                        && msg.contains("Bazel deps require manual")
                }),
                "{label}: expected Bazel deps rejection, got {:?}",
                res.findings
            );
        }

        // Combined: multi-line concat followed by another attribute on the same closing line
        // rejects BOTH the concatenated deps AND the trailing attribute.
        let concat_and_trailing = "rattle_library(\n    name = \"c4\",\n    deps = [\n        \"//library/std\",\n    ] + [\":external_dep\"], debug_assertions = False,\n)\n";
        let res_both = super::analyze_build_bazel(Some(concat_and_trailing), false, &none);
        assert!(
            res_both
                .findings
                .iter()
                .any(|(_, _, d, _, m, _)| *d == Disposition::Rejected && m.contains("Bazel deps"))
                && res_both.findings.iter().any(|(line, _, d, _, m, _)| {
                    *line == 5 && *d == Disposition::Rejected && m.contains("debug_assertions")
                }),
            "{:?}",
            res_both.findings
        );
    }

    #[test]
    fn parent_steps_require_emitted_intermediate_directories() {
        let root = std::path::Path::new("");
        let exists = |p: &std::path::Path| p == std::path::Path::new("existing");
        assert!(
            super::normalize_module_path(root, "absent/../ok.rs", false, exists)
                .unwrap_err()
                .contains("missing intermediate")
        );
        assert_eq!(
            super::normalize_module_path(root, "existing/../ok.rs", false, exists).unwrap(),
            root.join("ok.rs")
        );
    }

    #[test]
    fn module_paths_are_portable_and_confined() {
        let root = std::path::Path::new("");
        for raw in [
            "",
            "  ",
            "../outside.rs",
            "a/../../b.rs",
            r"..\outside.rs",
            "/etc/passwd",
            r"C:\foo.rs",
            r"\\server\share",
            "a\0.rs",
            "a\n.rs",
            "NUL.rs",
            "con .rs",
            "COM¹.rs",
            "COM².rs",
            "COM³.rs",
            "LPT¹.rs",
            "LPT².rs",
            "LPT³.rs",
            "com1/foo.rs",
            "lPt9.in",
            "dir./x.rs",
            "x.rs/",
            "x.rs/.",
        ] {
            assert!(
                super::normalize_local_path(root, raw, false).is_err(),
                "{raw:?}"
            );
        }
        assert!(super::normalize_local_path(root, "中文/表 格.in", false).is_ok());
    }

    #[test]
    fn complex_path_graphs_parent_traversal_windows_sep_unicode_spaces_and_inline_mods() {
        use super::{Input, SourceFile, migrate};
        use crate::convert::Mode;
        use std::path::PathBuf;

        // Valid complex #[path] graph: nested subdirs, ../ sibling inside crate root,
        // unicode + space paths, raw string #[path = r#"..."#], and inline mod with nested
        // block comments and raw strings.
        let ok = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rs"),
                        text: Ok(r##"
mod sub;
#[path = "子目录/模块 名称.rs"]
mod unicode_space;
mod inline_box {
    /* outer /* nested */ comment */
    pub const S: &str = r#"mod fake; #[path = "../escape.rs"]"#;
    #[path = r#"../shared/table.in"#]
    pub mod table;
}
fn main() {
    let _ = (sub::sibling::V, unicode_space::U, inline_box::S, inline_box::table::T);
}
"##
                        .into()),
                    },
                    SourceFile {
                        path: PathBuf::from("src/sub/mod.rs"),
                        text: Ok("#[path = \"../sibling.rs\"]\npub mod sibling;\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("src/sibling.rs"),
                        text: Ok("pub const V: u8 = 1;\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("src/子目录/模块 名称.rs"),
                        text: Ok("pub const U: u8 = 2;\n".into()),
                    },
                    SourceFile {
                        // rustc enters inline_box before following ../shared.
                        path: PathBuf::from("src/inline_box/marker.rs"),
                        text: Ok(String::new()),
                    },
                    SourceFile {
                        path: PathBuf::from("src/shared/table.in"),
                        text: Ok("pub const T: u8 = 3;\n".into()),
                    },
                ],
                build_bazel: None,
                package: "complex_paths".into(),
            },
            Mode::Strict,
        );
        assert!(ok.write, "{}", ok.report);

        // Escaping `../../outside.rs` and Windows backslash `sub\\a.rs` / `r"sub\a.rs"` must reject.
        let bad = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rs"),
                        text: Ok(
                            "mod sub;\n#[path = \"sub\\\\win.rs\"]\nmod win1;\n#[path = r\"sub\\win.rs\"]\nmod win2;\nfn main() {}\n"
                                .into(),
                        ),
                    },
                    SourceFile {
                        path: PathBuf::from("src/sub/mod.rs"),
                        text: Ok("#[path = \"../../outside.rs\"]\nmod esc;\n".into()),
                    },
                ],
                build_bazel: None,
                package: "bad_paths".into(),
            },
            Mode::Audit,
        );
        let rejected_msgs: Vec<&str> = bad
            .entries
            .iter()
            .filter(|e| e.label == "rejected")
            .map(|e| e.message.as_str())
            .collect();
        assert_eq!(rejected_msgs.len(), 3, "{rejected_msgs:?}");
        assert!(
            rejected_msgs
                .iter()
                .any(|m| m.contains("escapes the crate source root")),
            "{rejected_msgs:?}"
        );
        assert_eq!(
            rejected_msgs
                .iter()
                .filter(|m| m.contains("relative path inside the crate source root"))
                .count(),
            2,
            "{rejected_msgs:?}"
        );
    }

    #[test]
    fn display_paths_escape_all_bidirectional_zero_width_and_control_chars() {
        for cp in [
            0x202e, 0x200f, 0x2066, 0x200b, 0x200d, 0x2060, 0x061c, 0x000a,
        ] {
            let path = format!("x{}y", char::from_u32(cp).unwrap());
            let escaped = super::escape_display_path(&path);
            assert!(
                escaped.contains(&format!("\\u{{{cp:X}}}")),
                "{cp:X}: {escaped:?}"
            );
            assert!(!escaped.chars().any(|c| c as u32 == cp));
        }
    }

    #[test]
    fn ignored_files_are_structured_with_reasons() {
        let migration = super::migrate(
            super::Input {
                directory: true,
                files: vec![
                    super::SourceFile {
                        path: std::path::PathBuf::from("src/main.rt"),
                        text: Ok("#![dialect(Rust)]\nfn main() {}\n".into()),
                    },
                    super::SourceFile {
                        path: std::path::PathBuf::from("unused.rt"),
                        text: Ok("const X: u8 = 1;\n".into()),
                    },
                ],
                build_bazel: None,
                package: "ignored".into(),
            },
            crate::convert::Mode::Strict,
        );
        assert!(
            migration
                .ignored_files
                .iter()
                .any(|f| f.path == "unused.rt" && f.reason.contains("source root")),
            "{:?}",
            migration.ignored_files
        );
    }

    #[test]
    fn case_colliding_sources_are_rejected_with_location_and_fix() {
        use super::*;
        let collision = migrate(
            Input {
                directory: true,
                files: vec![
                    SourceFile {
                        path: PathBuf::from("src/main.rt"),
                        text: Ok("#![dialect(Rust)]\nfn main() {}\n".into()),
                    },
                    SourceFile {
                        path: PathBuf::from("src/Main.rt"),
                        text: Ok("#![dialect(Rust)]\npub fn helper() {}\n".into()),
                    },
                ],
                build_bazel: None,
                package: "case_collision".into(),
            },
            Mode::Strict,
        );
        assert!(!collision.write, "case collision must block strict output");
        let rejected: Vec<_> = collision
            .entries
            .iter()
            .filter(|e| e.label == "rejected")
            .collect();
        assert_eq!(rejected.len(), 2, "{}", collision.report);
        for entry in rejected {
            assert_eq!(entry.line, Some(1));
            assert_eq!(entry.col, Some(1));
            assert!(
                entry.message.contains("case-colliding sources"),
                "{}",
                entry.message
            );
            assert!(
                entry
                    .suggestion
                    .as_deref()
                    .is_some_and(|s| s.contains("Rename or remove")),
                "{:?}",
                entry.suggestion
            );
        }
    }
}
