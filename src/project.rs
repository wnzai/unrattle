//! Project-level conversion: turns a set of input files into a Cargo project
//! and a MIGRATION.md report. Paths are relative to the input; the caller does
//! all reading and writing, so the CLI and the WebAssembly build share this code.

use crate::convert::{self, Conversion, Disposition, Mode};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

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
    pub label: &'static str,
    pub message: String,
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
    pub entries: Vec<Entry>,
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

/// Where Cargo looks for `mod` files declared in `file`, relative to the source root.
fn module_dir(file: &Path, crate_root: bool) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new("")).to_path_buf();
    if crate_root || file.file_stem() == Some(OsStr::new("mod")) {
        parent
    } else {
        parent.join(file.file_stem().unwrap_or_default())
    }
}

pub fn migrate(input: Input, mode: Mode) -> Migration {
    let root = Path::new("");
    let kind_is_dir = input.directory;
    let mut texts: BTreeMap<PathBuf, Result<String, String>> = BTreeMap::new();
    let mut files = Vec::new();
    for file in input.files {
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

    let mut destinations = BTreeMap::new();
    if kind_is_dir {
        for file in &files {
            if matches!(extension(file), Some("rt" | "rs"))
                && let Ok(relative) = file.strip_prefix(base)
            {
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
    let mut located = Vec::new();
    let mut output = Vec::new();
    let mut project_issues = 0;
    let mut entries = String::new();
    let mut manifest = MANIFEST.replace("migrated-rattle", &package);
    let mut migrated = 0;
    let mut blocked = 0;
    let mut proof_files = 0;
    let mut saw_source = false;
    let mut pending = Vec::new();
    let mut definitions = std::collections::BTreeSet::new();
    let mut has_send_bound = false;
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
    for file in files {
        let display = if kind_is_dir {
            file.as_path()
        } else {
            Path::new(file.file_name().unwrap_or(file.as_os_str()))
        };
        if extension(&file) == Some("antt") {
            proof_files += 1;
            located.push(Entry {
                file: slash(display),
                line: Some(1),
                label: "rejected",
                message: "AnTT proof/specification file requires manual migration.".into(),
            });
            entries.push_str(&format!(
                "    {}:1: AnTT proof/specification file requires manual migration. [rejected]\n",
                slash(display)
            ));
            continue;
        }
        let Ok(relative) = file.strip_prefix(base) else {
            entries.push_str(&format!(
                "    {}: outside the selected source root. [excluded]\n",
                slash(display)
            ));
            continue;
        };
        saw_source = true;
        let stem = relative.file_stem();
        let single_library = !kind_is_dir && stem == Some(OsStr::new("lib"));
        let custom = custom_root.as_ref() == Some(&file);
        let entry = (!kind_is_dir && !single_library)
            || relative.with_extension("rs") == Path::new("main.rs")
            || custom;
        let crate_root =
            entry || single_library || relative.with_extension("rs") == Path::new("lib.rs");
        let inherited_dialect =
            kind_is_dir && !crate_root && extension(&file) == Some("rt") && root_has_rust_dialect;
        let source = texts.remove(&file).expect("every listed file has a text");
        let mut converted = match &source {
            Ok(source) => convert::convert_with_dialect(
                source,
                extension(&file) == Some("rt"),
                entry,
                mode,
                inherited_dialect,
            ),
            Err(error) => Conversion {
                traits: Default::default(),
                rust: String::new(),
                main: false,
                findings: vec![convert::Finding {
                    line: 1,
                    disposition: Disposition::Rejected,
                    message: format!("Cannot read source as UTF-8: {error}."),
                }],
                modules: Vec::new(),
            },
        };
        let dir = module_dir(relative, crate_root);
        for (line, path) in &converted.modules {
            let module = path.iter().fold(dir.clone(), |dir, name| dir.join(name));
            let found = kind_is_dir
                && [module.with_extension("rs"), module.join("mod.rs")]
                    .iter()
                    .any(|candidate| destinations.contains_key(candidate));
            if !found {
                let name = path.join("::");
                let message = if kind_is_dir {
                    format!(
                        "mod {name}; has no source file; expected {} or {} (.rt or .rs) under the source root.",
                        slash(&module.with_extension("rt")),
                        slash(&module.join("mod.rt"))
                    )
                } else {
                    format!(
                        "mod {name}; refers to another file; convert the crate directory instead of this single file."
                    )
                };
                converted.findings.push(convert::Finding {
                    line: *line,
                    disposition: Disposition::Rejected,
                    message,
                });
            }
        }
        if let Ok(source) = &source {
            for (name, root) in &crates {
                let local = converted.modules.iter().any(|(_, path)| path[0] == *name);
                if !local && let Some(line) = convert::path_root_line(source, name) {
                    converted.findings.push(convert::Finding {
                        line,
                        disposition: Disposition::Rejected,
                        message: format!(
                            "uses crate `{name}` from {}/, a separate crate UnRattle does not convert as a dependency; convert it on its own and add it to Cargo.toml as a path dependency.",
                            slash(root)
                        ),
                    });
                }
            }
        }

        let target = if !kind_is_dir {
            PathBuf::from(
                if !single_library && (converted.main || stem == Some(OsStr::new("main"))) {
                    "main.rs"
                } else {
                    "lib.rs"
                },
            )
        } else {
            relative.with_extension("rs")
        };
        definitions.extend(converted.traits.definitions.drain(..));
        has_send_bound |= converted.traits.send_bound;
        pending.push((display.to_owned(), target, converted, custom));
    }
    // Resolve after all modules have been visited, independent of filename order.
    for (display, target, mut converted, custom) in pending {
        let display = display.as_path();
        for (line, name) in converted.traits.objects {
            if definitions.contains(&name) {
                converted.findings.push(convert::Finding {
                    line,
                    disposition: Disposition::Rejected,
                    message: format!("dyn {name} is not dyn-compatible because trait {name} declares an async fn. Return Pin<Box<dyn Future<Output = T> + '_>> or use async-trait."),
                });
            }
        }
        if has_send_bound {
            for issue in converted.traits.async_send_issues {
                converted.findings.push(convert::Finding {
                    line: issue.await_line,
                    disposition: Disposition::Rejected,
                    message: format!(
                        "Rust's async Send check treats `mut {}` (holding non-Send `{}`) as live across `.await` because it is reassigned on line {}, unlike Rattle's precise liveness; shadow it with a fresh `let` binding or move it into an inner block before `.await`.",
                        issue.name, issue.non_send_type, issue.assign_line
                    ),
                });
            }
        }
        converted.findings.sort_by_key(|item| item.line);
        let mut failed = false;
        for finding in converted.findings {
            located.push(Entry {
                file: slash(display),
                line: Some(finding.line),
                label: finding.disposition.label(),
                message: finding.message.clone(),
            });
            entries.push_str(&format!(
                "    {}:{}: {} [{}]\n",
                slash(display),
                finding.line,
                finding.message,
                finding.disposition.label()
            ));
            failed |= finding.disposition == Disposition::Rejected;
        }
        if destinations.get(&target).is_some_and(|count| *count > 1) {
            located.push(Entry {
                file: slash(display),
                line: Some(1),
                label: "rejected",
                message: format!("multiple sources map to src/{}.", slash(&target)),
            });
            entries.push_str(&format!(
                "    {}:1: multiple sources map to src/{}. [rejected]\n",
                slash(display),
                slash(&target)
            ));
            failed = true;
        }
        let binary = target == Path::new("main.rs") || (custom && converted.main);
        if !failed && (binary || custom || target == Path::new("lib.rs")) {
            if let Some(section) = cargo_target(&target, binary) {
                manifest.push_str(&section.replace("PACKAGE", &package));
            } else {
                entries.push_str(&format!(
                    "    {}:1: Cargo target path needs UTF-8 without control characters. [rejected]\n",
                    slash(display)
                ));
                failed = true;
            }
        }
        if failed {
            blocked += 1;
        } else {
            migrated += 1;
            entries.push_str(&format!(
                "    {} -> src/{}\n",
                slash(display),
                slash(&target)
            ));
            output.push((target, converted.rust));
        }
    }
    if !saw_source {
        project_issues += 1;
        entries.push_str("    .:1: no .rt or .rs source files found. [rejected]\n");
    } else if kind_is_dir && custom_root.is_none() && !has_root(&all, base) {
        project_issues += 1;
        entries.push_str("    .:1: directory needs a conventional main/lib entry or exactly one top-level source in the selected source root. [rejected]\n");
    }
    if kind_is_dir {
        for (line, message) in build_settings(input.build_bazel.as_deref()) {
            project_issues += 1;
            located.push(Entry {
                file: "BUILD.bazel".into(),
                line: Some(line),
                label: "rejected",
                message: message.into(),
            });
            entries.push_str(&format!("    BUILD.bazel:{line}: {message} [rejected]\n"));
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
        entries: located,
    }
}

/// Bazel rule settings that change what the program means. The generated
/// project always uses edition 2024 with no features or build environment.
fn build_settings(text: Option<&str>) -> Vec<(usize, &'static str)> {
    let Some(text) = text else {
        return Vec::new();
    };
    let settings: [(&str, &str); 4] = [
        (
            "crate_edition",
            "crate_edition selects an older edition, which changes drop order; the generated project uses edition 2024.",
        ),
        (
            "crate_features",
            "crate_features turns on cfg features that the generated Cargo.toml does not declare.",
        ),
        (
            "crate_env",
            "crate_env supplies env! values that the generated project does not set.",
        ),
        (
            "debug_assertions",
            "debug_assertions changes cfg(debug_assertions); Cargo's profiles decide it instead.",
        ),
    ];
    let mut found = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        let code = lines[index].split('#').next().unwrap_or("").trim_start();
        if let Some(value) = code
            .strip_prefix("deps")
            .and_then(|s| s.trim_start().strip_prefix('='))
        {
            let start_line = index + 1;
            let mut list = value.trim().to_owned();
            if list.starts_with('[') && !list.contains(']') {
                while index + 1 < lines.len() {
                    index += 1;
                    let next = lines[index].split('#').next().unwrap_or("").trim();
                    list.push(' ');
                    list.push_str(next);
                    if next.contains(']') {
                        break;
                    }
                }
            }
            if !is_builtin_bazel_deps(&list) {
                found.push((
                    start_line,
                    "Bazel deps require manual Cargo dependency resolution.",
                ));
            }
        }
        for (name, message) in settings {
            if code
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
            {
                found.push((index + 1, message));
            }
        }
        index += 1;
    }
    found
}

fn is_builtin_bazel_deps(raw: &str) -> bool {
    let trimmed = raw.trim().trim_end_matches(',').trim();
    let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return false;
    };
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let unquoted = item
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| item.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')));
        let Some(dep) = unquoted else {
            return false;
        };
        if !matches!(
            dep,
            "//library/std"
                | "//library/core"
                | "//library/alloc"
                | "@rattle//library/std"
                | "@rattle//library/core"
                | "@rattle//library/alloc"
        ) {
            return false;
        }
    }
    true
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
    #[test]
    fn unknown_bazel_dependencies_are_located() {
        assert_eq!(
            super::build_settings(Some("# deps = []\n deps = [\":other\"],"))[0].0,
            2
        );
        assert!(super::build_settings(Some("deps = [\"@rattle//library/std\"],")).is_empty());
        assert!(
            super::build_settings(Some(
                "deps = [\n    \"//library/core\",\n    \"//library/std\",\n],"
            ))
            .is_empty()
        );
        assert!(super::build_settings(Some("deps = [\"//library/core\"],")).is_empty());
        assert_eq!(
            super::build_settings(Some(
                "deps = [\n    \"//library/std\",\n    \"//tests/other/shapes\",\n],"
            ))[0]
                .0,
            1
        );
    }
}
