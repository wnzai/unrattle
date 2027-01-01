mod github;
mod interrupt;
mod update;
mod zip_read;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use unrattle::convert::Mode;
use unrattle::project::{
    self, Input, SourceFile, extension, push_entries_json, push_json_quoted,
    push_migration_readiness_json, slash,
};
use zip_read::{Limits, ZipArchive};

#[derive(Clone, Copy, Default)]
struct ConvertOpts {
    json: bool,
    quiet: bool,
    offline: bool,
}

const USAGE: &str = "Usage: unrattle [convert] <file-or-dir-or-GitHub-URL> [--out <dir>] [--checked | --audit] [--check | --run] [--offline] [--quiet] [--json]
       unrattle new <dir>
       unrattle update [--check | --status | --enable | --disable | --skip <version> | --clear-skip] [--offline] [--json]
       unrattle check-update [--offline] [--json]
       unrattle doctor [--offline] [--json]
Run `unrattle --help` for details.";

const HELP: &str =
    "UnRattle converts Rattle's Rust dialect (#![dialect(Rust)]) into a Cargo project. Local conversion is offline.

Usage:
  unrattle [convert] <file-or-dir-or-GitHub-URL> [--out <dir>] [--check | --run] [--offline] [--quiet] [--json]
  unrattle convert <file-or-dir> --out <dir> [--checked | --audit] [--offline] [--quiet] [--json]
  unrattle convert <file-or-dir> [--out <dir>] [--checked] [--check | --run] [--offline] [--quiet] [--json]
  unrattle new <dir>
  unrattle update [--check | --status | --enable | --disable | --skip <version> | --clear-skip] [--offline] [--json]
  unrattle check-update [--offline] [--json]
  unrattle doctor [--offline] [--json]
  unrattle --help | --version

Commands:
  convert       Convert a .rt/.rs file, a Rattle crate directory (src/main.rt or src/lib.rt),
                or a public HTTPS GitHub repository, /tree/<ref>/<dir>, or blob/raw .rt URL
                into <dir>/Cargo.toml, <dir>/src/ and <dir>/MIGRATION.md. Pass --check or --run
                (e.g. `unrattle convert <dir> --run`) to verify or execute the converted crate offline.
  new           Write a small example Rattle crate to <dir> to try the converter on.
  update        Check for a newer stable GitHub Release and print verified upgrade steps
                (never installs silently). Use --disable / --skip <ver> / --status to manage
                6-hour interactive TTY reminders (strictly silent on --json, --offline, --quiet,
                UNRATTLE_NO_UPDATE_CHECK=1, UNRATTLE_OFFLINE=1, CI=true, or non-TTY pipes).
  check-update  Check for a newer stable GitHub Release (supports --offline, --json).
  doctor        Check UnRattle version/updates and local Rust (1.88+), Cargo, and curl readiness.

Convert options:
  --check      Run `cargo check --offline` after conversion.
  --run        Run `cargo run --offline` on the converted crate (e.g. `unrattle convert <dir> --run`).
               Only use trusted code, including URLs. Cannot be combined with --audit or --json.
  GitHub       Public HTTPS /tree/<ref>/<dir> and blob/raw .rt URLs fetch only needed
               files via GitHub API + raw.githubusercontent.com (set GITHUB_TOKEN to
               raise the 60/hr anonymous limit). Repository root URLs download a
               codeload ZIP (max 256 MiB). Requires curl.
  --out <dir>  Defaults to a new sibling <name>-rs or ./<stem>-rs for URLs.
               An explicit path must be new or empty and outside the input. Existing files are never overwritten.
  --checked    Lower simple `requires`/`ensures` equality contracts to runtime assertions.
  --audit      Write MIGRATION.md only and exit 0 even when constructs are blocked.
  --offline    Disallow network access (skips update checks and rejects remote GitHub URLs).
  --quiet, -q  Suppress non-essential progress output and automatic update reminders.
  --json       Emit structured JSON conversion & readiness report to stdout (strictly silent stderr updates).

Exit status:
  0  converted (or audit written / update check succeeded / doctor toolchain ready)
  1  conversion blocked (nothing written), Cargo failed (project retained), update check failed, or doctor toolchain missing
  2  usage or input/output error

Example:
  unrattle new hello && unrattle convert hello --run";

/// A failure that is not a conversion blocker: bad arguments, missing or
/// rejected input, or I/O. It exits with code 2. With `--json`, stdout also
/// gets one JSON object built from these fields (see `print_failure_json`).
#[derive(Debug)]
struct Failure {
    /// Human-readable text, printed to stderr as `unrattle: <message>`.
    message: String,
    /// Stable machine-readable reason, such as `symlink` or `path_depth`.
    code: &'static str,
    /// The rejected entry, relative to the selected input, when known.
    path: Option<String>,
    /// Files the conversion would have ignored, when the input was walked.
    ignored_files: Vec<project::IgnoredFile>,
}

/// Builds a generic failure (code `error`). Named like the type so existing
/// `Failure(message)` call sites and `map_err(Failure)` keep working.
#[allow(non_snake_case)]
fn Failure(message: String) -> Failure {
    Failure {
        message,
        code: "error",
        path: None,
        ignored_files: Vec::new(),
    }
}

impl Failure {
    fn rejected(code: &'static str, path: &str, message: String) -> Self {
        Failure {
            code,
            path: Some(project::escape_display_path(path)),
            ..Failure(message)
        }
    }
}

fn main() -> ExitCode {
    let result = run();
    if let Some(out) = interrupt::cancelled_output() {
        eprintln!("已取消，未写入 {}", out.display());
        return ExitCode::from(130);
    }
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(failure) => {
            eprintln!("unrattle: {}", failure.message);
            if env::args_os().skip(1).any(|arg| arg == "--json") {
                print_failure_json(&failure);
            }
            ExitCode::from(2)
        }
    }
}

/// `{"status":"error","exit_code":2,"code":…,"message":…,"path":…|null,"ignored_files":[{"path","reason"}…]}`
fn print_failure_json(failure: &Failure) {
    let mut json = String::from("{\"status\":\"error\",\"exit_code\":2,\"code\":");
    push_json_quoted(&mut json, failure.code);
    json.push_str(",\"message\":");
    push_json_quoted(&mut json, &failure.message);
    json.push_str(",\"path\":");
    match &failure.path {
        Some(path) => push_json_quoted(&mut json, path),
        None => json.push_str("null"),
    }
    json.push_str(",\"ignored_files\":[");
    for (idx, item) in failure.ignored_files.iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        json.push_str("{\"path\":");
        push_json_quoted(&mut json, &item.path);
        json.push_str(",\"reason\":");
        push_json_quoted(&mut json, &item.reason);
        json.push('}');
    }
    json.push_str("]}");
    println!("{json}");
}

