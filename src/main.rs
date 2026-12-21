mod convert;

use convert::{Conversion, Disposition, Mode};
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage: unrattle convert <file-or-dir> --out <dir> [--checked | --audit]
       unrattle new <dir>
Run `unrattle --help` for details.";

const HELP: &str =
    "UnRattle converts Rattle's Rust dialect (#![dialect(Rust)]) into a Cargo project, offline.

Usage:
  unrattle convert <file-or-dir> --out <dir> [--checked | --audit]
  unrattle new <dir>
  unrattle --help | --version

Commands:
  convert   Convert a .rt/.rs file or a Rattle crate directory (src/main.rt or src/lib.rt)
            into <dir>/Cargo.toml, <dir>/src/ and <dir>/MIGRATION.md.
  new       Write a small example Rattle crate to <dir> to try the converter on.

Convert options:
  --out <dir>  Output directory. It must not exist yet or be empty, and it must be
               outside the input directory. Existing files are never overwritten.
  --checked    Lower simple `requires`/`ensures` equality contracts to runtime assertions.
  --audit      Write MIGRATION.md only and exit 0 even when constructs are blocked.

Exit status:
  0  converted (or audit written)
  1  conversion blocked, report printed to stderr, nothing written
  2  usage or input/output error

Example:
  unrattle new hello && unrattle convert hello --out hello-rs && cd hello-rs && cargo run";

/// A failure that is not a conversion blocker: bad arguments, missing input, or I/O.
struct Failure(String);

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(Failure(error)) => {
            eprintln!("unrattle: {error}");
            ExitCode::from(2)
        }
    }
}

fn usage(problem: impl std::fmt::Display) -> Failure {
    Failure(format!("{problem}\n{USAGE}"))
}

fn run() -> Result<bool, Failure> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let help = |arg: &std::ffi::OsString| arg == "--help" || arg == "-h";
    match args.first() {
        None => return Err(usage("missing command")),
        Some(arg) if help(arg) || arg == "help" => {
            println!("{HELP}");
            return Ok(true);
        }
        Some(arg) if arg == "--version" || arg == "-V" => {
            println!("unrattle {}", env!("CARGO_PKG_VERSION"));
            return Ok(true);
        }
        _ => {}
    }
    if args.iter().skip(1).any(help) {
        println!("{HELP}");
        return Ok(true);
    }
    let command = args[0].to_string_lossy().into_owned();
    match command.as_str() {
        "convert" => {
            let mut input = None;
            let mut out = None;
            let mut mode = None;
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                let (flag, value) = match arg.to_str() {
                    Some(text) if text.starts_with("--out=") => ("--out", Some(&text[6..])),
                    Some(text) => (text, None),
                    None => ("", None),
                };
                match flag {
                    "--out" => {
                        let value = match value {
                            Some(value) => PathBuf::from(value),
                            None => PathBuf::from(
                                rest.next()
                                    .ok_or_else(|| usage("--out needs a directory"))?,
                            ),
                        };
                        if out.replace(value).is_some() {
                            return Err(usage("--out given more than once"));
                        }
                    }
                    "--checked" | "--audit" => {
                        let chosen = if flag == "--checked" {
                            Mode::Checked
                        } else {
                            Mode::Audit
                        };
                        if mode
                            .replace(chosen)
                            .is_some_and(|previous| previous != chosen)
                        {
                            return Err(usage("--checked and --audit cannot be combined"));
                        }
                    }
                    _ if flag.starts_with('-') && flag.len() > 1 => {
                        return Err(usage(format!("unknown option {flag}")));
                    }
                    _ => {
                        if input.replace(PathBuf::from(arg)).is_some() {
                            return Err(usage("convert takes exactly one input path"));
                        }
                    }
                }
            }
            let input = input.ok_or_else(|| usage("convert needs an input file or directory"))?;
            let out = out.ok_or_else(|| usage("convert needs --out <dir>"))?;
            migrate(&input, &out, mode.unwrap_or(Mode::Strict))
        }
        "new" => match &args[1..] {
            [dir] => new_example(Path::new(dir)).map(|()| true),
            _ => Err(usage("new takes exactly one directory")),
        },
        _ => Err(usage(format!("unknown command {command:?}"))),
    }
}

fn extension(path: &Path) -> Option<&str> {
    path.extension().and_then(OsStr::to_str)
}

/// Report paths use `/` on every platform so MIGRATION.md is identical across hosts.
fn slash(path: &Path) -> String {
    let text = path.display().to_string();
    if std::path::MAIN_SEPARATOR == '\\' {
        text.replace('\\', "/")
    } else {
        text
    }
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') || name == "target" {
            continue;
        }
        if kind.is_dir() {
            collect(&path, files)?;
        } else if matches!(extension(&path), Some("rt" | "rs" | "antt")) {
            // Follow a symlink to a file, but never into a directory, so walks cannot loop.
            if !fs::metadata(&path).is_ok_and(|meta| meta.is_file()) {
                return Err(io::Error::other(format!(
                    "{}:1: expected a regular source file",
                    path.display()
                )));
            }
            files.push(path);
        }
    }
    Ok(())
}

