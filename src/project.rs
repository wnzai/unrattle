//! Project-level conversion: turns a set of input files into a Cargo project
//! and a MIGRATION.md report. Paths are relative to the input; the caller does
//! all reading and writing, so the CLI and the WebAssembly build share this code.

use crate::convert::{self, Conversion, DirStep, Disposition, Mode, ModuleRef};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// One input file, relative to the input directory (or the file name for a
/// single-file input). `text` is `Err` with a reason when it could not be read
/// as UTF-8.
pub struct SourceFile {
    pub path: PathBuf,
    pub text: Result<String, String>,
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
    pub line: Option<usize>,
    pub col: Option<usize>,
    pub snippet: Option<String>,
    pub label: &'static str,
    pub message: String,
}

impl Entry {
    fn simple(
        file: impl Into<String>,
        line: Option<usize>,
        label: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            col: None,
            snippet: None,
            label,
            message: message.into(),
        }
    }
}

/// Blocker diagnostics grouped by file path: `(line, message)`.
pub type FileBlockers = BTreeMap<String, Vec<(Option<usize>, String)>>;

/// Review/lowered diagnostics grouped by file path: `(line, label, message)`.
pub type FileReviews = BTreeMap<String, Vec<(Option<usize>, &'static str, String)>>;

/// Aggregated migration readiness metrics and file-grouped findings, shared by
/// the CLI (`convert`, `convert --json`) and the browser/WASM Playground.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    pub ready_to_compile: bool,
    pub convertible_files: usize,
    pub blocked_files: usize,
    pub total_source_files: usize,
    pub proof_files: usize,
    pub project_issues: usize,
    pub convertible_pct: u8,
    pub review_items: usize,
    pub blocker_items: usize,
    pub blockers_by_file: FileBlockers,
    pub reviews_by_file: FileReviews,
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

impl Migration {
    /// Computes readiness percentage, review item counts, and findings grouped
    /// by `file:line` for CLI summaries, JSON output, and the Playground UI.
    pub fn readiness(&self) -> Readiness {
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

        let mut blockers_by_file: FileBlockers = BTreeMap::new();
        let mut reviews_by_file: FileReviews = BTreeMap::new();
        let mut review_items = 0;
        let mut blocker_items = 0;

        for entry in &self.entries {
            if entry.label == "rejected" {
                blocker_items += 1;
                blockers_by_file
                    .entry(entry.file.clone())
                    .or_default()
                    .push((entry.line, entry.message.clone()));
            } else if matches!(entry.label, "lowered" | "retained") {
                review_items += 1;
                reviews_by_file
                    .entry(entry.file.clone())
                    .or_default()
                    .push((entry.line, entry.label, entry.message.clone()));
            }
        }

        Readiness {
            ready_to_compile,
            convertible_files,
            blocked_files,
            total_source_files,
            proof_files,
            project_issues,
            convertible_pct,
            review_items,
            blocker_items,
            blockers_by_file,
            reviews_by_file,
        }
    }

    /// Renders a structured Markdown readiness report from an already-computed
    /// `Readiness`, avoiding redundant grouping work in CLI/WASM serializers.
    pub fn readiness_markdown_from(r: &Readiness) -> String {
        use std::fmt::Write;
        let status = if r.ready_to_compile {
            "Ready to compile"
        } else {
            "Blocked — manual migration required"
        };
        let mut md = String::with_capacity(256 + (r.blocker_items + r.review_items) * 64);
        md.push_str("# UnRattle Migration Readiness\n\n");
        let _ = writeln!(md, "- **Status:** {status}");
        let _ = writeln!(
            md,
            "- **Directly convertible:** {}/{} source file(s) ({}%)",
            r.convertible_files, r.total_source_files, r.convertible_pct
        );
        let _ = writeln!(
            md,
            "- **Items to confirm (lowered/retained):** {}",
            r.review_items
        );
        let _ = writeln!(md, "- **Blockers:** {}", r.blocker_items);
        if r.proof_files > 0 {
            let _ = writeln!(md, "- **AnTT proof files:** {}", r.proof_files);
        }
        if r.project_issues > 0 {
            let _ = writeln!(md, "- **Project issues:** {}", r.project_issues);
        }

        if !r.blockers_by_file.is_empty() {
            md.push_str("\n## Blockers (grouped by file:line)\n");
            for (file, items) in &r.blockers_by_file {
                let _ = writeln!(md, "\n### `{file}`");
                for (line, msg) in items {
                    match line {
                        Some(n) => {
                            let _ = writeln!(md, "- `{file}:{n}` — {msg}");
                        }
                        None => {
                            let _ = writeln!(md, "- `{file}` — {msg}");
                        }
                    }
                }
            }
        }

        if !r.reviews_by_file.is_empty() {
            md.push_str("\n## Automated rewrites & review items\n");
            for (file, items) in &r.reviews_by_file {
                let _ = writeln!(md, "\n### `{file}`");
                for (line, label, msg) in items {
                    match line {
                        Some(n) => {
                            let _ = writeln!(md, "- `{file}:{n}` (`{label}`) — {msg}");
                        }
                        None => {
                            let _ = writeln!(md, "- `{file}` (`{label}`) — {msg}");
                        }
                    }
                }
            }
        }

        md.push_str("\n> Generated Rust carries none of Rattle's formal proofs. Verify with `cargo check` and `cargo test`.\n");
        md
    }

    /// Renders a structured Markdown readiness report with blockers and review
    /// items grouped by `file:line`, suitable for PR descriptions or issues.
    pub fn readiness_markdown(&self) -> String {
        Self::readiness_markdown_from(&self.readiness())
    }
}

pub fn extension(path: &Path) -> Option<&str> {
    path.extension().and_then(OsStr::to_str)
}

/// Report paths use `/` on every platform so MIGRATION.md is identical across hosts.
pub fn slash(path: &Path) -> String {
    let text = path.display().to_string();
    if std::path::MAIN_SEPARATOR == '\\' {
        text.replace('\\', "/")
    } else {
        text
    }
}

/// A valid Cargo package name, or the generic fallback.
pub fn package_name(name: Option<&str>) -> String {
    match name {
        Some(name)
            if name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && !matches!(
                    name,
                    "std" | "core" | "alloc" | "test" | "proc_macro" | "proc-macro" | "build"
                ) =>
        {
            name.to_owned()
        }
        _ => "migrated-rattle".to_owned(),
    }
}

fn has_root(sources: &BTreeMap<PathBuf, usize>, dir: &Path) -> bool {
    ["main.rt", "main.rs", "lib.rt", "lib.rs"]
        .iter()
        .any(|name| sources.contains_key(&dir.join(name)))
}

fn source_layout<'a>(
    input: &'a Path,
    nested_src: &'a Path,
    sources: &BTreeMap<PathBuf, usize>,
    files: &[PathBuf],
) -> (&'a Path, Option<PathBuf>) {
    if has_root(sources, nested_src) {
        return (nested_src, None);
    }
    if has_root(sources, input) {
        return (input, None);
    }
    for base in [nested_src, input] {
        let mut candidates = files.iter().filter(|file| {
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
fn nested_crates(input: &Path, base: &Path, files: &[PathBuf]) -> BTreeMap<String, PathBuf> {
    let mut crates = BTreeMap::new();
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
            crates.insert(name.replace('-', "_"), relative);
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
    if raw.is_empty() || raw.chars().any(char::is_control) {
        return Err("path must be a non-empty relative path without control characters");
    }
    if raw.starts_with('/') || raw.contains('\\') || raw.contains(':') {
        return Err("path must be a relative path inside the crate source root");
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
                if parts.pop().is_none() {
                    return Err("path escapes the crate source root");
                }
            }
            other => {
                if other.starts_with('.') || other == "target" {
                    return Err("path cannot reference hidden or target paths");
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
    let root = Path::new("");
    let nested_src = PathBuf::from("src");
    let paths: Vec<PathBuf> = files.iter().map(|(p, _)| p.clone()).collect();
    let all: BTreeMap<PathBuf, usize> = paths.iter().map(|p| (p.clone(), 0)).collect();
    let (base, custom_root) = source_layout(root, &nested_src, &all, &paths);
    let existing: BTreeSet<PathBuf> = paths.iter().cloned().collect();
    let mut discovered = BTreeSet::new();
    for (path, text) in files {
        if extension(path) == Some("rt") || extension(path) == Some("antt") {
            continue;
        }
        let Ok(relative) = path.strip_prefix(base) else {
            continue;
        };
        let custom = custom_root.as_ref() == Some(path);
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
                            let full = base.join(norm);
                            if !existing.contains(&full) {
                                discovered.insert(full);
                            }
                        }
                    }
                    ModuleRef::ConditionalPaths {
                        steps, raw_paths, ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true) {
                            for (_, raw_path) in raw_paths {
                                if let Ok(norm) = normalize_local_path(&dir, raw_path, false) {
                                    let full = base.join(norm);
                                    if !existing.contains(&full) {
                                        discovered.insert(full);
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
    discovered.into_iter().collect()
}

struct PendingFile {
    display: PathBuf,
    relative: PathBuf,
    target: PathBuf,
    crate_root: bool,
    custom: bool,
    is_rt: bool,
    converted: Conversion,
}

pub fn migrate(input: Input, mode: Mode) -> Migration {
    migrate_inner(input, mode, 0)
}

fn migrate_inner(input: Input, mode: Mode, depth: usize) -> Migration {
    let root = Path::new("");
    let kind_is_dir = input.directory;
    let mut texts: BTreeMap<PathBuf, Result<String, String>> = BTreeMap::new();
    let mut nested_bazels: BTreeMap<PathBuf, Result<String, String>> = BTreeMap::new();
    let mut files = Vec::new();
    for file in input.files {
        if kind_is_dir
            && file.path.file_name() == Some(OsStr::new("BUILD.bazel"))
            && let Some(parent) = file.path.parent()
            && !parent.as_os_str().is_empty()
        {
            nested_bazels.insert(parent.to_path_buf(), file.text);
            continue;
        }
        files.push(file.path.clone());
        texts.insert(file.path, file.text);
    }
    let all: BTreeMap<PathBuf, usize> = files.iter().map(|file| (file.clone(), 0)).collect();
    let nested_src = PathBuf::from("src");
    let (base, custom_root) = if kind_is_dir {
        source_layout(root, &nested_src, &all, &files)
    } else {
        (root, None)
    };
    files.sort();

    let mut destinations: BTreeMap<PathBuf, usize> = BTreeMap::new();
    let mut rs_relatives: BTreeSet<PathBuf> = BTreeSet::new();
    let mut has_rt_source = false;
    if kind_is_dir {
        for file in &files {
            if matches!(extension(file), Some("rt" | "rs"))
                && let Ok(relative) = file.strip_prefix(base)
            {
                if extension(file) == Some("rt") {
                    has_rt_source = true;
                } else {
                    rs_relatives.insert(relative.to_path_buf());
                }
                *destinations
                    .entry(relative.with_extension("rs"))
                    .or_insert(0) += 1;
            }
        }
    }
    let crates = if kind_is_dir {
        nested_crates(root, base, &files)
    } else {
        BTreeMap::new()
    };
    let package = input.package;
    let eligible_nested: BTreeMap<String, PathBuf> = if kind_is_dir && depth == 0 {
        crates
            .iter()
            .filter(|(name, sub_root)| {
                is_direct_nested_crate(sub_root)
                    && package_name(Some(name.as_str())) == **name
                    && **name != package
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    } else {
        BTreeMap::new()
    };
    let mut nested_inputs: BTreeMap<String, Vec<SourceFile>> = BTreeMap::new();
    for (name, sub_root) in &eligible_nested {
        let mut sub_files = Vec::new();
        for file in &files {
            if let Ok(rel) = file.strip_prefix(sub_root)
                && let Some(text) = texts.get(file)
            {
                sub_files.push(SourceFile {
                    path: rel.to_path_buf(),
                    text: text.clone(),
                });
            }
        }
        nested_inputs.insert(name.clone(), sub_files);
    }

    let mut located = Vec::new();
    let mut output = Vec::new();
    let mut project_extra_files = Vec::new();
    let mut project_issues = 0;
    let mut entries = String::new();
    let mut manifest = MANIFEST.replace("migrated-rattle", &package);
    let mut migrated = 0;
    let mut blocked = 0;
    let mut proof_files = 0;
    let mut saw_source = false;
    let mut pending: Vec<PendingFile> = Vec::new();
    let mut extra_files: BTreeMap<PathBuf, (PathBuf, Result<String, String>)> = BTreeMap::new();
    let mut definitions = BTreeSet::new();
    let mut has_send_bound = false;
    let mut referenced_nested: BTreeSet<String> = BTreeSet::new();
    // In a Rattle crate directory, `#![dialect(Rust)]` on the crate root `.rt`
    // applies to submodule `.rt` files in the same crate.
    let root_has_rust_dialect = kind_is_dir
        && [base.join("main.rt"), base.join("lib.rt")]
            .into_iter()
            .chain(custom_root.clone())
            .any(|root_file| {
                extension(&root_file) == Some("rt")
                    && texts
                        .get(&root_file)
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
        source: Result<String, String>,
    }
    let mut jobs: Vec<SourceJob> = Vec::new();
    for file in files {
        let display = if kind_is_dir {
            file.as_path()
        } else {
            Path::new(file.file_name().unwrap_or(file.as_os_str()))
        };
        if extension(&file) == Some("antt") {
            proof_files += 1;
            let msg = "AnTT proof/specification file requires manual migration; keep it as a specification reference, run --audit to inspect all blockers, and migrate proof obligations manually.";
            located.push(Entry::simple(slash(display), Some(1), "rejected", msg));
            entries.push_str(&format!("    {}:1: {msg} [rejected]\n", slash(display)));
            continue;
        }
        let Ok(relative) = file.strip_prefix(base) else {
            if !eligible_nested
                .values()
                .any(|sub_root| file.starts_with(sub_root))
            {
                entries.push_str(&format!(
                    "    {}: outside the selected source root. [excluded]\n",
                    slash(display)
                ));
            }
            continue;
        };
        let is_rt = extension(&file) == Some("rt");
        let is_rs = extension(&file) == Some("rs");
        if kind_is_dir && !is_rt && !is_rs {
            let source = texts.remove(&file).expect("every listed file has a text");
            extra_files.insert(relative.to_path_buf(), (display.to_owned(), source));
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
        let source = texts.remove(&file).expect("every listed file has a text");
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

    let run_job = |job: SourceJob| -> (PendingFile, Vec<String>) {
        let mut converted = match &job.source {
            Ok(source) => convert::convert_with_dialect(
                source,
                job.is_rt,
                job.entry,
                mode,
                job.inherited_dialect,
            ),
            Err(error) => Conversion {
                traits: Default::default(),
                rust: String::new(),
                main: false,
                findings: vec![convert::Finding::simple(
                    1,
                    Disposition::Rejected,
                    format!("Cannot read source as UTF-8: {error}."),
                )],
                modules: Vec::new(),
                module_refs: Vec::new(),
            },
        };
        let mut local_nested = Vec::new();
        if let Ok(source) = &job.source {
            for (name, root) in &crates {
                let local = converted.module_refs.iter().any(|mref| match mref {
                    ModuleRef::Standard { display_path, .. }
                    | ModuleRef::ExplicitPath { display_path, .. }
                    | ModuleRef::ConditionalPaths { display_path, .. } => {
                        display_path.first().map(String::as_str) == Some(name.as_str())
                    }
                    ModuleRef::InlinePathDir { .. } => false,
                });
                if !local && let Some(line) = convert::path_root_line(source, name) {
                    if eligible_nested.contains_key(name) {
                        local_nested.push(name.clone());
                    } else {
                        converted.findings.push(convert::Finding::simple(
                            line,
                            Disposition::Rejected,
                            format!(
                                "uses crate `{name}` from {}/, a separate crate UnRattle does not convert as a dependency; convert it on its own and add it to Cargo.toml as a path dependency.",
                                slash(root)
                            ),
                        ));
                    }
                }
            }
        }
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
                converted,
            },
            local_nested,
        )
    };

    #[cfg(not(target_arch = "wasm32"))]
    let job_results: Vec<(PendingFile, Vec<String>)> = {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(jobs.len() / 8)
            .min(8);
        if jobs.len() >= 16 && workers > 1 {
            let chunk_size = jobs.len().div_ceil(workers);
            let mut chunks: Vec<Vec<SourceJob>> = Vec::with_capacity(workers);
            let mut iter = jobs.into_iter();
            loop {
                let batch: Vec<SourceJob> = iter.by_ref().take(chunk_size).collect();
                if batch.is_empty() {
                    break;
                }
                chunks.push(batch);
            }
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunks
                    .into_iter()
                    .map(|batch| {
                        let f = &run_job;
                        scope.spawn(move || batch.into_iter().map(f).collect::<Vec<_>>())
                    })
                    .collect();
                let mut combined = Vec::new();
                for handle in handles {
                    combined.extend(handle.join().expect("converter worker thread panicked"));
                }
                combined
            })
        } else {
            jobs.into_iter().map(run_job).collect()
        }
    };
    #[cfg(target_arch = "wasm32")]
    let job_results: Vec<(PendingFile, Vec<String>)> = jobs.into_iter().map(run_job).collect();

    for (mut item, local_nested) in job_results {
        referenced_nested.extend(local_nested);
        definitions.extend(item.converted.traits.definitions.drain(..));
        has_send_bound |= item.converted.traits.send_bound;
        pending.push(item);
    }

    // Discover files loaded via `#[path = "..."]` / `#[cfg_attr(..., path = "...")]`
    // (including non-.rs module files like `parts/table.in`) independent of file order.
    let mut path_loaded: BTreeSet<PathBuf> = BTreeSet::new();
    if kind_is_dir {
        let mut changed = true;
        while changed {
            changed = false;
            let mut newly_referenced = Vec::new();
            for item in &pending {
                if item.is_rt {
                    continue;
                }
                let file_dir = item.relative.parent().unwrap_or(Path::new(""));
                let submod_dir = module_dir(
                    &item.relative,
                    item.crate_root,
                    path_loaded.contains(&item.relative),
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
                                for (_, raw_path) in raw_paths {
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
                if let Some((display, source)) = extra_files.remove(&norm) {
                    rs_relatives.insert(norm.clone());
                    *destinations.entry(norm.clone()).or_insert(0) += 1;
                    path_loaded.insert(norm.clone());
                    let mut converted = match &source {
                        Ok(source) => {
                            convert::convert_with_dialect(source, false, false, mode, false)
                        }
                        Err(error) => Conversion {
                            traits: Default::default(),
                            rust: String::new(),
                            main: false,
                            findings: vec![convert::Finding::simple(
                                1,
                                Disposition::Rejected,
                                format!("Cannot read source as UTF-8: {error}."),
                            )],
                            modules: Vec::new(),
                            module_refs: Vec::new(),
                        },
                    };
                    if let Ok(source) = &source {
                        for (name, root) in &crates {
                            let local = converted.module_refs.iter().any(|mref| match mref {
                                ModuleRef::Standard { display_path, .. }
                                | ModuleRef::ExplicitPath { display_path, .. }
                                | ModuleRef::ConditionalPaths { display_path, .. } => {
                                    display_path.first().map(String::as_str) == Some(name.as_str())
                                }
                                ModuleRef::InlinePathDir { .. } => false,
                            });
                            if !local && let Some(line) = convert::path_root_line(source, name) {
                                if eligible_nested.contains_key(name) {
                                    referenced_nested.insert(name.clone());
                                } else {
                                    converted.findings.push(convert::Finding::simple(
                                        line,
                                        Disposition::Rejected,
                                        format!(
                                            "uses crate `{name}` from {}/, a separate crate UnRattle does not convert as a dependency; convert it on its own and add it to Cargo.toml as a path dependency.",
                                            slash(root)
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                    definitions.extend(converted.traits.definitions.drain(..));
                    has_send_bound |= converted.traits.send_bound;
                    pending.push(PendingFile {
                        display,
                        relative: norm.clone(),
                        target: norm,
                        crate_root: false,
                        custom: false,
                        is_rt: false,
                        converted,
                    });
                    changed = true;
                } else if rs_relatives.contains(&norm) && path_loaded.insert(norm) {
                    changed = true;
                }
            }
        }
        for (_, (display, _)) in extra_files {
            entries.push_str(&format!(
                "    {}: not referenced as a Rust module. [excluded]\n",
                slash(&display)
            ));
        }
        pending.sort_by(|a, b| a.display.cmp(&b.display));
    }

    // Track which generated source targets themselves declare out-of-line modules,
    // so non-ASCII `mod` lowering only emits `#[path = "..."]` when submodule lookup
    // semantics stay identical.
    let targets_with_submods: BTreeSet<PathBuf> = pending
        .iter()
        .filter(|item| {
            item.converted.module_refs.iter().any(|mref| {
                matches!(
                    mref,
                    ModuleRef::Standard { .. }
                        | ModuleRef::ExplicitPath { .. }
                        | ModuleRef::ConditionalPaths { .. }
                )
            })
        })
        .map(|item| item.target.clone())
        .collect();

    // Detect circular module dependencies across `mod` / `#[path]` / `#[cfg_attr(..., path = ...)]`
    // edges using deterministic 3-color DFS (white=0, gray=1, black=2) so diamond DAGs stay allowed
    // while true cycles (including self-loops) are rejected on the offending back-edge line.
    let mut cycle_errors: BTreeMap<PathBuf, Vec<(usize, String)>> = BTreeMap::new();
    if kind_is_dir {
        let mut adj: BTreeMap<PathBuf, Vec<(PathBuf, usize)>> = BTreeMap::new();
        let mut target_display: BTreeMap<PathBuf, String> = BTreeMap::new();
        let mut roots: Vec<PathBuf> = Vec::new();
        for item in &pending {
            target_display
                .entry(item.target.clone())
                .or_insert_with(|| slash(&item.display));
            if item.crate_root {
                roots.push(item.target.clone());
            }
            let file_dir = item.relative.parent().unwrap_or(Path::new(""));
            let submod_dir = module_dir(
                &item.relative,
                item.crate_root,
                path_loaded.contains(&item.relative),
            );
            let edges = adj.entry(item.target.clone()).or_default();
            for mref in &item.converted.module_refs {
                match mref {
                    ModuleRef::Standard {
                        line, steps, name, ..
                    } => {
                        let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, false) else {
                            continue;
                        };
                        let module = dir.join(name);
                        let file_mod = module.with_extension("rs");
                        let dir_mod = module.join("mod.rs");
                        let has_file_mod = destinations.contains_key(&file_mod);
                        let has_dir_mod = destinations.contains_key(&dir_mod);
                        if has_file_mod && !has_dir_mod {
                            edges.push((file_mod, *line));
                        } else if !has_file_mod && has_dir_mod {
                            edges.push((dir_mod, *line));
                        }
                    }
                    ModuleRef::ExplicitPath {
                        attr_line,
                        steps,
                        raw_path,
                        ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true)
                            && let Ok(norm) = normalize_local_path(&dir, raw_path, false)
                            && rs_relatives.contains(&norm)
                        {
                            edges.push((norm, *attr_line));
                        }
                    }
                    ModuleRef::ConditionalPaths {
                        steps, raw_paths, ..
                    } => {
                        if let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, steps, true) {
                            for (attr_line, raw_path) in raw_paths {
                                if let Ok(norm) = normalize_local_path(&dir, raw_path, false)
                                    && rs_relatives.contains(&norm)
                                {
                                    edges.push((norm, *attr_line));
                                }
                            }
                        }
                    }
                    ModuleRef::InlinePathDir { .. } => {}
                }
            }
        }
        let mut color: BTreeMap<PathBuf, u8> = BTreeMap::new();
        let mut stack: Vec<PathBuf> = Vec::new();
        #[allow(clippy::too_many_arguments)]
        fn dfs_cycles(
            node: &PathBuf,
            adj: &BTreeMap<PathBuf, Vec<(PathBuf, usize)>>,
            target_display: &BTreeMap<PathBuf, String>,
            color: &mut BTreeMap<PathBuf, u8>,
            stack: &mut Vec<PathBuf>,
            cycle_errors: &mut BTreeMap<PathBuf, Vec<(usize, String)>>,
        ) {
            color.insert(node.clone(), 1);
            stack.push(node.clone());
            if let Some(neighbors) = adj.get(node) {
                for (next, line) in neighbors {
                    match color.get(next).copied().unwrap_or(0) {
                        0 => dfs_cycles(next, adj, target_display, color, stack, cycle_errors),
                        1 => {
                            let start = stack.iter().position(|p| p == next).unwrap_or(0);
                            let cycle: String = stack[start..]
                                .iter()
                                .chain(std::iter::once(next))
                                .map(|p| target_display.get(p).cloned().unwrap_or_else(|| slash(p)))
                                .collect::<Vec<_>>()
                                .join(" -> ");
                            let msg = format!(
                                "circular module dependency detected ({cycle}); Rust forbids cyclic `mod` / `#[path]` graphs."
                            );
                            let list = cycle_errors.entry(node.clone()).or_default();
                            if !list.iter().any(|(l, m)| *l == *line && m == &msg) {
                                list.push((*line, msg));
                            }
                        }
                        _ => {}
                    }
                }
            }
            stack.pop();
            color.insert(node.clone(), 2);
        }
        for root_node in roots {
            if color.get(&root_node).copied().unwrap_or(0) == 0 {
                dfs_cycles(
                    &root_node,
                    &adj,
                    &target_display,
                    &mut color,
                    &mut stack,
                    &mut cycle_errors,
                );
            }
        }
        for node in adj.keys() {
            if color.get(node).copied().unwrap_or(0) == 0 {
                dfs_cycles(
                    node,
                    &adj,
                    &target_display,
                    &mut color,
                    &mut stack,
                    &mut cycle_errors,
                );
            }
        }
    }

    // Resolve modules, dyn Trait async methods, and async Send checks after all
    // files have been visited, independent of filename order.
    for item in pending {
        let PendingFile {
            display,
            relative,
            target,
            crate_root,
            custom,
            mut converted,
            ..
        } = item;
        if let Some(cycles) = cycle_errors.remove(&target) {
            for (line, message) in cycles {
                converted.findings.push(convert::Finding::simple(
                    line,
                    Disposition::Rejected,
                    message,
                ));
            }
        }
        let display = display.as_path();
        let file_dir = relative.parent().unwrap_or(Path::new(""));
        let submod_dir = module_dir(&relative, crate_root, path_loaded.contains(&relative));
        let module_refs = std::mem::take(&mut converted.module_refs);
        let mut non_ascii_mod_paths: Vec<(Vec<String>, String)> = Vec::new();
        for mref in module_refs {
            match mref {
                ModuleRef::Standard {
                    line,
                    steps,
                    name,
                    display_path,
                } => {
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, false) else {
                        continue;
                    };
                    let module = dir.join(&name);
                    let file_mod = module.with_extension("rs");
                    let dir_mod = module.join("mod.rs");
                    let has_file_mod = kind_is_dir && destinations.contains_key(&file_mod);
                    let has_dir_mod = kind_is_dir && destinations.contains_key(&dir_mod);
                    let found = has_file_mod || has_dir_mod;
                    if !found {
                        let shown = display_path.join("::");
                        let message = if kind_is_dir {
                            format!(
                                "mod {shown}; has no source file; expected {} or {} (.rt or .rs) under the source root.",
                                slash(&module.with_extension("rt")),
                                slash(&module.join("mod.rt"))
                            )
                        } else {
                            format!(
                                "mod {shown}; refers to another file; convert the crate directory instead of this single file."
                            )
                        };
                        converted.findings.push(convert::Finding::simple(
                            line,
                            Disposition::Rejected,
                            message,
                        ));
                    } else if has_file_mod && has_dir_mod {
                        let shown = display_path.join("::");
                        converted.findings.push(convert::Finding::simple(
                            line,
                            Disposition::Rejected,
                            format!(
                                "mod {shown}; is ambiguous because both {} and {} exist under the source root (rustc E0761).",
                                slash(&file_mod),
                                slash(&dir_mod)
                            ),
                        ));
                    } else if !name.is_ascii() {
                        let shown = display_path.join("::");
                        if has_file_mod && targets_with_submods.contains(&file_mod) {
                            converted.findings.push(convert::Finding::simple(
                                line,
                                Disposition::Rejected,
                                format!(
                                    "mod {shown}; has a non-ASCII name and out-of-line submodules; Rust (E0754) forbids loading non-ASCII module files without #[path], and #[path] changes submodule lookup. Move {} to {} or rename the module to ASCII.",
                                    slash(&file_mod),
                                    slash(&dir_mod)
                                ),
                            ));
                        } else {
                            let chosen = if has_file_mod { file_mod } else { dir_mod };
                            let explicit_base =
                                resolve_dir_steps(file_dir, &submod_dir, &steps, true)
                                    .unwrap_or_else(|_| file_dir.to_path_buf());
                            let rel_str = chosen
                                .strip_prefix(&explicit_base)
                                .ok()
                                .map(slash)
                                .filter(|s| !s.is_empty() && !s.chars().any(char::is_control));
                            if let Some(rel_path) = rel_str {
                                non_ascii_mod_paths.push((display_path, rel_path.clone()));
                                converted.findings.push(convert::Finding::simple(
                                    line,
                                    Disposition::Lowered,
                                    format!(
                                        "Added #[path = \"{rel_path}\"] on non-ASCII `mod {shown};` so rustc can load the module file (E0754)."
                                    ),
                                ));
                            } else {
                                converted.findings.push(convert::Finding::simple(
                                    line,
                                    Disposition::Rejected,
                                    format!(
                                        "mod {shown}; has a non-ASCII name that rustc rejects without #[path] (E0754); rename the module to ASCII or specify #[path]."
                                    ),
                                ));
                            }
                        }
                    }
                }
                ModuleRef::ExplicitPath {
                    line,
                    attr_line,
                    steps,
                    raw_path,
                    display_path,
                    ..
                } => {
                    if !kind_is_dir {
                        let shown = display_path.join("::");
                        converted.findings.push(convert::Finding::simple(
                            line,
                            Disposition::Rejected,
                            format!(
                                "mod {shown}; with #[path = {raw_path:?}] refers to another file; convert the crate directory instead of this single file."
                            ),
                        ));
                        continue;
                    }
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, true) else {
                        continue;
                    };
                    match normalize_local_path(&dir, &raw_path, false) {
                        Err(reason) => {
                            converted.findings.push(convert::Finding::simple(
                                attr_line,
                                Disposition::Rejected,
                                format!("Unsupported #[path = {raw_path:?}]: {reason}."),
                            ));
                        }
                        Ok(norm) => {
                            if !rs_relatives.contains(&norm) {
                                converted.findings.push(convert::Finding::simple(
                                    attr_line,
                                    Disposition::Rejected,
                                    format!(
                                        "#[path = {raw_path:?}] target {} was not found as a .rs or local module file under the source root.",
                                        slash(&norm)
                                    ),
                                ));
                            }
                        }
                    }
                }
                ModuleRef::ConditionalPaths {
                    line,
                    steps,
                    raw_paths,
                    name,
                    display_path,
                    cfg_gated,
                } => {
                    if !kind_is_dir {
                        let shown = display_path.join("::");
                        converted.findings.push(convert::Finding::simple(
                            line,
                            Disposition::Rejected,
                            format!(
                                "mod {shown}; refers to another file; convert the crate directory instead of this single file."
                            ),
                        ));
                        continue;
                    }
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, true) else {
                        continue;
                    };
                    let mut any_found = false;
                    let mut any_invalid = false;
                    for (attr_line, raw_path) in &raw_paths {
                        match normalize_local_path(&dir, raw_path, false) {
                            Err(reason) => {
                                any_invalid = true;
                                converted.findings.push(convert::Finding::simple(
                                    *attr_line,
                                    Disposition::Rejected,
                                    format!("Unsupported #[path = {raw_path:?}]: {reason}."),
                                ));
                            }
                            Ok(norm) => {
                                if rs_relatives.contains(&norm) {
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
                                .any(|candidate| destinations.contains_key(candidate))
                        });
                        if !fallback_found {
                            let shown = display_path.join("::");
                            converted.findings.push(convert::Finding::simple(
                                line,
                                Disposition::Rejected,
                                format!(
                                    "mod {shown}; has no matching local module file for any conditional #[path] target under the source root."
                                ),
                            ));
                        }
                    }
                }
                ModuleRef::InlinePathDir {
                    line,
                    steps,
                    raw_path,
                } => {
                    let Ok(dir) = resolve_dir_steps(file_dir, &submod_dir, &steps, true) else {
                        continue;
                    };
                    if let Err(reason) = normalize_local_path(&dir, &raw_path, true) {
                        converted.findings.push(convert::Finding::simple(
                            line,
                            Disposition::Rejected,
                            format!("Unsupported #[path = {raw_path:?}]: {reason}."),
                        ));
                    }
                }
            }
        }
        for (line, name) in converted.traits.objects {
            if definitions.contains(&name) {
                converted.findings.push(convert::Finding::simple(
                    line,
                    Disposition::Rejected,
                    format!("dyn {name} is not dyn-compatible because trait {name} declares an async fn. Return Pin<Box<dyn Future<Output = T> + '_>> or use async-trait."),
                ));
            }
        }
        if has_send_bound {
            for issue in converted.traits.async_send_issues {
                converted.findings.push(convert::Finding::simple(
                    issue.await_line,
                    Disposition::Rejected,
                    format!(
                        "Rust's async Send check treats `mut {}` (holding non-Send `{}`) as live across `.await` because it is reassigned on line {}, unlike Rattle's precise liveness; shadow it with a fresh `let` binding or move it into an inner block before `.await`.",
                        issue.name, issue.non_send_type, issue.assign_line
                    ),
                ));
            }
        }
        if !non_ascii_mod_paths.is_empty()
            && !converted.rust.is_empty()
            && !converted
                .findings
                .iter()
                .any(|f| f.disposition == Disposition::Rejected)
        {
            match convert::insert_mod_path_attrs(&converted.rust, &non_ascii_mod_paths) {
                Ok(updated) => converted.rust = updated,
                Err(error) => {
                    converted.findings.push(convert::Finding::simple(
                        1,
                        Disposition::Rejected,
                        format!(
                            "Generated Rust did not parse after inserting #[path] on non-ASCII module: {error}."
                        ),
                    ));
                }
            }
        }
        converted.findings.sort_by_key(|item| item.line);
        let mut failed = false;
        let display_slash = slash(display);
        for finding in converted.findings {
            entries.push_str(&format!(
                "    {}:{}: {} [{}]\n",
                display_slash,
                finding.line,
                finding.message,
                finding.disposition.label()
            ));
            failed |= finding.disposition == Disposition::Rejected;
            located.push(Entry {
                file: display_slash.clone(),
                line: Some(finding.line),
                col: finding.col,
                snippet: finding.snippet,
                label: finding.disposition.label(),
                message: finding.message,
            });
        }
        if destinations.get(&target).is_some_and(|count| *count > 1) {
            let target_slash = slash(&target);
            located.push(Entry::simple(
                display_slash.clone(),
                Some(1),
                "rejected",
                format!("multiple sources map to src/{target_slash}."),
            ));
            entries.push_str(&format!(
                "    {display_slash}:1: multiple sources map to src/{target_slash}. [rejected]\n",
            ));
            failed = true;
        }
        let binary = target == Path::new("main.rs") || (custom && converted.main);
        if !failed && (binary || custom || target == Path::new("lib.rs")) {
            if let Some(section) = cargo_target(&target, binary) {
                manifest.push_str(&section.replace("PACKAGE", &package));
            } else {
                let msg = "Cargo target path needs UTF-8 without control characters.";
                located.push(Entry::simple(
                    display_slash.clone(),
                    Some(1),
                    "rejected",
                    msg,
                ));
                entries.push_str(&format!("    {display_slash}:1: {msg} [rejected]\n"));
                failed = true;
            }
        }
        if failed {
            blocked += 1;
        } else {
            migrated += 1;
            entries.push_str(&format!("    {display_slash} -> src/{}\n", slash(&target)));
            output.push((target, converted.rust));
        }
    }
    if !saw_source {
        project_issues += 1;
        let msg = "no .rt or .rs source files found.";
        located.push(Entry::simple(".", Some(1), "rejected", msg));
        entries.push_str(&format!("    .:1: {msg} [rejected]\n"));
    } else if kind_is_dir && custom_root.is_none() && !has_root(&all, base) {
        project_issues += 1;
        let msg = "directory needs a conventional main/lib entry or exactly one top-level source in the selected source root.";
        located.push(Entry::simple(".", Some(1), "rejected", msg));
        entries.push_str(&format!("    .:1: {msg} [rejected]\n"));
    }
    if kind_is_dir {
        let local_crate_names: BTreeSet<String> = eligible_nested.keys().cloned().collect();
        let build = analyze_build_bazel(
            input.build_bazel.as_deref(),
            has_rt_source,
            &local_crate_names,
        );
        for dep_name in build.local_deps {
            referenced_nested.insert(dep_name);
        }
        if build.edition != "2024" {
            manifest = manifest.replacen(
                "edition = \"2024\"",
                &format!("edition = \"{}\"", build.edition),
                1,
            );
        }
        for (line, disposition, message) in build.findings {
            if disposition == Disposition::Rejected {
                project_issues += 1;
            }
            entries.push_str(&format!(
                "    BUILD.bazel:{line}: {message} [{}]\n",
                disposition.label()
            ));
            located.push(Entry::simple(
                "BUILD.bazel",
                Some(line),
                disposition.label(),
                message,
            ));
        }

        // Convert any referenced direct nested library crates as Cargo path dependencies.
        let mut converted_deps = Vec::new();
        for name in referenced_nested {
            let Some(sub_root) = eligible_nested.get(&name) else {
                continue;
            };
            let sub_files = nested_inputs.remove(&name).unwrap_or_default();
            let sub_entry_rel = sub_files
                .iter()
                .find_map(|f| {
                    let s = slash(&f.path);
                    matches!(
                        s.as_str(),
                        "src/lib.rt" | "src/lib.rs" | "lib.rt" | "lib.rs"
                    )
                    .then_some(s)
                })
                .unwrap_or_else(|| "src/lib.rs".to_owned());
            let sub_bazel = match nested_bazels.get(sub_root) {
                Some(Ok(text)) => Some(text.clone()),
                Some(Err(err)) => {
                    project_issues += 1;
                    let file = slash(&sub_root.join("BUILD.bazel"));
                    let msg = format!("Cannot read nested BUILD.bazel as UTF-8: {err}.");
                    entries.push_str(&format!("    {file}:1: {msg} [rejected]\n"));
                    located.push(Entry::simple(file, Some(1), "rejected", msg));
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
            for entry in sub_migration.entries {
                // Skip duplicate .antt entries already reported at root.
                if entry.file.ends_with(".antt") {
                    continue;
                }
                let prefixed = format!("{sub_prefix}/{}", entry.file);
                if let Some(line) = entry.line {
                    entries.push_str(&format!(
                        "    {prefixed}:{line}: {} [{}]\n",
                        entry.message, entry.label
                    ));
                }
                located.push(Entry {
                    file: prefixed,
                    line: entry.line,
                    col: entry.col,
                    snippet: entry.snippet,
                    label: entry.label,
                    message: entry.message,
                });
            }
            let sub_clean = sub_migration.counts[1] == 0
                && sub_migration.counts[2] == 0
                && sub_migration.counts[3] == 0
                && sub_migration
                    .files
                    .iter()
                    .any(|(p, _)| p == Path::new("lib.rs"));
            if sub_clean {
                migrated += sub_migration.counts[0];
                let crate_dir = PathBuf::from("crates").join(&name);
                project_extra_files.push((
                    crate_dir.join("Cargo.toml"),
                    strip_profiles(&sub_migration.manifest),
                ));
                for (p, rust) in sub_migration.files {
                    entries.push_str(&format!(
                        "    {sub_prefix}/src/{} -> {}/src/{}\n",
                        slash(&p),
                        slash(&crate_dir),
                        slash(&p)
                    ));
                    project_extra_files.push((crate_dir.join("src").join(p), rust));
                }
                let msg = format!(
                    "Converted local nested library crate `{name}` from {sub_prefix}/ to Cargo path dependency {}/.",
                    slash(&crate_dir)
                );
                entries.push_str(&format!("    {sub_prefix}/: {msg} [lowered]\n"));
                located.push(Entry::simple(
                    format!("{sub_prefix}/{sub_entry_rel}"),
                    Some(1),
                    "lowered",
                    msg,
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
                    let msg = format!(
                        "nested library crate `{name}` under {sub_prefix}/ did not produce src/lib.rs."
                    );
                    entries.push_str(&format!("    {sub_prefix}/:1: {msg} [rejected]\n"));
                    located.push(Entry::simple(
                        format!("{sub_prefix}/"),
                        Some(1),
                        "rejected",
                        msg,
                    ));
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
    let report = format!(
        "# UnRattle migration\n\nMode: {mode_name}.\n\n{summary}\n\n\
         Source root: {source_root}. Input paths are relative to the input directory or shown as the input filename. \
         Retained and lowered entries describe eligible edits, including in audits and failed conversions.\n\n\
         Formal proofs and verification guarantees do not carry over to Rust. \
         Runtime assertions only check the listed subset on executed calls. \
         UnRattle checks Rust syntax. Review dependencies, module resolution, Rattle's \
         standard-library behavior, and target-specific assumptions in the generated project.\n\n\
         ## Files\n\n{entries}"
    );
    Migration {
        write,
        summary,
        counts: [migrated, blocked, proof_files, project_issues],
        report,
        manifest,
        files: output,
        extra_files: project_extra_files,
        entries: located,
    }
}

struct BuildAnalysis {
    edition: &'static str,
    local_deps: Vec<String>,
    findings: Vec<(usize, Disposition, String)>,
}

/// Bazel rule settings that affect crate semantics. Supported `crate_edition`
/// values are carried over to `Cargo.toml` when compatible; auxiliary
/// `errors_test(...)` rules (which test separate negative files outside `src/`)
/// do not constrain the crate itself.
fn analyze_build_bazel(
    text: Option<&str>,
    has_rt_source: bool,
    local_crates: &BTreeSet<String>,
) -> BuildAnalysis {
    let mut analysis = BuildAnalysis {
        edition: "2024",
        local_deps: Vec::new(),
        findings: Vec::new(),
    };
    let Some(text) = text else {
        return analysis;
    };
    let settings: [(&str, &str); 3] = [
        (
            "crate_features",
            "crate_features turns on cfg features that the generated Cargo.toml does not declare; declare matching [features] in Cargo.toml and pass --features.",
        ),
        (
            "crate_env",
            "crate_env supplies env! values that the generated project does not set; emit cargo:rustc-env=KEY=VAL in build.rs or read std::env::var.",
        ),
        (
            "debug_assertions",
            "debug_assertions changes cfg(debug_assertions); Cargo's profiles decide it instead (configure [profile.dev]/[profile.release] debug-assertions and test both profiles).",
        ),
    ];
    let lines: Vec<&str> = text.lines().collect();
    let mut paren_depth: usize = 0;
    let mut current_rule: Option<(String, usize)> = None;
    let mut saw_edition: Option<&'static str> = None;
    let mut index = 0;
    while index < lines.len() {
        let raw_line = lines[index];
        let code = raw_line.split('#').next().unwrap_or("");
        let trimmed = code.trim_start();

        // Update rule context before inspecting attributes on this line if the
        // rule call opens on this line.
        let mut next_rule = current_rule.clone();
        let mut next_depth = paren_depth;
        update_bazel_rule_state(code, &mut next_rule, &mut next_depth);

        let in_errors_test = current_rule
            .as_ref()
            .or(next_rule.as_ref())
            .is_some_and(|(name, _)| name == "errors_test");

        if !in_errors_test {
            let clauses = bazel_line_clauses(trimmed);
            let mut consumed_multiline = false;
            for clause in clauses {
                if !consumed_multiline
                    && let Some(value) = clause
                        .strip_prefix("deps")
                        .and_then(|s| s.trim_start().strip_prefix('='))
                {
                    let start_line = index + 1;
                    let mut list = value.trim().to_owned();
                    if list.starts_with('[') && !list.contains(']') {
                        consumed_multiline = true;
                        while index + 1 < lines.len() {
                            index += 1;
                            let next_code = lines[index].split('#').next().unwrap_or("");
                            update_bazel_rule_state(next_code, &mut next_rule, &mut next_depth);
                            let next = next_code.trim();
                            list.push(' ');
                            list.push_str(next);
                            if next.contains(']') {
                                break;
                            }
                        }
                    }
                    match resolve_bazel_deps(&list, local_crates) {
                        Some(matched_local) => analysis.local_deps.extend(matched_local),
                        None => analysis.findings.push((
                            start_line,
                            Disposition::Rejected,
                            "Bazel deps require manual Cargo dependency resolution; convert external crates separately and add them under [dependencies] in Cargo.toml.".into(),
                        )),
                    }
                }
                if let Some(value) = clause
                    .strip_prefix("crate_edition")
                    .and_then(|s| s.trim_start().strip_prefix('='))
                {
                    let line_no = index + 1;
                    match parse_cargo_edition(value) {
                        Some(ed) => {
                            if let Some(prev) = saw_edition
                                && prev != ed
                            {
                                analysis.findings.push((
                                    line_no,
                                    Disposition::Rejected,
                                    format!(
                                        "conflicting crate_edition values ({prev:?} vs {ed:?}) in BUILD.bazel."
                                    ),
                                ));
                            } else if ed != "2024" && has_rt_source {
                                analysis.findings.push((
                                    line_no,
                                    Disposition::Rejected,
                                    format!(
                                        "crate_edition = {ed:?} applies only to .rs files in Rattle while .rt files keep edition 2024; Cargo uses one edition per crate."
                                    ),
                                ));
                            } else {
                                saw_edition = Some(ed);
                                analysis.edition = ed;
                                analysis.findings.push((
                                    line_no,
                                    Disposition::Lowered,
                                    format!(
                                        "crate_edition = {ed:?} carried over to Cargo.toml edition = {ed:?}."
                                    ),
                                ));
                            }
                        }
                        None => {
                            analysis.findings.push((
                                line_no,
                                Disposition::Rejected,
                                "crate_edition selects an unsupported Rust edition; expected \"2015\", \"2018\", \"2021\", or \"2024\".".into(),
                            ));
                        }
                    }
                }
                for (name, message) in settings {
                    if clause
                        .strip_prefix(name)
                        .is_some_and(|rest| rest.trim_start().starts_with('='))
                    {
                        analysis
                            .findings
                            .push((index + 1, Disposition::Rejected, message.into()));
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
) {
    let bytes = code.as_bytes();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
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
                    *current_rule = Some((ident.to_owned(), *paren_depth));
                }
            }
            _ => i += 1,
        }
    }
}

fn parse_cargo_edition(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim().trim_end_matches(',').trim();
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

fn resolve_bazel_deps(raw: &str, local_crates: &BTreeSet<String>) -> Option<Vec<String>> {
    let trimmed = raw.trim().trim_end_matches(',').trim();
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
        if !target.is_empty() && local_crates.contains(&target) {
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
    use std::collections::BTreeSet;

    #[test]
    fn unknown_bazel_dependencies_are_located() {
        let none = BTreeSet::new();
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
        let local: BTreeSet<String> = ["shapes".into()].into_iter().collect();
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
        assert_eq!(rs_ed.findings[0].1, Disposition::Lowered);
        let rt_ed = super::analyze_build_bazel(Some("crate_edition = \"2021\","), true, &none);
        assert_eq!(rt_ed.findings[0].1, Disposition::Rejected);
        let bad_ed = super::analyze_build_bazel(Some("crate_edition = \"2026\","), false, &none);
        assert_eq!(bad_ed.findings[0].1, Disposition::Rejected);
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
        assert_eq!(r.total_source_files, 2);
        assert_eq!(r.blocker_items, 0);
        assert!(r.review_items >= 2);
        let md = clean.readiness_markdown();
        assert!(md.contains("Ready to compile"), "{md}");
        assert!(md.contains("2/2 source file(s) (100%)"), "{md}");
        assert!(md.contains("## Automated rewrites & review items"), "{md}");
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
        assert!(md.contains("`src/bad.rt:1`"), "{md}");
        assert!(md.contains("`src/bad.rt:2`"), "{md}");
        assert!(md.contains("### `proofs/spec.antt`"), "{md}");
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
}