fn usage(problem: impl std::fmt::Display) -> Failure {
    Failure {
        code: "usage",
        ..Failure(format!("{problem}\n{USAGE}"))
    }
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
    if args[0] == "new" {
        let res = match &args[1..] {
            [dir] => new_example(Path::new(dir)).map(|()| true),
            _ => Err(usage("new takes exactly one directory")),
        };
        if res.is_ok() {
            update::maybe_notify_interactive(false);
        }
        return res;
    }
    if args[0] == "update" {
        return update::run_update_command(&args[1..]);
    }
    if args[0] == "check-update" || args[0] == "--check-update" {
        return update::run_check_update_command(&args[1..]);
    }
    if args[0] == "doctor" {
        return update::run_doctor_command(&args[1..]);
    }

    let mut input = None;
    let mut out = None;
    let mut mode = None;
    let mut action = None;
    let mut opts = ConvertOpts::default();
    let mut rest = args[usize::from(args[0] == "convert")..].iter();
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
            "--check" | "--run" => {
                if action.replace(&flag[2..]).is_some() {
                    return Err(usage("choose only one of --check or --run"));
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
            "--offline" => opts.offline = true,
            "--quiet" | "-q" => opts.quiet = true,
            "--json" => opts.json = true,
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
    let mode = mode.unwrap_or(Mode::Strict);
    if mode == Mode::Audit && action.is_some() {
        return Err(usage("--audit cannot run Cargo"));
    }
    if opts.json && action == Some("run") {
        return Err(usage("--json cannot be combined with --run"));
    }
    let res = migrate(&input, out, mode, action, opts);
    if res.is_ok() && interrupt::check().is_ok() {
        let suppress = opts.json || opts.quiet || opts.offline;
        update::maybe_notify_interactive(suppress);
    }
    res
}

fn shell_quote(path: &str) -> String {
    if !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
    {
        path.to_owned()
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}

fn check_cargo_available() -> bool {
    interrupt::check().is_ok()
        && Command::new("cargo")
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

fn print_missing_cargo_hint(out_dir: &Path, cmd: &str, example_subcrate: Option<&str>) {
    let path = slash(out_dir);
    let quoted_out = shell_quote(&path);
    let next_dir = match example_subcrate {
        Some(sub) => slash(&out_dir.join(sub)),
        None => path,
    };
    let shown = shell_quote(&next_dir);
    let next_cmd = if cmd == "check" {
        "cargo check"
    } else {
        "cargo run"
    };
    eprintln!("Conversion complete. Wrote {quoted_out}.");
    eprintln!("Cargo is not available (no working Rust toolchain found).");
    eprintln!("Install Rust with:");
    eprintln!("  curl https://sh.rustup.rs -sSf | sh");
    eprintln!("Or, if rustup is already installed, set a default toolchain:");
    eprintln!("  rustup default stable");
    eprintln!("If stable is installed but missing Cargo, add the component:");
    eprintln!("  rustup component add cargo --toolchain stable");
    eprintln!("Then run:");
    eprintln!("  cd {shown} && {next_cmd}");
    eprintln!("If a toolchain override is active, use cargo +stable {cmd} in that directory.");
}

/// An entry that makes a local input unconvertible (exit code 2).
struct Rejection {
    code: &'static str,
    /// Path relative to the selected root, `/`-separated.
    path: String,
    message: String,
}

/// Lists source files under `root`. The first symlink, over-deep path or
/// non-regular source entry is recorded in `rejection` and skipped, and the
/// walk continues so the caller can still report which files would be ignored.
/// The walk uses an explicit stack: directory depth is bounded only by the
/// 256-segment limit, and recursion that deep overflows the 1 MiB Windows
/// main-thread stack in debug builds.
fn collect(
    root: &Path,
    files: &mut Vec<PathBuf>,
    rejection: &mut Option<Rejection>,
    skipped: &mut BTreeSet<PathBuf>,
) -> io::Result<()> {
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let mut subdirs = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            let name = entry.file_name();
            let mut reject = |code, message: String| {
                if rejection.is_none() {
                    *rejection = Some(Rejection {
                        code,
                        path: slash(path.strip_prefix(root).unwrap_or(&path)),
                        message,
                    });
                }
            };
            if path
                .strip_prefix(root)
                .is_ok_and(|p| p.components().count() > project::MAX_PATH_DEPTH)
            {
                reject(
                    "path_depth",
                    format!(
                        "{}:1: path exceeds maximum depth ({}); move the source closer to the selected root and retry",
                        path.display(),
                        project::MAX_PATH_DEPTH
                    ),
                );
                continue;
            }
            if name.to_string_lossy().starts_with('.') || name == "target" {
                continue;
            }
            if kind.is_symlink() {
                reject(
                    "symlink",
                    format!(
                        "{}:1: symlinks are not supported; replace this entry with a regular file and retry",
                        path.display()
                    ),
                );
            } else if kind.is_dir() {
                subdirs.push(path);
            } else if matches!(extension(&path), Some("rt" | "rs" | "antt"))
                || (name == "BUILD.bazel" && dir != root)
            {
                // Follow a symlink to a file, but never into a directory, so walks cannot loop.
                if !fs::metadata(&path).is_ok_and(|meta| meta.is_file()) {
                    reject(
                        "not_regular_file",
                        format!(
                            "{}:1: expected a regular source file (broken symlink or non-regular entry); fix or remove the symlink or replace it with a regular file",
                            path.display()
                        ),
                    );
                    continue;
                }
                files.push(path);
            } else if kind.is_file() && !(name == "BUILD.bazel" && dir == root) {
                skipped.insert(path.strip_prefix(root).unwrap().to_owned());
            }
        }
        // Visit subdirectories in read_dir order, like the recursive walk did.
        pending.extend(subdirs.into_iter().rev());
    }
    Ok(())
}

fn read_source(path: &Path) -> Result<String, project::SourceError> {
    project::decode_source(fs::read(path).map_err(|error| error.to_string())?)
}

/// Reads a local file or directory. A rejected directory entry is returned
/// beside the remaining input so the caller can report ignored files too.
fn local(
    input: &Path,
    out: &Path,
    skipped: &mut BTreeSet<PathBuf>,
) -> Result<(Input, Option<Failure>), Failure> {
    let kind =
        fs::metadata(input).map_err(|error| Failure(format!("{}: {error}", input.display())))?;
    let mut paths = Vec::new();
    let mut rejection = None;
    if kind.is_dir() {
        check_output_outside(input, out)?;
        collect(input, &mut paths, &mut rejection, skipped)
            .map_err(|error| Failure(format!("{}: {error}", input.display())))?;
    } else if kind.is_file() && matches!(extension(input), Some("rt" | "rs" | "antt")) {
        paths.push(input.to_path_buf());
    } else if kind.is_file()
        && input
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        return Err(Failure(format!(
            "{}: expected a .rt, .rs, .antt file or directory (local .zip archives are not read directly by the CLI; extract the archive first and pass the directory, or import the .zip in the WebAssembly Playground (https://unrattle.pages.dev/playground/; mainland China users may prefer this faster entry, with https://unrattle.online/playground/ and https://wnzai.github.io/unrattle/playground/ as mirrors)",
            input.display()
        )));
    } else {
        return Err(Failure(format!(
            "{}: expected a .rt, .rs, .antt file or directory",
            input.display()
        )));
    }
    let mut files: Vec<SourceFile> = paths
        .into_iter()
        .map(|path| SourceFile {
            text: read_source(&path),
            path: if kind.is_dir() {
                path.strip_prefix(input).unwrap_or(&path).to_path_buf()
            } else {
                PathBuf::from(path.file_name().unwrap_or(path.as_os_str()))
            },
        })
        .collect();
    if kind.is_dir() {
        let mut scan_from = 0usize;
        for _ in 0..16 {
            let extra = project::extra_path_targets_from_sources(&files, scan_from);
            scan_from = files.len();
            let mut added = false;
            for rel in extra {
                let full = input.join(&rel);
                if fs::metadata(&full).is_ok_and(|meta| meta.is_file()) {
                    skipped.remove(&rel);
                    let text = read_source(&full);
                    files.push(SourceFile { text, path: rel });
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
    }
    let package = if kind.is_dir() {
        let name = fs::canonicalize(input).ok();
        project::package_name(
            name.as_deref()
                .and_then(Path::file_name)
                .and_then(|n| n.to_str()),
        )
    } else {
        project::package_name(input.file_stem().and_then(|n| n.to_str()))
    };
    let rejected = rejection.map(|r| {
        Failure::rejected(
            r.code,
            &r.path,
            format!("{}: {}", input.display(), r.message),
        )
    });
    Ok((
        Input {
            directory: kind.is_dir(),
            files,
            build_bazel: kind
                .is_dir()
                .then(|| fs::read_to_string(input.join("BUILD.bazel")).ok())
                .flatten(),
            package,
        },
        rejected,
    ))
}

fn single(name: &str, text: Vec<u8>) -> Input {
    Input {
        directory: false,
        files: vec![SourceFile {
            path: name.into(),
            text: project::decode_source(text),
        }],
        package: project::package_name(Path::new(name).file_stem().and_then(|n| n.to_str())),
        build_bazel: None,
    }
}

fn default_out_for_name(name: &str) -> Result<PathBuf, Failure> {
    let out = PathBuf::from(format!("{name}-rs"));
    if fs::symlink_metadata(&out).is_ok() {
        return Err(Failure(format!(
            "{} already exists; specify another --out directory",
            out.display()
        )));
    }
    Ok(out)
}

fn migrate(
    input: &Path,
    output: Option<PathBuf>,
    mode: Mode,
    action: Option<&str>,
    opts: ConvertOpts,
) -> Result<bool, Failure> {
    let remote = input
        .to_str()
        .filter(|s| s.contains("://"))
        .map(github::parse)
        .transpose()?;

    if remote.is_some() && (opts.offline || update::is_offline_env()) {
        return Err(Failure(
            "offline mode (--offline / UNRATTLE_OFFLINE): cannot fetch remote GitHub URL; pass a local .rt/.rs file or directory instead"
                .into(),
        ));
    }

    if let Some(github::Target::Tree {
        owner,
        repo,
        git_ref,
        subdir,
        default_name,
    }) = remote
    {
        let out = match output {
            Some(out) => {
                ensure_empty_or_new_out(&out)?;
                out
            }
            None => default_out_for_name(&default_name)?,
        };
        prepare_conversion(input, &out)?;
        let tree = github::download_tree(&owner, &repo, &git_ref, &subdir)?;
        return migrate_fetched_tree_with_opts(tree, &default_name, &out, mode, action, opts);
    }

    if let Some(github::Target::Archive {
        owner,
        repo,
        zip_url,
        default_name,
        ..
    }) = remote
    {
        let out = match output {
            Some(out) => {
                ensure_empty_or_new_out(&out)?;
                out
            }
            None => default_out_for_name(&default_name)?,
        };
        prepare_conversion(input, &out)?;
        let temp = github::download_archive_for_repo(&owner, &repo, &zip_url)?;
        let file = temp.open()?;
        let mut archive = ZipArchive::open(file, Limits::default()).map_err(Failure)?;
        return migrate_archive_with_opts(
            &mut archive,
            None,
            &default_name,
            &out,
            mode,
            action,
            opts,
        );
    }

    let (source, remote_file_url) = match &remote {
        Some(github::Target::File { url, filename }) => {
            (Path::new(filename.as_str()), Some(url.as_str()))
        }
        None => (input, None),
        Some(github::Target::Archive { .. } | github::Target::Tree { .. }) => unreachable!(),
    };
    let out = if let Some(out) = output {
        out
    } else {
        let dir = remote_file_url.is_none() && input.is_dir();
        let path = if dir && input.file_name().is_none() {
            fs::canonicalize(input).map_err(|e| Failure(e.to_string()))?
        } else {
            source.to_owned()
        };
        let mut name = if dir {
            path.file_name()
        } else {
            path.file_stem()
        }
        .ok_or_else(|| usage("specify --out"))?
        .to_owned();
        name.push("-rs");
        let out = path.with_file_name(name);
        if fs::symlink_metadata(&out).is_ok() {
            return Err(Failure(format!(
                "{} already exists; specify another --out directory",
                out.display()
            )));
        }
        out
    };
    prepare_conversion(input, &out)?;
    let mut skipped = BTreeSet::new();
    let data = if let Some(url) = remote_file_url {
        single(source.to_str().unwrap(), github::download_file(url)?)
    } else {
        match local(input, &out, &mut skipped)? {
            (data, None) => data,
            (data, Some(mut failure)) => {
                // Nothing is written, but tell scripts which other files the
                // conversion would have left out.
                failure.ignored_files = migrate_with_skips(data, mode, skipped).ignored_files;
                return Err(failure);
            }
        }
    };
    migrate_single_input(data, &out, mode, action, opts, skipped)
}

fn print_convert_json(
    migration: &project::Migration,
    out: &Path,
    mode: Mode,
    cargo_ok: Option<bool>,
) {
    use std::fmt::Write as _;
    let mode_name = match mode {
        Mode::Strict => "strict",
        Mode::Checked => "checked",
        Mode::Audit => "audit",
    };
    let mut json =
        String::with_capacity(768 + migration.summary.len() + migration.entries.len() * 240);
    let _ = write!(json, "{{\"write\":{},\"mode\":", migration.write);
    push_json_quoted(&mut json, mode_name);
    json.push_str(",\"out\":");
    if migration.write {
        push_json_quoted(&mut json, &slash(out));
    } else {
        json.push_str("null");
    }
    json.push_str(",\"cargo_ok\":");
    match cargo_ok {
        Some(ok) => {
            let _ = write!(json, "{ok}");
        }
        None => json.push_str("null"),
    }
    json.push_str(",\"summary\":");
    push_json_quoted(&mut json, &migration.summary);
    let _ = write!(json, ",\"counts\":{:?},\"readiness\":", migration.counts);
    push_migration_readiness_json(&mut json, migration);
    json.push_str(",\"files\":[");
    for (idx, (p, _)) in migration.files.iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        push_json_quoted(&mut json, &project::escape_display_path(&slash(p)));
    }
    json.push_str("],\"extra_files\":[");
    for (idx, (p, _)) in migration.extra_files.iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        push_json_quoted(&mut json, &project::escape_display_path(&slash(p)));
    }
    json.push_str("],\"ignored_files\":[");
    for (idx, item) in migration.ignored_files.iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        json.push_str("{\"path\":");
        push_json_quoted(&mut json, &item.path);
        json.push_str(",\"reason\":");
        push_json_quoted(&mut json, &item.reason);
        json.push('}');
    }
    json.push_str("],\"entries\":");
    push_entries_json(&mut json, &migration.entries);
    json.push('}');
    println!("{json}");
}

fn migrate_with_skips(data: Input, mode: Mode, skipped: BTreeSet<PathBuf>) -> project::Migration {
    let mut migration = project::migrate(data, mode);
    if !skipped.is_empty() {
        migration
            .report
            .push_str("\n## Skipped non-source files\n\n");
        for file in skipped {
            let path = project::escape_display_path(&slash(&file));
            migration
                .report
                .push_str(&format!("    {path}: non-source\n"));
            migration.ignored_files.push(project::IgnoredFile {
                path,
                reason: "non-source".into(),
            });
        }
    }
    migration
}

fn migrate_single_input(
    data: Input,
    out: &Path,
    mode: Mode,
    action: Option<&str>,
    opts: ConvertOpts,
    skipped: BTreeSet<PathBuf>,
) -> Result<bool, Failure> {
    interrupt::check().map_err(|e| out_io_failure(out, e))?;
    let count = skipped.len();
    let migration = migrate_with_skips(data, mode, skipped);
    interrupt::check().map_err(|e| out_io_failure(out, e))?;
    if !opts.json && !opts.quiet {
        if count > 0 {
            let sample = migration
                .ignored_files
                .iter()
                .rev()
                .take(count)
                .map(|item| item.path.as_str())
                .collect::<Vec<_>>();
            eprintln!(
                "{count} non-source file(s) skipped [{}]. If intended as source, rename to end in .rt or .rs (lowercase, ASCII dot).",
                sample.join(", ")
            );
        }
        for line in migration
            .report
            .lines()
            .filter(|line| line.contains("[excluded]"))
        {
            eprintln!(
                "Ignored {line}. Next: use the selected source root or add a module declaration so the file is reachable."
            );
        }
    }
    if !migration.write {
        if opts.json {
            print_convert_json(&migration, out, mode, None);
        } else {
            eprintln!(
                "{}\nNo project written.\nNext: fix the [rejected] file:line items above and retry, or pass --audit to write MIGRATION.md.",
                migration.report
            );
        }
        return Ok(false);
    }
    write_project(
        out,
        mode,
        &migration.report,
        &migration.manifest,
        &migration.files,
        &migration.extra_files,
    )
    .map_err(|error| out_io_failure(out, error))?;
    if mode == Mode::Audit {
        if opts.json {
            print_convert_json(&migration, out, mode, None);
        } else if !opts.quiet {
            let readiness = migration.readiness_counts();
            let report = shell_quote(&slash(&out.join("MIGRATION.md")));
            println!(
                "{} Readiness: {}% ({} blocker(s), {} review item(s)). Wrote {report}.",
                migration.summary,
                readiness.convertible_pct,
                readiness.blocker_items,
                readiness.review_items,
            );
        }
        return Ok(true);
    }
    let mut ok = true;
    let mut status = String::new();
    let mut cargo_ok = None;
    let path = slash(out);
    let shown = shell_quote(&path);
    if let Some(cmd) = action {
        if !check_cargo_available() {
            if opts.json {
                print_convert_json(&migration, out, mode, Some(false));
            } else {
                print_missing_cargo_hint(out, cmd, None);
            }
            return Ok(false);
        }
        ok = if opts.json {
            Command::new("cargo")
                .args([cmd, "--quiet", "--offline"])
                .current_dir(out)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| Failure(format!("Wrote {shown}. cargo {cmd}: {e}")))?
                .success()
        } else {
            Command::new("cargo")
                .args([cmd, "--quiet", "--offline"])
                .current_dir(out)
                .status()
                .map_err(|e| Failure(format!("Wrote {shown}. cargo {cmd}: {e}")))?
                .success()
        };
        cargo_ok = Some(ok);
        status = format!(" cargo {cmd}: {}.", if ok { "OK" } else { "failed" });
    }
    if opts.json {
        print_convert_json(&migration, out, mode, cargo_ok);
        return Ok(ok);
    }
    let report = shell_quote(&slash(&out.join("MIGRATION.md")));
    if !ok && opts.quiet {
        eprintln!("Fix the Cargo errors above, then review {report} before retrying.");
    }
    if !opts.quiet {
        let readiness = migration.readiness_counts();
        let next = if !ok {
            format!(" Next: fix the Cargo errors above, then review {report} before retrying.")
        } else if action == Some("run") {
            format!(" Next: edit in {shown} or review {report}")
        } else {
            format!(" Next: cd {shown} && cargo run")
        };
        let breakdown = if readiness.degraded_items > 0 {
            format!(
                "{}% ready, {} degraded contract(s) [runtime-only], {} review item(s)",
                readiness.convertible_pct,
                readiness.degraded_items,
                readiness.semantic_review_items,
            )
        } else {
            format!(
                "{}% ready, {} review item(s)",
                readiness.convertible_pct, readiness.review_items,
            )
        };
        let summary = format!(
            "{} file(s) converted ({breakdown}). Wrote {shown}.{status}{next}",
            migration.files.len(),
        );
        if action.is_some() {
            eprintln!("{summary}");
        } else {
            println!("{summary}");
        }
    }
    Ok(ok)
}

