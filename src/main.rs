use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use unrattle::convert::Mode;
use unrattle::project::{self, Input, SourceFile, extension, slash};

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

fn migrate(input: &Path, out: &Path, mode: Mode) -> Result<bool, Failure> {
    let kind =
        fs::metadata(input).map_err(|error| Failure(format!("{}: {error}", input.display())))?;
    let mut paths = Vec::new();
    if kind.is_dir() {
        check_output_outside(input, out)?;
        collect(input, &mut paths)
            .map_err(|error| Failure(format!("{}: {error}", input.display())))?;
    } else if kind.is_file() && matches!(extension(input), Some("rt" | "rs" | "antt")) {
        paths.push(input.to_path_buf());
    } else {
        return Err(Failure(format!(
            "{}: expected a .rt, .rs, .antt file or directory",
            input.display()
        )));
    }
    let files = paths
        .into_iter()
        .map(|path| SourceFile {
            text: fs::read_to_string(&path).map_err(|error| error.to_string()),
            path: if kind.is_dir() {
                path.strip_prefix(input).unwrap_or(&path).to_path_buf()
            } else {
                PathBuf::from(path.file_name().unwrap_or(path.as_os_str()))
            },
        })
        .collect();
    let package = if kind.is_dir() {
        let name = fs::canonicalize(input).ok();
        project::package_name(
            name.as_deref()
                .and_then(Path::file_name)
                .and_then(|n| n.to_str()),
        )
    } else {
        project::package_name(None)
    };
    let migration = project::migrate(
        Input {
            directory: kind.is_dir(),
            files,
            build_bazel: kind
                .is_dir()
                .then(|| fs::read_to_string(input.join("BUILD.bazel")).ok())
                .flatten(),
            package,
        },
        mode,
    );
    if !migration.write {
        eprintln!("{}\nNo project written.", migration.report);
        return Ok(false);
    }
    write_project(
        out,
        mode,
        &migration.report,
        &migration.manifest,
        &migration.files,
    )
    .map_err(|error| Failure(format!("{}: {error}", out.display())))?;
    println!("{}", migration.summary);
    if mode == Mode::Audit {
        println!("Wrote {}.", slash(&out.join("MIGRATION.md")));
    } else {
        println!("Wrote {}. Next: cd {} && cargo run", slash(out), slash(out));
    }
    Ok(true)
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