fn has_root(dir: &Path) -> bool {
    ["main.rt", "main.rs", "lib.rt", "lib.rs"]
        .iter()
        .any(|name| dir.join(name).is_file())
}

fn source_layout<'a>(
    input: &'a Path,
    nested_src: &'a Path,
    files: &[PathBuf],
) -> (&'a Path, Option<PathBuf>) {
    if has_root(nested_src) {
        return (nested_src, None);
    }
    if has_root(input) {
        return (input, None);
    }
    for base in [nested_src, input] {
        let mut sources = files.iter().filter(|file| {
            file.parent() == Some(base) && matches!(extension(file), Some("rt" | "rs"))
        });
        if let (Some(file), None) = (sources.next(), sources.next()) {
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

/// A Cargo package name derived from the input directory, so programs that
/// print module paths or type names see the original crate name.
fn package_name(input: &Path, is_dir: bool) -> String {
    let fallback = || "migrated-rattle".to_owned();
    if !is_dir {
        return fallback();
    }
    let Some(name) = fs::canonicalize(input)
        .ok()
        .and_then(|path| path.file_name()?.to_str().map(str::to_owned))
    else {
        return fallback();
    };
    let valid = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !matches!(
            name.as_str(),
            "std" | "core" | "alloc" | "test" | "proc_macro" | "proc-macro" | "build"
        );
    if valid { name } else { fallback() }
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

fn migrate(input: &Path, out: &Path, mode: Mode) -> Result<bool, Failure> {
    let kind =
        fs::metadata(input).map_err(|error| Failure(format!("{}: {error}", input.display())))?;
    if kind.is_dir() {
        check_output_outside(input, out)?;
    }
    let mut files = Vec::new();
    let nested_src = input.join("src");
    let (base, custom_root) = if kind.is_dir() {
        collect(input, &mut files)
            .map_err(|error| Failure(format!("{}: {error}", input.display())))?;
        source_layout(input, &nested_src, &files)
    } else if kind.is_file() && matches!(extension(input), Some("rt" | "rs" | "antt")) {
        files.push(input.to_path_buf());
        (input.parent().unwrap_or_else(|| Path::new("")), None)
    } else {
        return Err(Failure(format!(
            "{}: expected a .rt, .rs, .antt file or directory",
            input.display()
        )));
    };
    files.sort();

    let mut destinations = BTreeMap::new();
    if kind.is_dir() {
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
    let crates = if kind.is_dir() {
        nested_crates(input, base, &files)
    } else {
        BTreeMap::new()
    };
    let package = package_name(input, kind.is_dir());
    let mut output = Vec::new();
    let mut project_issues = 0;
    let mut entries = String::new();
    let mut manifest = MANIFEST.replace("migrated-rattle", &package);
    let mut migrated = 0;
    let mut blocked = 0;
    let mut proof_files = 0;
    let mut saw_source = false;
    for file in files {
        let display = if kind.is_dir() {
            file.strip_prefix(input).unwrap_or(&file)
        } else {
            Path::new(file.file_name().unwrap_or(file.as_os_str()))
        };
        if extension(&file) == Some("antt") {
            proof_files += 1;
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
        let single_library = kind.is_file() && stem == Some(OsStr::new("lib"));
        let custom = custom_root.as_ref() == Some(&file);
        let entry = (kind.is_file() && !single_library)
            || relative.with_extension("rs") == Path::new("main.rs")
            || custom;
        let source = fs::read_to_string(&file);
        let mut converted = match &source {
            Ok(source) => convert::convert(source, extension(&file) == Some("rt"), entry, mode),
            Err(error) => Conversion {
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
        let crate_root =
            entry || single_library || relative.with_extension("rs") == Path::new("lib.rs");
        let dir = module_dir(relative, crate_root);
        for (line, path) in &converted.modules {
            let module = path.iter().fold(dir.clone(), |dir, name| dir.join(name));
            let found = kind.is_dir()
                && [module.with_extension("rs"), module.join("mod.rs")]
                    .iter()
                    .any(|candidate| destinations.contains_key(candidate));
            if !found {
                let name = path.join("::");
                let message = if kind.is_dir() {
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
        converted.findings.sort_by_key(|item| item.line);
        let target = if kind.is_file() {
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
        let mut failed = false;
        for finding in converted.findings {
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
    } else if kind.is_dir() && custom_root.is_none() && !has_root(base) {
        project_issues += 1;
        entries.push_str("    .:1: directory needs a conventional main/lib entry or exactly one top-level source in the selected source root. [rejected]\n");
    }
    if kind.is_dir() {
        for (line, message) in build_settings(&input.join("BUILD.bazel")) {
            project_issues += 1;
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
    let source_root = if base == nested_src { "src/" } else { "." };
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
    if !write {
        eprintln!("{report}\nNo project written.");
        return Ok(false);
    }
    write_project(out, mode, &report, &manifest, &output)
        .map_err(|error| Failure(format!("{}: {error}", out.display())))?;
    println!("{summary}");
    if mode == Mode::Audit {
        println!("Wrote {}.", slash(&out.join("MIGRATION.md")));
    } else {
        println!("Wrote {}. Next: cd {} && cargo run", slash(out), slash(out));
    }
    Ok(true)
}

/// Bazel rule settings that change what the program means. The generated
/// project always uses edition 2024 with no features or build environment.
fn build_settings(path: &Path) -> Vec<(usize, &'static str)> {
    let Ok(text) = fs::read_to_string(path) else {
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
    for (index, line) in text.lines().enumerate() {
        let code = line.split('#').next().unwrap_or("").trim_start();
        for (name, message) in settings {
            if code
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
            {
                found.push((index + 1, message));
            }
        }
    }
    found
}

/// Converting a tree into a directory inside it would feed earlier output back
/// in as source on the next run.
fn check_output_outside(input: &Path, out: &Path) -> Result<(), Failure> {
    let input = fs::canonicalize(input)
        .map_err(|error| Failure(format!("{}: {error}", input.display())))?;
    let mut probe = if out.is_absolute() {
        out.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|error| Failure(format!("current directory: {error}")))?
            .join(out)
    };
    // Resolve the deepest existing ancestor; the rest of the path does not exist yet.
    let mut tail = Vec::new();
    while !probe.exists() {
        let Some(name) = probe.file_name() else { break };
        tail.push(name.to_owned());
        probe.pop();
    }
    let mut resolved = fs::canonicalize(&probe).unwrap_or(probe);
    resolved.extend(tail.iter().rev());
    if resolved.starts_with(&input) {
        return Err(Failure(format!(
            "{}: the output directory must be outside the input directory {}",
            out.display(),
            input.display()
        )));
    }
    Ok(())
}

fn write_project(
    out: &Path,
    mode: Mode,
    report: &str,
    manifest: &str,
    files: &[(PathBuf, String)],
) -> io::Result<()> {
    let parent = out
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = out
        .file_name()
        .ok_or_else(|| io::Error::other("output must name a directory"))?;
    fs::create_dir_all(parent)?;
    let out = parent.join(name);
    match fs::symlink_metadata(&out) {
        Ok(meta) if meta.is_dir() && fs::read_dir(&out)?.next().is_none() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "output already exists and is not an empty directory; choose a new --out path or remove it yourself (UnRattle never overwrites files)",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let stage = (0..100)
        .find_map(|index| {
            let path = parent.join(format!(".unrattle-{}-{index}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => Some(Ok(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                Err(error) => Some(Err(error)),
            }
        })
        .ok_or_else(|| io::Error::other("cannot allocate a staging directory"))??;
    let result = (|| {
        fs::write(stage.join("MIGRATION.md"), report)?;
        if mode != Mode::Audit {
            fs::write(stage.join("Cargo.toml"), manifest)?;
            for (relative, rust) in files {
                let target = stage.join("src").join(relative);
                fs::create_dir_all(target.parent().expect("target is under src"))?;
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(target)?
                    .write_all(rust.as_bytes())?;
            }
        }
        fs::rename(&stage, &out)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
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

const EXAMPLE: &[(&str, &str)] = &[
    ("src/main.rt", include_str!("example/main.rt")),
    ("src/shapes.rt", include_str!("example/shapes.rt")),
];

fn new_example(dir: &Path) -> Result<(), Failure> {
    let fail = |error: io::Error| Failure(format!("{}: {error}", dir.display()));
    match fs::read_dir(dir).map(|mut entries| entries.next().is_some()) {
        Ok(true) => {
            return Err(Failure(format!(
                "{}: directory is not empty; choose a new path (UnRattle never overwrites files)",
                dir.display()
            )));
        }
        Ok(false) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(fail(error)),
    }
    for (relative, text) in EXAMPLE {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().expect("example files are under src")).map_err(fail)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(fail)?;
    }
    let shown = slash(dir);
    println!("Wrote an example Rattle crate to {shown}/src/. Next:");
    println!("  unrattle convert {shown} --out {shown}-rs");
    println!("  cd {shown}-rs && cargo run");
    Ok(())
}