// ---------- Remote GitHub tree / ZIP archive crate discovery & batch conversion ----------

trait SourceTree {
    fn paths(&self) -> Vec<String>;
    fn contains(&self, path: &str) -> bool;
    fn read_utf8(&mut self, path: &str) -> Result<String, project::SourceError>;
}

struct ZipSource<'a, R: Read + Seek> {
    archive: &'a mut ZipArchive<R>,
    index_map: BTreeMap<String, usize>,
}

impl<R: Read + Seek> SourceTree for ZipSource<'_, R> {
    fn paths(&self) -> Vec<String> {
        self.index_map.keys().cloned().collect()
    }

    fn contains(&self, path: &str) -> bool {
        self.index_map.contains_key(path)
    }

    fn read_utf8(&mut self, path: &str) -> Result<String, project::SourceError> {
        let Some(&idx) = self.index_map.get(path) else {
            return Err("file not found in archive".to_owned().into());
        };
        read_archive_utf8(self.archive, idx)
    }
}

struct MemorySource {
    files: BTreeMap<String, Vec<u8>>,
}

impl SourceTree for MemorySource {
    fn paths(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    fn contains(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    fn read_utf8(&mut self, path: &str) -> Result<String, project::SourceError> {
        let Some(bytes) = self.files.get(path) else {
            return Err("file not found in downloaded tree".to_owned().into());
        };
        project::decode_source(bytes.clone())
    }
}

fn has_hidden_or_target(rel: &str) -> bool {
    github::has_hidden_or_target(rel)
}

fn build_bazel_has_rattle_rule(text: &str) -> bool {
    const RULES: [&str; 4] = [
        "rattle_binary",
        "rattle_library",
        "program_test",
        "rattle_test",
    ];
    for line in text.lines() {
        let code = line.split('#').next().unwrap_or("");
        for rule in RULES {
            let mut rest = code;
            while let Some(idx) = rest.find(rule) {
                let before_ok = idx == 0
                    || !rest.as_bytes()[idx - 1].is_ascii_alphanumeric()
                        && rest.as_bytes()[idx - 1] != b'_';
                let after = &rest[idx + rule.len()..];
                if before_ok && after.trim_start().starts_with('(') {
                    return true;
                }
                rest = after;
            }
        }
    }
    false
}

fn strip_archive_root(entries: &[zip_read::ZipEntry]) -> Option<String> {
    let mut visible = entries
        .iter()
        .filter(|e| !has_hidden_or_target(e.name.trim_end_matches('/')));
    let first = visible.next()?;
    let prefix = first.name.split('/').next()?;
    if prefix == "src" {
        return None;
    }
    let with_slash = format!("{prefix}/");
    if (first.name == prefix || first.name.starts_with(&with_slash))
        && visible.all(|e| e.name == prefix || e.name.starts_with(&with_slash))
    {
        Some(with_slash)
    } else {
        None
    }
}

fn read_archive_utf8<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
) -> Result<String, project::SourceError> {
    let bytes = archive.read_entry(index)?;
    project::decode_source(bytes)
}

fn build_crate_input_from_source<S: SourceTree>(
    source: &mut S,
    all_paths: &[String],
    crate_dir: &str,
    package: String,
    other_crates: &BTreeSet<String>,
) -> Result<Input, Failure> {
    let prefix = if crate_dir.is_empty() {
        String::new()
    } else {
        format!("{crate_dir}/")
    };

    // Direct nested library crates (`<child>/src/lib.{rt,rs}`) are included so
    // `project::migrate` can lower them into Cargo path dependencies.
    let mut direct_nested_libs: BTreeSet<String> = BTreeSet::new();
    for path in all_paths {
        let Some(rel) = path.strip_prefix(&prefix) else {
            continue;
        };
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() == 3 && parts[1] == "src" && matches!(parts[2], "lib.rt" | "lib.rs") {
            direct_nested_libs.insert(parts[0].to_owned());
        }
    }

    let mut build_bazel = None;
    let mut files: Vec<SourceFile> = Vec::new();
    let mut included_paths: BTreeSet<String> = BTreeSet::new();

    for full_path in all_paths {
        let Some(rel) = full_path.strip_prefix(&prefix) else {
            continue;
        };
        // Skip files belonging to another discovered sub-crate unless it is a
        // direct nested library crate.
        let mut in_other_crate = false;
        let mut cursor = rel;
        while let Some((parent, _)) = cursor.rsplit_once('/') {
            let candidate = if crate_dir.is_empty() {
                parent.to_owned()
            } else {
                format!("{crate_dir}/{parent}")
            };
            if candidate != crate_dir && other_crates.contains(&candidate) {
                let first_seg = parent.split('/').next().unwrap_or("");
                if !(parent == first_seg && direct_nested_libs.contains(first_seg)) {
                    in_other_crate = true;
                    break;
                }
            }
            cursor = parent;
        }
        if in_other_crate {
            continue;
        }

        if rel == "BUILD.bazel" {
            build_bazel = source.read_utf8(full_path).ok();
            continue;
        }
        let rel_path = Path::new(rel);
        let is_source = matches!(extension(rel_path), Some("rt" | "rs" | "antt"))
            || rel.ends_with("/BUILD.bazel");
        if !is_source {
            continue;
        }
        let text = if extension(rel_path) == Some("antt") {
            // `project::migrate` reports AnTT proof files by path without reading
            // their contents; avoid decompressing large proof trees from ZIP archives.
            Ok(String::new())
        } else {
            source.read_utf8(full_path)
        };
        files.push(SourceFile {
            path: PathBuf::from(rel),
            text,
        });
        included_paths.insert(rel.to_owned());
    }

    // Load local non-.rs targets referenced via `#[path = "..."]` in `.rs` files.
    let mut scan_from = 0usize;
    for _ in 0..16 {
        let extra = project::extra_path_targets_from_sources(&files, scan_from);
        scan_from = files.len();
        let mut added = false;
        for rel in extra {
            let rel_str = slash(&rel);
            if included_paths.contains(&rel_str) {
                continue;
            }
            let full = format!("{prefix}{rel_str}");
            if source.contains(&full) {
                let text = source.read_utf8(&full);
                files.push(SourceFile { path: rel, text });
                included_paths.insert(rel_str);
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    Ok(Input {
        directory: true,
        files,
        build_bazel,
        package,
    })
}

fn is_storage_full(error: &io::Error) -> bool {
    if error.kind() == io::ErrorKind::StorageFull {
        return true;
    }
    #[cfg(unix)]
    if error.raw_os_error() == Some(28) {
        return true;
    }
    #[cfg(windows)]
    if error.raw_os_error() == Some(112) {
        return true;
    }
    false
}

fn out_io_failure(path: &Path, error: io::Error) -> Failure {
    if matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    ) {
        Failure(format!(
            "{}: {error}; check directory permissions or choose a writable --out path",
            path.display()
        ))
    } else if is_storage_full(&error) {
        Failure(format!(
            "{}: {error}; free disk space or choose a --out path on another filesystem (no partial output was kept)",
            path.display()
        ))
    } else {
        Failure(format!("{}: {error}", path.display()))
    }
}

fn ensure_empty_or_new_out(out: &Path) -> Result<(), Failure> {
    match fs::symlink_metadata(out) {
        Ok(meta) if meta.is_dir() => {
            let mut entries = fs::read_dir(out).map_err(|e| out_io_failure(out, e))?;
            if entries.next().is_some() {
                return Err(Failure(format!(
                    "{}: output already exists and is not an empty directory; choose a new --out path or remove it yourself (UnRattle never overwrites files)",
                    out.display()
                )));
            }
            if meta.permissions().readonly() {
                return Err(out_io_failure(
                    out,
                    io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "output directory is read-only",
                    ),
                ));
            }
            Ok(())
        }
        Ok(_) => Err(Failure(format!(
            "{}: output already exists and is not an empty directory; choose a new --out path or remove it yourself (UnRattle never overwrites files)",
            out.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(out_io_failure(out, e)),
    }
}

const STAGE_MARKER: &str = ".unrattle-stage";
const STAGE_SIGNATURE: &[u8] = b"UnRattle staging\n";

fn stage_pid(name: &str) -> Option<u32> {
    let (pid, index) = name.strip_prefix(".unrattle-")?.split_once('-')?;
    let pid = pid.parse::<u32>().ok()?;
    let index = index.parse::<u8>().ok()?;
    (pid > 0 && index < 100 && name == format!(".unrattle-{pid}-{index}")).then_some(pid)
}

fn has_stage_signature(path: &Path, prefix: &[u8]) -> bool {
    if !fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let mut buf = vec![0; prefix.len()];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_ok()
        && buf == prefix
}

fn stage_contents(path: &Path) -> bool {
    if has_stage_signature(&path.join(STAGE_MARKER), STAGE_SIGNATURE) {
        return true;
    }
    // Before markers, v0.6.31 wrote MIGRATION.md first. If anything else
    // appears alongside the generated project, leave the directory alone.
    let Ok(mut entries) = fs::read_dir(path) else {
        return false;
    };
    let Some(first) = entries.next() else {
        return true;
    };
    std::iter::once(first).chain(entries).all(|entry| {
        entry.is_ok_and(|entry| {
            matches!(
                entry.file_name().to_str(),
                Some("MIGRATION.md" | "Cargo.toml" | "src")
            )
        })
    }) && has_stage_signature(&path.join("MIGRATION.md"), b"# UnRattle migration\n")
}

// Keep the ownership proof until all other entries are gone. A second
// interrupt can stop a recursive deletion at any point, including on retry.
fn remove_stage(path: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let last = if path.join(STAGE_MARKER).is_file() {
        STAGE_MARKER
    } else {
        "MIGRATION.md" // pre-marker projects
    };
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_name() == last {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    match fs::remove_file(path.join(last)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    fs::remove_dir(path)
}

fn prepare_conversion(input: &Path, out: &Path) -> Result<(), Failure> {
    interrupt::install(out).map_err(|e| Failure(format!("cannot handle cancellation: {e}")))?;
    github::clean_stale_downloads(input, out);
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let Ok(entries) = fs::read_dir(parent) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(stage_pid) else {
            continue;
        };
        if Some(name.as_os_str()) == out.file_name()
            || !entry.file_type().is_ok_and(|ty| ty.is_dir())
            || !interrupt::definitely_dead(pid)
        {
            continue;
        }
        let path = entry.path();
        let Ok(candidate) = fs::canonicalize(&path) else {
            continue;
        };
        if fs::canonicalize(input)
            .is_ok_and(|src| src.starts_with(&candidate) || candidate.starts_with(src))
            || env::current_dir().is_ok_and(|cwd| cwd.starts_with(&candidate))
            || fs::canonicalize(out).is_ok_and(|dest| dest.starts_with(&candidate))
            || !stage_contents(&path)
        {
            continue;
        }
        match remove_stage(&path) {
            Ok(()) => eprintln!("已清理过期暂存目录 {}", path.display()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("无法清理暂存目录 {}: {e}", path.display()),
        }
    }
    Ok(())
}

struct StageDirGuard {
    stage: Option<PathBuf>,
    target: PathBuf,
}

impl StageDirGuard {
    fn new(out: &Path) -> io::Result<Self> {
        interrupt::check()?;
        let parent = out
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let name = out
            .file_name()
            .ok_or_else(|| io::Error::other("output must name a directory"))?;
        fs::create_dir_all(parent)?;
        let target = parent.join(name);
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.is_dir() && fs::read_dir(&target)?.next().is_none() => {
                if meta.permissions().readonly() {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "output directory is read-only",
                    ));
                }
            }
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
        let guard = Self {
            stage: Some(stage),
            target: out.to_owned(),
        };
        // A forced exit between creation and the signature write would
        // otherwise leave a nonempty, unrecognizable directory.
        interrupt::updating(|| {
            fs::File::create_new(guard.path().join(STAGE_MARKER))?.write_all(STAGE_SIGNATURE)
        })?;
        Ok(guard)
    }

    fn path(&self) -> &Path {
        self.stage.as_deref().expect("staging directory active")
    }

    fn commit(mut self) -> io::Result<()> {
        interrupt::check()?;
        fs::remove_file(self.path().join(STAGE_MARKER))?;
        let stage = self.stage.take().expect("staging directory active");
        let res = fs::rename(&stage, &self.target);
        if let Err(err) = res {
            if let Ok(mut marker) = fs::File::create_new(stage.join(STAGE_MARKER)) {
                let _ = marker.write_all(STAGE_SIGNATURE);
            }
            let _ = remove_stage(&stage);
            let conflict = matches!(
                err.kind(),
                io::ErrorKind::AlreadyExists
                    | io::ErrorKind::DirectoryNotEmpty
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::IsADirectory
            ) || (err.kind() == io::ErrorKind::PermissionDenied
                && fs::symlink_metadata(&self.target).is_ok_and(|meta| {
                    !meta.is_dir()
                        || fs::read_dir(&self.target)
                            .ok()
                            .and_then(|mut entries| entries.next())
                            .is_some()
                }));
            if conflict {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "output already exists and is not an empty directory (possibly written by another process); choose a new --out path or remove it yourself (UnRattle never overwrites files)",
                ));
            }
            return Err(err);
        }
        interrupt::published(&self.target);
        Ok(())
    }
}

impl Drop for StageDirGuard {
    fn drop(&mut self) {
        if let Some(stage) = self.stage.take() {
            let _ = remove_stage(&stage);
        }
    }
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir();
        for _ in 0..100 {
            let path = base.join(format!(
                "{prefix}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("cannot allocate temporary directory"))
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn first_blocker_summary(migration: &project::Migration) -> String {
    if let Some(entry) = migration.entries.iter().find(|e| e.label == "rejected") {
        let line = entry.line.unwrap_or(1);
        return match entry.col {
            Some(col) => format!("{}:{}:{}: {}", entry.file, line, col, entry.message),
            None => format!("{}:{}: {}", entry.file, line, entry.message),
        };
    }
    for line in migration.report.lines() {
        let trimmed = line.trim();
        if trimmed.ends_with("[rejected]") {
            return trimmed
                .strip_suffix("[rejected]")
                .unwrap_or(trimmed)
                .trim()
                .to_owned();
        }
    }
    "blocked".to_owned()
}

fn resolve_in_archive_symlink(link_path: &str, target: &str) -> Option<String> {
    github::resolve_relative_symlink(link_path, target)
}

#[cfg(test)]
pub(crate) fn migrate_fetched_tree(
    tree: github::FetchedTree,
    default_name: &str,
    out: &Path,
    mode: Mode,
    action: Option<&str>,
) -> Result<bool, Failure> {
    migrate_fetched_tree_with_opts(
        tree,
        default_name,
        out,
        mode,
        action,
        ConvertOpts::default(),
    )
}

fn migrate_fetched_tree_with_opts(
    tree: github::FetchedTree,
    default_name: &str,
    out: &Path,
    mode: Mode,
    action: Option<&str>,
    opts: ConvertOpts,
) -> Result<bool, Failure> {
    if tree.files.is_empty() {
        return Err(Failure("no source files found in GitHub directory".into()));
    }
    let mut source = MemorySource { files: tree.files };
    migrate_source_tree(&mut source, default_name, out, mode, action, opts)
}

#[cfg(test)]
pub(crate) fn migrate_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    subdir: Option<&str>,
    default_name: &str,
    out: &Path,
    mode: Mode,
    action: Option<&str>,
) -> Result<bool, Failure> {
    migrate_archive_with_opts(
        archive,
        subdir,
        default_name,
        out,
        mode,
        action,
        ConvertOpts::default(),
    )
}

fn migrate_archive_with_opts<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    subdir: Option<&str>,
    default_name: &str,
    out: &Path,
    mode: Mode,
    action: Option<&str>,
    opts: ConvertOpts,
) -> Result<bool, Failure> {
    let root_prefix = strip_archive_root(archive.entries()).unwrap_or_default();
    let subdir_prefix = subdir.map(|s| format!("{}/", s.trim_matches('/')));

    // Index all regular files in the archive so safe in-archive relative symlinks
    // (such as `first_programs/generic_search_tree/src/main.rt`) can resolve without
    // ever touching the host filesystem or escaping the archive root.
    let mut all_regular: BTreeMap<String, usize> = BTreeMap::new();
    let mut candidate_symlinks: Vec<(String, String, usize)> = Vec::new();
    let mut index_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut matched_any = false;

    for (idx, entry) in archive.entries().iter().enumerate() {
        let stripped = entry
            .name
            .strip_prefix(&root_prefix)
            .unwrap_or(entry.name.as_str());
        if stripped.is_empty() || entry.is_dir {
            continue;
        }
        if entry.is_symlink {
            return Err(Failure::rejected(
                "symlink",
                stripped,
                format!(
                    "ZIP entry '{stripped}' is a symlink, which is not supported; replace it with a regular file and re-pack the archive"
                ),
            ));
        }
        all_regular.insert(stripped.to_owned(), idx);
        let rel = if let Some(sub) = &subdir_prefix {
            if let Some(rest) = stripped.strip_prefix(sub.as_str()) {
                matched_any = true;
                rest
            } else if stripped.trim_end_matches('/') == sub.trim_end_matches('/') {
                matched_any = true;
                continue;
            } else {
                continue;
            }
        } else {
            matched_any = true;
            stripped
        };
        if rel.is_empty() || has_hidden_or_target(rel) {
            continue;
        }
        if entry.is_symlink {
            candidate_symlinks.push((stripped.to_owned(), rel.to_owned(), idx));
        } else {
            index_map.insert(rel.to_owned(), idx);
        }
    }

    for (full_link, rel, idx) in candidate_symlinks {
        if let Ok(target) = archive.read_symlink_target(idx)
            && let Some(resolved) = resolve_in_archive_symlink(&full_link, target.trim())
            && !has_hidden_or_target(&resolved)
            && let Some(&target_idx) = all_regular.get(&resolved)
        {
            index_map.insert(rel, target_idx);
        }
    }

    if let Some(sub) = subdir
        && !matched_any
    {
        return Err(Failure(format!(
            "directory '{sub}' not found in GitHub archive"
        )));
    }
    if index_map.is_empty() {
        return Err(Failure("no source files found in GitHub archive".into()));
    }

    let mut source = ZipSource { archive, index_map };
    migrate_source_tree(&mut source, default_name, out, mode, action, opts)
}

fn migrate_source_tree<S: SourceTree>(
    source: &mut S,
    default_name: &str,
    out: &Path,
    mode: Mode,
    action: Option<&str>,
    opts: ConvertOpts,
) -> Result<bool, Failure> {
    let all_paths = source.paths();

    // Check whether the requested root directory is itself a single crate.
    let root_has_conventional = [
        "src/main.rt",
        "src/lib.rt",
        "src/main.rs",
        "src/lib.rs",
        "main.rt",
        "lib.rt",
        "main.rs",
        "lib.rs",
    ]
    .iter()
    .any(|p| source.contains(p));

    let root_has_bazel_rule = source
        .contains("BUILD.bazel")
        .then(|| source.read_utf8("BUILD.bazel").ok())
        .flatten()
        .is_some_and(|text| build_bazel_has_rattle_rule(&text));

    let top_level_sources: Vec<&String> = all_paths
        .iter()
        .filter(|p| {
            !p.contains('/') && matches!(extension(Path::new(p.as_str())), Some("rt" | "rs"))
        })
        .collect();

    // Discover Rattle crate directories across the tree.
    let mut crate_dirs: BTreeSet<String> = BTreeSet::new();
    let mut dirs_with_sources: BTreeSet<String> = BTreeSet::new();
    let mut bazel_entries: Vec<(String, String)> = Vec::new();
    for path in &all_paths {
        if matches!(extension(Path::new(path.as_str())), Some("rt" | "rs")) {
            if let Some((parent, _)) = path.rsplit_once("/src/") {
                dirs_with_sources.insert(parent.to_owned());
            } else if path.starts_with("src/") {
                dirs_with_sources.insert(String::new());
            } else if let Some((parent, _)) = path.rsplit_once('/') {
                dirs_with_sources.insert(parent.to_owned());
            } else {
                dirs_with_sources.insert(String::new());
            }
        }
        if path == "src/main.rt" || path == "src/lib.rt" {
            crate_dirs.insert(String::new());
        } else if let Some(dir) = path
            .strip_suffix("/src/main.rt")
            .or_else(|| path.strip_suffix("/src/lib.rt"))
        {
            crate_dirs.insert(dir.to_owned());
        }
        if path == "BUILD.bazel" {
            bazel_entries.push((String::new(), path.clone()));
        } else if let Some(dir) = path.strip_suffix("/BUILD.bazel") {
            bazel_entries.push((dir.to_owned(), path.clone()));
        }
    }
    for (dir, bazel_path) in bazel_entries {
        if crate_dirs.contains(&dir) || !dirs_with_sources.contains(&dir) {
            continue;
        }
        if let Ok(text) = source.read_utf8(&bazel_path)
            && build_bazel_has_rattle_rule(&text)
        {
            crate_dirs.insert(dir);
        }
    }

    let root_is_single_crate = root_has_conventional
        || (root_has_bazel_rule && dirs_with_sources.contains(""))
        || (top_level_sources.len() == 1 && crate_dirs.is_empty());

    if root_is_single_crate {
        let package = project::package_name(Some(default_name));
        let empty = BTreeSet::new();
        let data = build_crate_input_from_source(source, &all_paths, "", package, &empty)?;
        return migrate_single_input(data, out, mode, action, opts, BTreeSet::new());
    }

    // Multi-crate repository / directory batch conversion.
    if action == Some("run") {
        return Err(Failure(
            "--run requires a single crate (e.g. a /tree/<ref>/<crate-dir> URL); use --check to compile-check a multi-crate repository"
                .into(),
        ));
    }
    if crate_dirs.is_empty() {
        return Err(Failure(
            "no Rattle crates found in GitHub source (expected BUILD.bazel with rattle_binary/rattle_library or src/main.rt / src/lib.rt)"
                .into(),
        ));
    }

    ensure_empty_or_new_out(out)?;

    let cargo_wanted = action == Some("check") && mode != Mode::Audit;
    let cargo_available = if cargo_wanted {
        check_cargo_available()
    } else {
        false
    };
    let shared_target = if cargo_available {
        Some(
            TempDirGuard::new("unrattle-cargo-target")
                .map_err(|e| Failure(format!("cannot create temporary Cargo target dir: {e}")))?,
        )
    } else {
        None
    };

    let mut total = 0usize;
    let mut converted = 0usize;
    let mut blocked = 0usize;
    let mut audit_ok = 0usize;
    let mut audit_blocked = 0usize;
    let mut checked_ok = 0usize;
    let mut checked_fail = 0usize;
    let mut first_converted_dir: Option<String> = None;
    let mut summary_md = String::from("# UnRattle Batch Migration Summary\n\n");
    let mut stage_guard: Option<StageDirGuard> = None;
    let mut json_crates: Vec<BatchCrateJson> = Vec::new();
    let emit_text = !opts.quiet && !opts.json;

    for crate_dir in &crate_dirs {
        interrupt::check().map_err(|e| out_io_failure(out, e))?;
        total += 1;
        let label = if crate_dir.is_empty() {
            default_name
        } else {
            crate_dir.as_str()
        };
        let pkg_hint = crate_dir.rsplit('/').next().unwrap_or(default_name);
        let package = project::package_name(Some(pkg_hint));
        let data =
            build_crate_input_from_source(source, &all_paths, crate_dir, package, &crate_dirs)?;
        let migration = project::migrate(data, mode);

        let mut record_status = "blocked";
        let mut record_cargo_ok: Option<bool> = None;
        let mut record_blocker: Option<String> = None;

        if migration.write {
            if stage_guard.is_none() {
                stage_guard = Some(StageDirGuard::new(out).map_err(|e| out_io_failure(out, e))?);
            }
            let stage_root = stage_guard.as_ref().unwrap().path();
            let crate_out = if crate_dir.is_empty() {
                stage_root.to_path_buf()
            } else {
                stage_root.join(crate_dir)
            };
            write_project(
                &crate_out,
                mode,
                &migration.report,
                &migration.manifest,
                &migration.files,
                &migration.extra_files,
            )
            .map_err(|e| out_io_failure(out, e))?;

            converted += 1;
            if first_converted_dir.is_none() {
                first_converted_dir = Some(crate_dir.clone());
            }

            if cargo_available {
                let target_dir = &shared_target.as_ref().unwrap().0;
                interrupt::check().map_err(|e| out_io_failure(out, e))?;
                let status = Command::new("cargo")
                    .args(["check", "--quiet", "--offline"])
                    .env("CARGO_TARGET_DIR", target_dir)
                    .current_dir(&crate_out)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .output()
                    .map_err(|e| Failure(format!("cargo check failed for {label}: {e}")))?;
                if status.status.success() {
                    checked_ok += 1;
                    record_status = "ok";
                    record_cargo_ok = Some(true);
                    let line = format!(
                        "ok       {label} ({} file(s), cargo check OK)",
                        migration.files.len()
                    );
                    if emit_text {
                        println!("{line}");
                    }
                    summary_md.push_str(&format!("- `{line}`\n"));
                } else {
                    checked_fail += 1;
                    record_status = "fail";
                    record_cargo_ok = Some(false);
                    let err_snippet = String::from_utf8_lossy(&status.stderr)
                        .lines()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("cargo check failed")
                        .trim()
                        .to_owned();
                    let line = format!("fail     {label} — cargo check: {err_snippet}");
                    record_blocker = Some(err_snippet);
                    if emit_text {
                        println!("{line}");
                    }
                    summary_md.push_str(&format!("- `{line}`\n"));
                }
            } else if mode == Mode::Audit {
                let status_str = if migration.counts[1] == 0
                    && migration.counts[2] == 0
                    && migration.counts[3] == 0
                {
                    audit_ok += 1;
                    record_status = "audit-ok";
                    format!("audit-ok {label} ({} file(s))", migration.counts[0])
                } else {
                    audit_blocked += 1;
                    record_status = "audit";
                    let reason = first_blocker_summary(&migration);
                    record_blocker = Some(reason.clone());
                    format!("audit    {label} — {reason}")
                };
                if emit_text {
                    println!("{status_str}");
                }
                summary_md.push_str(&format!("- `{status_str}`\n"));
            } else {
                record_status = "ok";
                let line = format!("ok       {label} ({} file(s))", migration.files.len());
                if emit_text {
                    println!("{line}");
                }
                summary_md.push_str(&format!("- `{line}`\n"));
            }
        } else {
            blocked += 1;
            let reason = first_blocker_summary(&migration);
            record_blocker = Some(reason.clone());
            let line = format!("blocked  {label} — {reason}");
            if emit_text {
                println!("{line}");
            }
            summary_md.push_str(&format!("- `{line}`\n"));
        }

        if opts.json {
            json_crates.push(BatchCrateJson {
                label: label.to_owned(),
                status: record_status,
                cargo_ok: record_cargo_ok,
                first_blocker: record_blocker,
                migration,
            });
        }
    }

    let footer = if mode == Mode::Audit {
        format!(
            "Summary: {total}/{total} crate(s) audited ({audit_ok} convertible, {audit_blocked} blocked; MIGRATION.md only)."
        )
    } else if cargo_available {
        format!(
            "Summary: {converted}/{total} crate(s) converted ({blocked} blocked), {checked_ok}/{converted} cargo check OK ({checked_fail} failed)."
        )
    } else {
        format!("Summary: {converted}/{total} crate(s) converted ({blocked} blocked).")
    };

    let out_created = stage_guard.is_some();
    if let Some(stage) = stage_guard {
        summary_md.push_str(&format!("\n{footer}\n"));
        fs::write(stage.path().join("MIGRATION-SUMMARY.md"), &summary_md)
            .map_err(|e| out_io_failure(out, e))?;
        stage.commit().map_err(|e| out_io_failure(out, e))?;
        if emit_text {
            println!("{footer} Wrote {}.", shell_quote(&slash(out)));
        }
    } else if emit_text {
        println!("{footer} No projects written.");
    }

    let cargo_missing = cargo_wanted && !cargo_available && out_created;
    if opts.json {
        let json = format_batch_json(
            mode,
            out_created.then_some(out),
            total,
            converted,
            blocked,
            audit_ok,
            audit_blocked,
            checked_ok,
            checked_fail,
            cargo_missing,
            &footer,
            &json_crates,
        );
        println!("{json}");
    }

    if cargo_missing {
        if !opts.json {
            print_missing_cargo_hint(out, "check", first_converted_dir.as_deref());
        }
        return Ok(false);
    }

    if mode == Mode::Audit {
        Ok(true)
    } else {
        Ok(converted > 0 && checked_fail == 0)
    }
}

struct BatchCrateJson {
    label: String,
    status: &'static str,
    cargo_ok: Option<bool>,
    first_blocker: Option<String>,
    migration: project::Migration,
}

#[allow(clippy::too_many_arguments)]
fn format_batch_json(
    mode: Mode,
    out: Option<&Path>,
    total: usize,
    converted: usize,
    blocked: usize,
    audit_ok: usize,
    audit_blocked: usize,
    checked_ok: usize,
    checked_fail: usize,
    cargo_missing: bool,
    summary: &str,
    crates: &[BatchCrateJson],
) -> String {
    use std::fmt::Write as _;
    let mode_name = match mode {
        Mode::Strict => "strict",
        Mode::Checked => "checked",
        Mode::Audit => "audit",
    };
    let mut json = String::with_capacity(512 + crates.len() * 512);
    json.push_str("{\"batch\":true,\"mode\":");
    push_json_quoted(&mut json, mode_name);
    json.push_str(",\"out\":");
    match out {
        Some(dir) => push_json_quoted(&mut json, &slash(dir)),
        None => json.push_str("null"),
    }
    let _ = write!(
        json,
        ",\"total_crates\":{total},\"converted_crates\":{converted},\"blocked_crates\":{blocked},\"audit_ok_crates\":{audit_ok},\"audit_blocked_crates\":{audit_blocked},\"cargo_checked_ok\":{checked_ok},\"cargo_checked_failed\":{checked_fail},\"cargo_missing\":{cargo_missing},\"summary\":"
    );
    push_json_quoted(&mut json, summary);
    json.push_str(",\"crates\":[");
    for (idx, item) in crates.iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        json.push_str("{\"crate\":");
        push_json_quoted(&mut json, &item.label);
        json.push_str(",\"status\":");
        push_json_quoted(&mut json, item.status);
        let _ = write!(json, ",\"write\":{},\"cargo_ok\":", item.migration.write);
        match item.cargo_ok {
            Some(ok) => {
                let _ = write!(json, "{ok}");
            }
            None => json.push_str("null"),
        }
        json.push_str(",\"first_blocker\":");
        match &item.first_blocker {
            Some(reason) => push_json_quoted(&mut json, reason),
            None => json.push_str("null"),
        }
        let _ = write!(
            json,
            ",\"counts\":{:?},\"readiness\":",
            item.migration.counts
        );
        push_migration_readiness_json(&mut json, &item.migration);
        json.push_str(",\"ignored_files\":[");
        for (idx, ignored) in item.migration.ignored_files.iter().enumerate() {
            if idx > 0 {
                json.push(',');
            }
            json.push_str("{\"path\":");
            push_json_quoted(&mut json, &ignored.path);
            json.push_str(",\"reason\":");
            push_json_quoted(&mut json, &ignored.reason);
            json.push('}');
        }
        json.push_str("],\"entries\":");
        push_entries_json(&mut json, &item.migration.entries);
        json.push('}');
    }
    json.push_str("]}");
    json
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
    extra_files: &[(PathBuf, String)],
) -> io::Result<()> {
    let stage = StageDirGuard::new(out)?;
    fs::write(stage.path().join("MIGRATION.md"), report)?;
    if mode != Mode::Audit {
        fs::write(stage.path().join("Cargo.toml"), manifest)?;
        let src_root = stage.path().join("src");
        let mut created_dirs: BTreeSet<PathBuf> = BTreeSet::new();
        for (relative, _) in files {
            interrupt::check()?;
            let parent = src_root.join(relative.parent().expect("target is under src"));
            if !created_dirs.contains(&parent) {
                fs::create_dir_all(&parent)?;
                created_dirs.insert(parent);
            }
        }
        // Keep exclusive creation and commit only after every writer has joined.
        // Limit concurrency on small projects and return errors in source order.
        let write = |chunk: &[(PathBuf, String)]| -> io::Result<()> {
            for (relative, rust) in chunk {
                interrupt::check()?;
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(src_root.join(relative))?
                    .write_all(rust.as_bytes())?;
            }
            Ok(())
        };
        if files.len() < 32 {
            write(files)?;
        } else {
            let workers = std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(4);
            std::thread::scope(|scope| -> io::Result<()> {
                let mut chunks = files.chunks(files.len().div_ceil(workers));
                let first = chunks.next().unwrap();
                let handles: Vec<_> = chunks
                    .map(|chunk| {
                        std::thread::Builder::new().spawn_scoped(scope, move || write(chunk))
                    })
                    .collect::<io::Result<_>>()?;
                let mut result = write(first);
                for handle in handles {
                    result = result.and(handle.join().expect("source writer panicked"));
                }
                result
            })?;
        }
        for (relative, content) in extra_files {
            interrupt::check()?;
            let target = stage.path().join(relative);
            if let Some(parent) = target.parent()
                && !created_dirs.contains(parent)
            {
                fs::create_dir_all(parent)?;
                created_dirs.insert(parent.to_path_buf());
            }
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target)?
                .write_all(content.as_bytes())?;
        }
    }
    stage.commit()
}

const EXAMPLE: &[(&str, &str)] = &[
    ("src/main.rt", include_str!("example/main.rt")),
    ("src/shapes.rt", include_str!("example/shapes.rt")),
];

fn new_example(dir: &Path) -> Result<(), Failure> {
    let fail = |error: io::Error| {
        if matches!(
            error.kind(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
        ) {
            Failure(format!(
                "{}: {error}; check directory permissions or choose a writable path",
                dir.display()
            ))
        } else if is_storage_full(&error) {
            Failure(format!(
                "{}: {error}; free disk space or choose a path on another filesystem (no partial output was kept)",
                dir.display()
            ))
        } else {
            Failure(format!("{}: {error}", dir.display()))
        }
    };
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => {
            if fs::read_dir(dir).map_err(fail)?.next().is_some() {
                return Err(Failure(format!(
                    "{}: directory is not empty; choose a new path (UnRattle never overwrites files)",
                    dir.display()
                )));
            }
            if meta.permissions().readonly() {
                return Err(fail(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "directory is read-only",
                )));
            }
        }
        Ok(_) => {
            return Err(Failure(format!(
                "{}: directory is not empty; choose a new path (UnRattle never overwrites files)",
                dir.display()
            )));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(fail(error)),
    }
    let stage = StageDirGuard::new(dir).map_err(fail)?;
    for (relative, text) in EXAMPLE {
        let path = stage.path().join(relative);
        fs::create_dir_all(path.parent().expect("example files are under src")).map_err(fail)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(fail)?;
    }
    stage.commit().map_err(fail)?;
    let shown = slash(dir);
    let quoted = shell_quote(&shown);
    let quoted_src = shell_quote(&format!("{}/", slash(&dir.join("src"))));
    println!("Wrote an example Rattle crate to {quoted_src}. Next:");
    println!("  unrattle convert {quoted} --run");
    Ok(())
}

#[cfg(test)]
mod archive_tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn batch_archive_discovers_rattle_crates_and_reports_blockers() {
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "rattle-main/examples/good_bin/BUILD.bazel",
                b"rattle_binary(\n    name = \"good_bin\",\n    deps = [\"//library/std\"],\n)\n",
            ),
            (
                "rattle-main/examples/good_bin/src/main.rt",
                b"#![dialect(Rust)]\nfn main() { println!(\"hello\"); }\n",
            ),
            (
                "rattle-main/examples/good_lib/src/lib.rt",
                b"#![dialect(Rust)]\npub fn add(a: u32, b: u32) -> u32 { a + b }\n",
            ),
            (
                "rattle-main/examples/blocked_crate/src/main.rt",
                b"#![dialect(Rust)]\n#[total]\nfn main() {}\n",
            ),
            ("rattle-main/docs/README.md", b"# ignored\n"),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        let tmp = TempDirGuard::new("unrattle-batch-test").unwrap();
        let out = tmp.0.join("out");
        let ok = migrate_archive(
            &mut archive,
            Some("examples"),
            "examples",
            &out,
            Mode::Strict,
            None,
        )
        .unwrap();
        assert!(ok);
        assert!(out.join("good_bin/Cargo.toml").is_file());
        assert!(out.join("good_lib/Cargo.toml").is_file());
        assert!(!out.join("blocked_crate").exists());
        let summary = fs::read_to_string(out.join("MIGRATION-SUMMARY.md")).unwrap();
        assert!(summary.contains("good_bin"), "{summary}");
        assert!(summary.contains("good_lib"), "{summary}");
        assert!(
            summary.contains("blocked_crate") && summary.contains("src/main.rt:2"),
            "{summary}"
        );
        assert!(
            summary.contains("2/3 crate(s) converted (1 blocked)"),
            "{summary}"
        );
    }

    #[test]
    fn single_crate_subdir_in_archive_converts_directly() {
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "rattle-main/examples/solo/BUILD.bazel",
                b"program_test(name = \"solo\", deps = [\"//library/std\"])\n",
            ),
            (
                "rattle-main/examples/solo/src/main.rt",
                b"#![dialect(Rust)]\nfn main() { println!(\"solo\"); }\n",
            ),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        let tmp = TempDirGuard::new("unrattle-solo-test").unwrap();
        let out = tmp.0.join("solo-rs");
        let ok = migrate_archive(
            &mut archive,
            Some("examples/solo"),
            "solo",
            &out,
            Mode::Strict,
            None,
        )
        .unwrap();
        assert!(ok);
        assert!(out.join("Cargo.toml").is_file());
        assert!(out.join("src/main.rs").is_file());
    }

