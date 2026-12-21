mod convert;

use convert::{Conversion, Disposition, Mode};
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage: unrattle convert <file-or-dir> --out <dir> [--checked | --audit]";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("unrattle: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool, String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if matches!(args.as_slice(), [help] if help == "--help" || help == "-h") {
        println!("{USAGE}");
        return Ok(true);
    }
    if matches!(args.as_slice(), [version] if version == "--version" || version == "-V") {
        println!("unrattle {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    let (input, out, mode) = match args.as_slice() {
        [command, input, flag, out, rest @ ..] if command == "convert" && flag == "--out" => {
            let mode = match rest {
                [] => Mode::Strict,
                [flag] if flag == "--checked" => Mode::Checked,
                [flag] if flag == "--audit" => Mode::Audit,
                _ => return Err(USAGE.into()),
            };
            (Path::new(input), Path::new(out), mode)
        }
        _ => return Err(USAGE.into()),
    };
    migrate(input, out, mode)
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
            if !kind.is_file() {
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
        "[[bin]]\nname = \"migrated-rattle\""
    } else {
        "[lib]"
    };
    Some(format!("\n{section}\npath = \"src/{path}\"\n"))
}

fn migrate(input: &Path, out: &Path, mode: Mode) -> Result<bool, String> {
    let kind = fs::metadata(input).map_err(|error| format!("{}: {error}", input.display()))?;
    let mut files = Vec::new();
    let nested_src = input.join("src");
    let (base, custom_root) = if kind.is_dir() {
        collect(input, &mut files).map_err(|error| format!("{}: {error}", input.display()))?;
        source_layout(input, &nested_src, &files)
    } else if kind.is_file() && matches!(extension(input), Some("rt" | "rs" | "antt")) {
        files.push(input.to_path_buf());
        (input.parent().unwrap_or_else(|| Path::new("")), None)
    } else {
        return Err(format!(
            "{}: expected a .rt, .rs, .antt file or directory",
            input.display()
        ));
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
    let mut output = Vec::new();
    let mut project_issues = 0;
    let mut entries = String::new();
    let mut manifest = MANIFEST.to_owned();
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
        let converted = match fs::read_to_string(&file) {
            Ok(source) => convert::convert(&source, extension(&file) == Some("rt"), entry, mode),
            Err(error) => Conversion {
                rust: String::new(),
                main: false,
                findings: vec![convert::Finding {
                    line: 1,
                    disposition: Disposition::Rejected,
                    message: format!("Cannot read source as UTF-8: {error}."),
                }],
            },
        };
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
                manifest.push_str(&section);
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
        .map_err(|error| format!("{}: {error}", out.display()))?;
    println!("{summary}");
    Ok(true)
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
                "output directory must be new or empty",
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