    #[test]
    fn in_archive_relative_symlinks_resolve_safely_and_escaping_symlinks_are_ignored() {
        assert_eq!(
            resolve_in_archive_symlink(
                "rattle/tests/first_programs/generic_search_tree/src/main.rt",
                "../../../../third_party/comprehensive-rust/tests/first_programs/generic_search_tree/src/main.rt"
            )
            .as_deref(),
            Some("rattle/third_party/comprehensive-rust/tests/first_programs/generic_search_tree/src/main.rt")
        );
        assert!(resolve_in_archive_symlink("a/b.rt", "../../../etc/passwd").is_none());
        assert!(resolve_in_archive_symlink("a/b.rt", "/etc/passwd").is_none());
    }

    #[test]
    fn batch_archive_skips_decompressing_antt_payloads() {
        let big_proof = vec![b'x'; 1024];
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "rattle-main/proofed/src/main.rt",
                b"#![dialect(Rust)]\nfn main(){}\n",
            ),
            ("rattle-main/proofed/proofs/Big.antt", &big_proof),
            (
                "rattle-main/clean/src/main.rt",
                b"#![dialect(Rust)]\nfn main(){}\n",
            ),
        ]);
        let mut archive = ZipArchive::open(
            Cursor::new(zip_bytes),
            Limits {
                max_entries: 100,
                max_file_bytes: 512,
                max_total_bytes: 512,
            },
        )
        .unwrap();
        let tmp = TempDirGuard::new("unrattle-antt-skip-test").unwrap();
        let out = tmp.0.join("out");
        let ok = migrate_archive(&mut archive, None, "rattle", &out, Mode::Strict, None).unwrap();
        assert!(ok);
        assert!(out.join("clean/Cargo.toml").is_file());
        assert!(!out.join("proofed").exists());
        let summary = fs::read_to_string(out.join("MIGRATION-SUMMARY.md")).unwrap();
        assert!(summary.contains("proofs/Big.antt:1"), "{summary}");
        assert!(
            summary.contains("1/2 crate(s) converted (1 blocked)"),
            "{summary}"
        );
    }

    #[test]
    fn fetched_tree_converts_single_and_multi_crate_directories() {
        let mut single_files = BTreeMap::new();
        single_files.insert(
            "BUILD.bazel".to_owned(),
            b"program_test(name = \"wf\", deps = [\"//library/std\"])\n".to_vec(),
        );
        single_files.insert(
            "src/main.rt".to_owned(),
            b"#![dialect(Rust)]\nfn main() { println!(\"fast\"); }\n".to_vec(),
        );
        single_files.insert("expected.txt".to_owned(), b"fast\n".to_vec());
        let tmp = TempDirGuard::new("unrattle-tree-single").unwrap();
        let out = tmp.0.join("wf-rs");
        let ok = migrate_fetched_tree(
            github::FetchedTree {
                files: single_files,
            },
            "wf",
            &out,
            Mode::Strict,
            None,
        )
        .unwrap();
        assert!(ok);
        assert!(out.join("Cargo.toml").is_file());
        assert!(out.join("src/main.rs").is_file());

        let mut multi_files = BTreeMap::new();
        multi_files.insert(
            "alpha/src/main.rt".to_owned(),
            b"#![dialect(Rust)]\nfn main() {}\n".to_vec(),
        );
        multi_files.insert(
            "beta/src/main.rt".to_owned(),
            b"#![dialect(Rust)]\nfn main() {}\n".to_vec(),
        );
        multi_files.insert("beta/proofs/P.antt".to_owned(), Vec::new());
        let out_multi = tmp.0.join("multi-rs");
        let ok = migrate_fetched_tree(
            github::FetchedTree { files: multi_files },
            "examples",
            &out_multi,
            Mode::Strict,
            None,
        )
        .unwrap();
        assert!(ok);
        assert!(out_multi.join("alpha/Cargo.toml").is_file());
        assert!(!out_multi.join("beta").exists());
        let summary = fs::read_to_string(out_multi.join("MIGRATION-SUMMARY.md")).unwrap();
        assert!(
            summary.contains("1/2 crate(s) converted (1 blocked)"),
            "{summary}"
        );
    }

    #[test]
    fn batch_audit_summary_reports_convertible_and_blocked_counts() {
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "rattle-main/good/src/main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
            (
                "rattle-main/bad_unsafe/src/main.rt",
                b"#![dialect(Rust)]\nfn main() { let _ = unsafe { 1 }; }\n",
            ),
            (
                "rattle-main/bad_proof/src/main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
            ("rattle-main/bad_proof/proofs/P.antt", b"proof"),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        let tmp = TempDirGuard::new("unrattle-batch-audit-test").unwrap();
        let out = tmp.0.join("audit-out");
        let ok = migrate_archive(&mut archive, None, "rattle", &out, Mode::Audit, None).unwrap();
        assert!(ok);
        assert!(out.join("good/MIGRATION.md").is_file());
        assert!(!out.join("good/Cargo.toml").exists());
        assert!(out.join("bad_unsafe/MIGRATION.md").is_file());
        assert!(out.join("bad_proof/MIGRATION.md").is_file());
        let summary = fs::read_to_string(out.join("MIGRATION-SUMMARY.md")).unwrap();
        assert!(
            summary.contains("3/3 crate(s) audited (1 convertible, 2 blocked; MIGRATION.md only)"),
            "{summary}"
        );
        assert!(!summary.contains("converted (0 blocked)"), "{summary}");
    }

    #[test]
    fn concurrent_source_writes_never_commit_partial_projects() {
        let tmp = TempDirGuard::new("unrattle-stage-writes").unwrap();
        let out = tmp.0.join("project");
        let mut files: Vec<_> = (0..64)
            .map(|i| (PathBuf::from(format!("nested/m{i}.rs")), format!("// {i}")))
            .collect();
        // An exclusive create must fail even when the colliding paths are
        // assigned to different writers. No staged sibling may survive.
        files.push(files[0].clone());
        let err = write_project(&out, Mode::Strict, "", "", &files, &[]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 0);
        files.pop();
        write_project(&out, Mode::Strict, "", "", &files, &[]).unwrap();
        for (name, expected) in files {
            assert_eq!(
                fs::read_to_string(out.join("src").join(name)).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn stage_dir_guard_leaves_out_clean_on_abort_and_allows_rerun() {
        let tmp = TempDirGuard::new("unrattle-stage-abort-test").unwrap();
        let out = tmp.0.join("batch-out");
        let stage_path = {
            let guard = StageDirGuard::new(&out).unwrap();
            let p = guard.path().to_path_buf();
            fs::write(p.join("partial.txt"), b"partial").unwrap();
            p
            // dropped without commit -> simulates interrupted batch
        };
        assert!(!stage_path.exists());
        assert!(!out.exists());

        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "rattle-main/a/src/main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
            (
                "rattle-main/b/src/main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        let ok = migrate_archive(&mut archive, None, "rattle", &out, Mode::Strict, None).unwrap();
        assert!(ok);
        assert!(out.join("a/Cargo.toml").is_file());
        assert!(out.join("b/Cargo.toml").is_file());
        assert!(out.join("MIGRATION-SUMMARY.md").is_file());
    }

    #[test]
    fn out_io_failure_includes_path_and_next_step_for_permission_denied() {
        let path = Path::new("/tmp/ro-output");
        let err = out_io_failure(
            path,
            io::Error::new(io::ErrorKind::PermissionDenied, "permission denied"),
        );
        assert!(err.message.contains("/tmp/ro-output"), "{}", err.message);
        assert!(
            err.message
                .contains("check directory permissions or choose a writable --out path"),
            "{}",
            err.message
        );
        let rofs = out_io_failure(
            path,
            io::Error::new(io::ErrorKind::ReadOnlyFilesystem, "read-only"),
        );
        assert!(
            rofs.message
                .contains("check directory permissions or choose a writable --out path"),
            "{}",
            rofs.message
        );
    }

    #[test]
    fn out_io_failure_includes_path_and_next_step_for_storage_full() {
        let path = Path::new("/tmp/full-disk-output");
        let err = out_io_failure(
            path,
            io::Error::new(io::ErrorKind::StorageFull, "no space left on device"),
        );
        assert!(
            err.message.contains("/tmp/full-disk-output"),
            "{}",
            err.message
        );
        assert!(
            err.message
                .contains("free disk space or choose a --out path on another filesystem")
                && err.message.contains("no partial output was kept"),
            "{}",
            err.message
        );
        #[cfg(unix)]
        {
            let raw = out_io_failure(path, io::Error::from_raw_os_error(28));
            assert!(
                raw.message
                    .contains("free disk space or choose a --out path on another filesystem"),
                "{}",
                raw.message
            );
        }
        #[cfg(windows)]
        {
            let raw = out_io_failure(path, io::Error::from_raw_os_error(112));
            assert!(
                raw.message
                    .contains("free disk space or choose a --out path on another filesystem"),
                "{}",
                raw.message
            );
        }
    }

    #[test]
    fn stage_dir_guard_drop_removes_partial_staging_without_creating_target() {
        let tmp = TempDirGuard::new("unrattle-stage-drop-test").unwrap();
        let out = tmp.0.join("aborted-out");
        let stage_path = {
            let guard = StageDirGuard::new(&out).unwrap();
            let p = guard.path().to_path_buf();
            fs::write(p.join("MIGRATION.md"), b"partial").unwrap();
            p
        };
        assert!(!stage_path.exists(), "staging directory must be cleaned up");
        assert!(!out.exists(), "target directory must not be created");
    }

    #[test]
    fn stage_dir_guard_commit_conflict_reports_next_step_and_preserves_files() {
        let tmp = TempDirGuard::new("unrattle-stage-conflict-test").unwrap();
        let out = tmp.0.join("raced-out");
        let guard = StageDirGuard::new(&out).unwrap();
        let stage_path = guard.path().to_path_buf();
        fs::write(stage_path.join("MIGRATION.md"), b"staged").unwrap();

        // Simulate a concurrent process populating --out before commit().
        fs::create_dir(&out).unwrap();
        let keep = out.join("winner.txt");
        fs::write(&keep, b"winner data").unwrap();

        let err = guard.commit().unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        let msg = err.to_string();
        assert!(
            msg.contains("choose a new --out path") && msg.contains("never overwrites files"),
            "{msg}"
        );
        assert!(!stage_path.exists(), "staging directory must be cleaned up");
        assert_eq!(fs::read(&keep).unwrap(), b"winner data");
    }

    #[test]
    fn batch_multi_crate_supports_quiet_and_structured_json_output() {
        let tmp = TempDirGuard::new("unrattle-batch-json-test").unwrap();
        let mut files = BTreeMap::new();
        files.insert(
            "crates/alpha/src/main.rt".into(),
            b"#![dialect(Rust)]\nfn main() { println!(\"alpha\"); }\n".to_vec(),
        );
        files.insert(
            "crates/beta/src/main.rt".into(),
            b"#![dialect(Rust)]\nfn main() { let _ = unsafe { 1u8 }; }\n".to_vec(),
        );

        let out_quiet = tmp.0.join("out-quiet");
        let ok_quiet = migrate_fetched_tree_with_opts(
            github::FetchedTree {
                files: files.clone(),
            },
            "batch_demo",
            &out_quiet,
            Mode::Strict,
            None,
            ConvertOpts {
                json: false,
                quiet: true,
                offline: false,
            },
        )
        .unwrap();
        assert!(ok_quiet);
        assert!(out_quiet.join("crates/alpha/Cargo.toml").is_file());
        assert!(out_quiet.join("MIGRATION-SUMMARY.md").is_file());

        let out_json = tmp.0.join("out-json");
        let ok_json = migrate_fetched_tree_with_opts(
            github::FetchedTree {
                files: files.clone(),
            },
            "batch_demo",
            &out_json,
            Mode::Audit,
            None,
            ConvertOpts {
                json: true,
                quiet: false,
                offline: false,
            },
        )
        .unwrap();
        assert!(ok_json);
        assert!(out_json.join("crates/alpha/MIGRATION.md").is_file());
        assert!(out_json.join("crates/beta/MIGRATION.md").is_file());

        // Verify structured batch JSON payload fields directly via format_batch_json.
        let m_alpha = project::migrate(
            Input {
                directory: true,
                files: vec![SourceFile {
                    path: PathBuf::from("src/main.rt"),
                    text: Ok("#![dialect(Rust)]\nfn main() {}\n".into()),
                }],
                build_bazel: None,
                package: "alpha".into(),
            },
            Mode::Strict,
        );
        let m_beta = project::migrate(
            Input {
                directory: true,
                files: vec![SourceFile {
                    path: PathBuf::from("src/main.rt"),
                    text: Ok("#![dialect(Rust)]\nfn main() { let _ = unsafe { 1u8 }; }\n".into()),
                }],
                build_bazel: None,
                package: "beta".into(),
            },
            Mode::Strict,
        );
        let first_beta = first_blocker_summary(&m_beta);
        let json = format_batch_json(
            Mode::Strict,
            Some(&out_json),
            2,
            1,
            1,
            0,
            0,
            0,
            0,
            false,
            "Summary: 1/2 crate(s) converted (1 blocked).",
            &[
                BatchCrateJson {
                    label: "crates/alpha".into(),
                    status: "ok",
                    cargo_ok: None,
                    first_blocker: None,
                    migration: m_alpha,
                },
                BatchCrateJson {
                    label: "crates/beta".into(),
                    status: "blocked",
                    cargo_ok: None,
                    first_blocker: Some(first_beta),
                    migration: m_beta,
                },
            ],
        );
        assert!(
            json.contains("\"batch\":true")
                && json.contains("\"total_crates\":2")
                && json.contains("\"converted_crates\":1")
                && json.contains("\"blocked_crates\":1")
                && json.contains("\"crate\":\"crates/alpha\",\"status\":\"ok\"")
                && json.contains("\"crate\":\"crates/beta\",\"status\":\"blocked\"")
                && json.contains("\"severity\":\"blocker\"")
                && json.contains("\"ready_to_compile\":true")
                && json.contains("\"ready_to_compile\":false"),
            "{json}"
        );
    }

    #[test]
    fn unicode_collisions_block_archive_and_tree_before_writing() {
        let tmp = TempDirGuard::new("unrattle-unicode-collision").unwrap();
        let source = b"#![dialect(Rust)]\nfn main() {}\n";
        for (index, (first, second, message)) in [
            ("中文é.rt", "中文e\u{301}.rt", "Unicode-colliding"),
            ("中文É.rt", "中文e\u{301}.rt", "Unicode-colliding"),
            ("中文E\u{301}.rt", "中文e\u{301}.rt", "case-colliding"),
        ]
        .into_iter()
        .enumerate()
        {
            let paths = [
                "src/main.rt".to_owned(),
                format!("src/{first}"),
                format!("src/{second}"),
            ];
            let files = paths
                .iter()
                .map(|path| (path.clone(), source.to_vec()))
                .collect();
            let out = tmp.0.join("out");
            assert!(
                !migrate_fetched_tree(
                    github::FetchedTree { files },
                    "repo",
                    &out,
                    Mode::Strict,
                    None
                )
                .unwrap()
            );
            assert!(!out.exists());

            let entries: Vec<_> = paths
                .iter()
                .map(|path| (path.as_str(), source.as_slice()))
                .collect();
            let bytes = zip_read::make_stored_zip(&entries);
            let mut archive = ZipArchive::open(Cursor::new(bytes), Limits::default()).unwrap();
            assert!(
                !migrate_archive(&mut archive, None, "repo", &out, Mode::Strict, None).unwrap()
            );
            assert!(!out.exists());
            let audit = tmp.0.join(format!("audit-{index}"));
            assert!(
                migrate_archive(&mut archive, None, "repo", &audit, Mode::Audit, None).unwrap()
            );
            let report = fs::read_to_string(audit.join("MIGRATION.md")).unwrap();
            for path in &paths[1..] {
                assert!(report.contains(&format!("{path}:1:1")), "{report}");
            }
            assert_eq!(
                report
                    .lines()
                    .filter(|line| line.contains(message) && line.contains("[rejected]"))
                    .count(),
                2,
                "{report}"
            );
            assert_eq!(report.matches("Rename or remove").count(), 2, "{report}");
        }
    }

    #[test]
    fn archive_with_case_colliding_sources_blocks_without_overwriting() {
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "repo-main/src/main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
            (
                "repo-main/src/Main.rt",
                b"#![dialect(Rust)]\npub fn other() {}\n",
            ),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        let tmp = TempDirGuard::new("unrattle-zip-case-collision").unwrap();
        let out = tmp.0.join("out");
        let ok = migrate_archive_with_opts(
            &mut archive,
            None,
            "repo",
            &out,
            Mode::Strict,
            None,
            ConvertOpts::default(),
        )
        .unwrap();
        assert!(
            !ok,
            "case-colliding ZIP archive must block strict conversion"
        );
        assert!(!out.exists(), "blocked archive must not write output dir");
    }

    #[test]
    fn archive_normalizes_windows_backslashes_and_strips_wrapper_ignoring_macosx() {
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "my-project\\src\\main.rt",
                b"#![dialect(Rust)]\nmod helper;\nfn main() { let _ = helper::v(); }\n",
            ),
            ("my-project\\src\\helper.rt", b"pub fn v() -> u8 { 7 }\n"),
            ("my-project\\README.md", b"# ignored non-source\n"),
            (
                "__MACOSX/my-project/src/._main.rt",
                b"\x00\x05\x16\x07\xff\xfe",
            ),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        let tmp = TempDirGuard::new("unrattle-zip-win-macosx").unwrap();
        let out = tmp.0.join("out");
        let ok = migrate_archive_with_opts(
            &mut archive,
            None,
            "my-project",
            &out,
            Mode::Strict,
            None,
            ConvertOpts::default(),
        )
        .unwrap();
        assert!(
            ok,
            "Windows-separator ZIP with __MACOSX metadata must convert cleanly"
        );
        assert!(out.join("src/main.rs").is_file());
        assert!(out.join("src/helper.rs").is_file());
        assert!(out.join("Cargo.toml").is_file());
    }

    #[test]
    fn archive_without_wrapper_preserves_src_prefix() {
        let zip_bytes = zip_read::make_stored_zip(&[
            (
                "src/main.rt",
                b"#![dialect(Rust)]\nmod util;\nfn main() { let _ = util::n(); }\n",
            ),
            ("src/util.rt", b"pub fn n() -> u8 { 1 }\n"),
        ]);
        let mut archive = ZipArchive::open(Cursor::new(zip_bytes), Limits::default()).unwrap();
        assert_eq!(strip_archive_root(archive.entries()), None);
        let tmp = TempDirGuard::new("unrattle-zip-no-wrapper").unwrap();
        let out = tmp.0.join("out");
        let ok = migrate_archive_with_opts(
            &mut archive,
            None,
            "plain_src",
            &out,
            Mode::Strict,
            None,
            ConvertOpts::default(),
        )
        .unwrap();
        assert!(ok);
        assert!(out.join("src/main.rs").is_file());
        assert!(out.join("src/util.rs").is_file());
    }

    #[test]
    fn shell_quote_handles_safe_and_special_paths() {
        assert_eq!(shell_quote("hello-rs"), "hello-rs");
        assert_eq!(
            shell_quote("hello-rs/MIGRATION.md"),
            "hello-rs/MIGRATION.md"
        );
        assert_eq!(shell_quote(""), "''");
        assert_eq!(
            shell_quote("/tmp/a b/c 1-rs/MIGRATION.md"),
            "'/tmp/a b/c 1-rs/MIGRATION.md'"
        );
        assert_eq!(
            shell_quote("/tmp/中文/项目 1-rs/MIGRATION.md"),
            "'/tmp/中文/项目 1-rs/MIGRATION.md'"
        );
        assert_eq!(
            shell_quote("/tmp/it's/c'1-rs/MIGRATION.md"),
            "'/tmp/it'\\''s/c'\\''1-rs/MIGRATION.md'"
        );
    }

    #[test]
    fn remote_rate_limit_failure_leaves_no_output_directory() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf);
            let body = br#"{"message":"API rate limit exceeded"}"#;
            let resp = format!(
                "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(resp.as_bytes());
            let _ = socket.write_all(body);
        });

        let tmp = TempDirGuard::new("unrattle-gh-429-no-dir").unwrap();
        let out = tmp.0.join("never-created-out");
        ensure_empty_or_new_out(&out).unwrap();
        let base = format!("http://{addr}");
        let err = github::fetch_tree(
            &base,
            &base,
            "=http",
            "acme",
            "demo",
            "main",
            "sub",
            None,
            github::TreeLimits::default(),
        )
        .unwrap_err();
        server.join().unwrap();

        assert!(
            err.message.contains("HTTP 429")
                && err.message.contains("retry after 60s")
                && err.message.contains("GITHUB_TOKEN"),
            "{}",
            err.message
        );
        assert!(
            !out.exists(),
            "output directory must not be created when GitHub fetch fails with 429"
        );
    }
}
