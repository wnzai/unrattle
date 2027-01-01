use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "unrattle-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("{error}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn migrate(input: &Path, out: &Path, mode: Option<&str>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("convert")
        .arg(input)
        .arg("--out")
        .arg(out)
        .args(mode)
        .output()
        .unwrap()
}

fn cargo(project: &Path, action: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO"))
        .current_dir(project)
        .args([action, "--offline"])
        .args(options)
        .env("CARGO_NET_OFFLINE", "true")
        // Generated projects must place their binaries under their own target/
        // directory. Do not inherit the workspace test's shared target cache.
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .unwrap()
}

fn cargo_clippy_or_check(project: &Path) {
    let has_clippy = Command::new(env!("CARGO"))
        .args(["clippy", "--version"])
        .output()
        .is_ok_and(|o| o.status.success());
    if has_clippy {
        success(cargo(
            project,
            "clippy",
            &["--all-targets", "--", "-D", "warnings"],
        ));
    } else {
        success(cargo(project, "check", &["--all-targets"]));
    }
}

fn success(output: Output) {
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn preserves_plain_functions_comments_and_literals() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    fs::create_dir(&project).unwrap();
    success(migrate(&fixture("plain.rt"), &project, None));
    let rust = fs::read_to_string(project.join("src/lib.rs")).unwrap();
    let input = fs::read_to_string(fixture("plain.rt")).unwrap();
    assert_eq!(
        rust,
        input.replacen(
            "#![dialect(Rust)]",
            "/* UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml. */",
            1
        )
    );
    success(cargo(&project, "check", &[]));
}

// Generated projects use panic=abort. Capturing Output cannot prevent macOS
// ReportCrash from opening a dialog for each intentional contract violation.
fn skip_abort_examples() -> bool {
    cfg!(target_os = "macos") && std::env::var_os("GITHUB_ACTIONS").is_none()
}

#[test]
fn strict_rejects_contracts_checked_assertions_execute_in_release() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    let input = fixture("contracts.rt");
    let rejected = migrate(&input, &project, None);
    assert!(!rejected.status.success());
    let diagnostics = String::from_utf8_lossy(&rejected.stderr);
    assert!(diagnostics.contains("contracts.rt:4: requires"));
    assert!(diagnostics.contains("contracts.rt:5: ensures"));
    assert!(!project.exists());

    success(migrate(&input, &project, Some("--checked")));
    let migration = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
    assert!(migration.contains("Added runtime requires assertion"));
    assert!(migration.contains("Added runtime ensures assertion"));
    assert!(migration.lines().any(|line| {
        line.contains("contracts.rt:4: Added runtime requires assertion")
            && line.ends_with("[lowered]")
    }));
    success(cargo(&project, "build", &["--release"]));
    let exe = project
        .join("target/release")
        .join(format!("contracts{}", std::env::consts::EXE_SUFFIX));
    success(Command::new(&exe).current_dir(&project).output().unwrap());
    if skip_abort_examples() {
        return;
    }
    for (arg, clause) in [("pre", "requires"), ("post", "ensures")] {
        let failed = Command::new(&exe)
            .current_dir(&project)
            .arg(arg)
            .output()
            .unwrap();
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains(&format!("{clause} failed")));
    }
}

#[test]
fn unsupported_syntax_and_antt_are_reported_in_audit() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    let input = fixture("unsupported.rt");
    let failed = migrate(&input, &project, Some("--checked"));
    let diagnostics = String::from_utf8_lossy(&failed.stderr);
    assert!(!failed.status.success());
    assert!(diagnostics.contains("unsupported.rt:2: Unsupported ghost"));
    assert!(diagnostics.contains("unsupported.rt:4: Unsupported Rattle attribute"));
    assert!(diagnostics.contains("unsupported.rt:6: Unconverted ensures"));
    assert!(!project.exists());

    success(migrate(&input, &project, Some("--audit")));
    let report = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
    assert!(report.contains("1 blocked"));
    assert!(!project.join("Cargo.toml").exists());
    assert!(!project.join("src").exists());

    let proof_report = temp.0.join("proof");
    success(migrate(
        &fixture("proof.antt"),
        &proof_report,
        Some("--audit"),
    ));
    let report = fs::read_to_string(proof_report.join("MIGRATION.md")).unwrap();
    assert!(report.contains("proof.antt:1: AnTT proof/specification file"));
}

#[test]
fn migrates_directory_and_preserves_enum_struct_and_impl() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    success(migrate(&fixture("project"), &project, None));
    assert!(project.join("src/model.rs").is_file());
    success(cargo(&project, "run", &[]));

    let repeated = migrate(&fixture("project"), &project, None);
    assert!(!repeated.status.success());
    assert!(String::from_utf8_lossy(&repeated.stderr).contains("never overwrites"));
}

#[test]
fn custom_directory_entry_uses_relative_cargo_path_and_reports_retained_attributes() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    let input = fixture("relative-entry");
    success(migrate(&input, &project, None));
    let manifest = fs::read_to_string(project.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("path = \"src/demo app.rs\""));
    let report = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
    assert!(report.contains("src/demo app.rt:1: #![dialect(Rust)]"));
    assert!(report.lines().any(|line| {
        line.contains("src/demo app.rt:3: Attribute \"#[inline]\"") && line.ends_with("[retained]")
    }));
    assert!(!report.contains(input.to_str().unwrap()));
    success(cargo(&project, "run", &[]));
}

#[test]
fn strict_report_lists_each_rejected_attribute_and_contract() {
    let temp = Scratch::new();
    let input = fixture("strict-clauses.rt");
    let project = temp.0.join("project");
    let failed = migrate(&input, &project, None);
    assert!(!failed.status.success());
    assert!(!project.exists());
    let report = String::from_utf8(failed.stderr).unwrap();
    for (line, clause) in [
        (3, "#[total]"),
        (6, "total_if"),
        (7, "requires input"),
        (8, "requires io"),
        (9, "always io"),
        (10, "ensures*"),
        (11, "ensures"),
    ] {
        assert!(
            report.lines().any(|entry| {
                entry.contains(&format!("strict-clauses.rt:{line}:"))
                    && entry.contains(clause)
                    && entry.ends_with("[rejected]")
            }),
            "{report}"
        );
    }
    assert!(report.contains("strict-clauses.rt:4: Attribute \"#[inline]\""));

    let checked = migrate(&input, &project, Some("--checked"));
    assert!(!checked.status.success());
    assert!(String::from_utf8_lossy(&checked.stderr).contains("requires input falls outside"));
    let audit = temp.0.join("audit");
    success(migrate(&input, &audit, Some("--audit")));
    let audit_report = fs::read_to_string(audit.join("MIGRATION.md")).unwrap();
    assert_eq!(audit_report.matches("[rejected]").count(), 7);
}

#[test]
fn upstream_corpus() {
    let temp = Scratch::new();
    let upstream = fixture("official");

    // Upstream early_return.rt lowers `fn main() -> u8` to `std::process::ExitCode`.
    let early = temp.0.join("early_return");
    success(migrate(&upstream.join("early_return.rt"), &early, None));
    let early_report = fs::read_to_string(early.join("MIGRATION.md")).unwrap();
    assert!(
        early_report.contains("early_return.rt:8:")
            && early_report.contains("ExitCode")
            && early_report.contains("[lowered]"),
        "{early_report}"
    );
    cargo_clippy_or_check(&early);
    let early_run = cargo(&early, "run", &["--quiet"]);
    success(early_run.clone());
    assert_eq!(String::from_utf8_lossy(&early_run.stdout), "done");

    let unwrapping = temp.0.join("unwrapping-sure");
    let result = migrate(&upstream.join("unwrapping-sure.rt"), &unwrapping, None);
    assert!(!result.status.success(), "unwrapping-sure");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("unwrapping-sure.rt:6: Unsupported Rattle attribute"),
        "{stderr}"
    );
    assert!(!unwrapping.exists());

    // Every upstream first program, converted as a crate directory.
    let programs = upstream.join("first_programs");
    let mut names: Vec<_> = fs::read_dir(&programs)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 26);
    for name in &names {
        let project = temp.0.join(name);
        success(migrate(&programs.join(name), &project, None));
        // Keep compilation coverage on local macOS without launching the
        // corpus. GitHub-hosted runners exercise all upstream outputs.
        if skip_abort_examples() {
            success(cargo(&project, "check", &["--quiet"]));
            continue;
        }
        let run = cargo(&project, "run", &["--quiet"]);
        let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
        // Six upstream programs end in a deliberate panic; only stdout is compared.
        let expected = fs::read_to_string(programs.join(name).join("expected.txt")).unwrap();
        assert_eq!(stdout, expected, "{name} output differs from upstream");
    }
    if skip_abort_examples() {
        eprintln!("Official corpus compiled. Runtime checks run on GitHub Actions.");
        return;
    }
    eprintln!(
        "Official corpus: {} first programs matched upstream output, 2 single files blocked.",
        names.len()
    );
}

#[test]
fn unsafe_attributes_and_unsatisfiable_contracts_block_conversion() {
    let temp = Scratch::new();
    let project = temp.0.join("unsafe");
    let failed = migrate(&fixture("unsafe-attribute.rt"), &project, None);
    assert!(!failed.status.success());
    assert!(!project.exists());
    assert!(
        String::from_utf8_lossy(&failed.stderr)
            .contains("unsafe-attribute.rt:3: Unsafe attribute \"#[unsafe(no_mangle)]\"")
    );

    let project = temp.0.join("range");
    let failed = migrate(&fixture("out-of-range.rt"), &project, Some("--checked"));
    assert!(!failed.status.success());
    assert!(!project.exists());
    let report = String::from_utf8_lossy(&failed.stderr);
    for line in [4, 8] {
        assert!(
            report.lines().any(|entry| {
                entry.contains(&format!("out-of-range.rt:{line}:"))
                    && entry.contains("falls outside")
                    && entry.ends_with("[rejected]")
            }),
            "{report}"
        );
    }
}

fn unrattle(args: &[&std::ffi::OsStr], dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn samples_convert_build_and_match_expected_output() {
    let temp = Scratch::new();
    let samples = fixture("samples");
    let mut names: Vec<_> = fs::read_dir(&samples)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(names.len() >= 10, "{names:?}");
    for name in &names {
        let project = temp.0.join(name);
        success(migrate(&samples.join(name), &project, None));
        cargo_clippy_or_check(&project);
        let run = cargo(&project, "run", &["--quiet"]);
        let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
        success(run);
        let expected = fs::read_to_string(samples.join(name).join("expected.txt")).unwrap();
        assert_eq!(stdout, expected, "{name} output differs");
    }
    eprintln!("Samples: {} converted, built and matched.", names.len());
}

#[test]
fn unsupported_features_are_rejected_with_line_and_reason() {
    let temp = Scratch::new();
    let rejected = fixture("rejected");
    for (input, expected) in [
        ("build_macro.rt", "build_macro.rt:3: Build-dependent macro"),
        (
            "contract.rt",
            "contract.rt:5: ensures clause needs migration",
        ),
        ("exit_status.rt", "exit_status.rt:3: Rattle's numeric main"),
        ("linear_drop.rt", "linear_drop.rt:3: Rattle's Drop derive"),
        ("no_dialect.rt", "no_dialect.rt:1: Each .rt file needs"),
        (
            "pinned.rt",
            "pinned.rt:11: Rattle's built-in pinned reference `&pin`",
        ),
        ("unsafe_code.rt", "unsafe_code.rt:5: Unsafe Rust"),
        (
            "missing_module",
            "src/main.rt:3: mod helpers; has no source file; expected helpers.rt",
        ),
        (
            "nested_crate",
            "below/BUILD.bazel:5: debug_assertions changes cfg(debug_assertions)",
        ),
        (
            "old_edition",
            "BUILD.bazel:5: crate_edition = \"2021\" applies only to .rs files",
        ),
    ] {
        let project = temp.0.join(input);
        let result = migrate(&rejected.join(input), &project, None);
        assert_eq!(result.status.code(), Some(1), "{input}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr
                .lines()
                .any(|line| line.contains(expected) && line.ends_with("[rejected]")),
            "{input}: {stderr}"
        );
        assert!(
            stderr.ends_with(
                "No project written.\nNext: fix the [rejected] file:line items above and retry, or pass --audit to write MIGRATION.md.\n"
            ),
            "{stderr}"
        );
        assert!(!project.exists(), "{input}");
    }
}

#[test]
fn single_file_with_out_of_line_module_points_to_directory_conversion() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    let result = migrate(
        &fixture("rejected/missing_module/src/main.rt"),
        &project,
        None,
    );
    assert_eq!(result.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&result.stderr).contains(
            "main.rt:3: mod helpers; refers to another file; convert the crate directory"
        )
    );
}

#[test]
fn symlinked_sources_are_rejected_with_actionable_path() {
    let temp = Scratch::new();
    let crate_dir = temp.0.join("linked");
    fs::create_dir_all(crate_dir.join("src")).unwrap();
    let target = fixture("samples/strings/src/main.rt");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, crate_dir.join("src/main.rt")).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(&target, crate_dir.join("src/main.rt")).is_err() {
        return; // Creating symlinks needs developer mode on Windows.
    }
    let project = temp.0.join("project");
    let result = migrate(&crate_dir, &project, None);
    assert_eq!(result.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("main.rt:1:")
            && stderr.contains("symlinks are not supported")
            && stderr.contains("regular file"),
        "{stderr}"
    );
    assert!(!project.exists());
}

#[test]
fn excluded_deep_and_bidi_paths_are_reported_and_escaped() {
    let temp = Scratch::new();
    let crate_dir = temp.0.join("deep");
    let deep = (0..80).fold(crate_dir.join("src"), |p, _| p.join("a"));
    fs::create_dir_all(&deep).unwrap();
    fs::write(
        crate_dir.join("src/main.rt"),
        "#![dialect(Rust)]\nfn main() {}\n",
    )
    .unwrap();
    let bidi = deep.join("bad\u{202e}.rt");
    fs::write(&bidi, "const X: u8 = 1;\n").unwrap();
    let project = temp.0.join("project");
    let result = migrate(&crate_dir, &project, None);
    assert_eq!(result.status.code(), Some(0));
    let report = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
    assert!(
        report.contains("bad\\u{202E}.rt") && !report.contains('\u{202e}'),
        "{report}"
    );
}

#[test]
fn directory_reports_non_sources_after_path_resolution() {
    let temp = Scratch::new();
    let input = temp.0.join("p");
    fs::create_dir_all(input.join("src")).unwrap();
    fs::write(
        input.join("src/main.rt"),
        "#![dialect(Rust)]\nfn main(){}\n",
    )
    .unwrap();
    fs::write(
        input.join("src/helper.rs"),
        "#[path = \"module.inc\"] mod child;",
    )
    .unwrap();
    fs::write(input.join("src/module.inc"), "pub fn child() {}").unwrap();
    fs::write(input.join("BUILD.bazel"), "").unwrap();
    let skipped = ["notes.txt", "src/a.RT", "src/b.rt.txt", "src/util．rt"];
    for path in skipped {
        fs::write(input.join(path), [0xff]).unwrap();
    }
    let out = temp.0.join("out");
    let result = convert_json(&input, &out);
    assert!(result.status.success());
    let json = String::from_utf8(result.stdout).unwrap();
    let report = fs::read_to_string(out.join("MIGRATION.md")).unwrap();
    for path in skipped {
        assert!(
            json.contains(&format!(r#"{{"path":"{path}","reason":"non-source"}}"#)),
            "{json}"
        );
        assert!(report.contains(path));
    }
    assert!(!json.contains(r#""path":"src/module.inc","reason":"non-source""#));
    let human = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("convert")
        .arg(input)
        .arg("--out")
        .arg(temp.0.join("human"))
        .output()
        .unwrap();
    assert!(human.status.success());
    let stderr = String::from_utf8(human.stderr).unwrap();
    assert!(
        stderr.lines().any(|line| line.contains("4 non-source")
            && line.contains("util．rt")
            && line.contains("rename")),
        "{stderr}"
    );
}

#[test]
fn json_reports_ignored_files_and_escapes_path_controls() {
    let temp = Scratch::new();
    let input = temp.0.join("input");
    let out = temp.0.join("out");
    fs::create_dir_all(input.join("src")).unwrap();
    fs::write(
        input.join("src/main.rt"),
        "#![dialect(Rust)]\nfn main() {}\n",
    )
    .unwrap();
    fs::write(input.join("bad\u{202e}\u{200b}.rt"), "const X: u8 = 1;\n").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            input.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    let json = String::from_utf8(result.stdout).unwrap();
    assert!(json.contains("\"ignored_files\":["));
    assert!(
        json.contains("\\\\u{202E}") && json.contains("\\\\u{200B}"),
        "{json}"
    );
}

#[test]
fn source_root_layouts_report_deep_unreachable_files() {
    let temp = Scratch::new();
    for root_main in [false, true] {
        let input = temp
            .0
            .join(if root_main { "root-main" } else { "src-main" });
        let base = if root_main {
            input.clone()
        } else {
            input.join("src")
        };
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("main.rt"), "#![dialect(Rust)]\nfn main() {}\n").unwrap();
        let mut deep = input.clone();
        for _ in 0..32 {
            deep = deep.join("a");
        }
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("unused.rt"), "const X: u8 = 1;\n").unwrap();
        let out = temp.0.join(if root_main { "out-root" } else { "out-src" });
        let result = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args([
                "convert",
                input.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--json",
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let json = String::from_utf8(result.stdout).unwrap();
        let deep_rel = format!("{}unused", "a/".repeat(32));
        let ignored = format!(
            "\"ignored_files\":[{{\"path\":\"{deep_rel}.rt\",\"reason\":\"outside the selected source root\"}}]"
        );
        let report = fs::read_to_string(out.join("MIGRATION.md")).unwrap();
        if root_main {
            // A root-level main.rt makes the whole tree the source root, so the deep file is converted.
            assert!(json.contains("\"ignored_files\":[]"), "{json}");
            assert!(json.contains(&format!("\"{deep_rel}.rs\"")), "{json}");
            assert!(out.join("src").join(format!("{deep_rel}.rs")).is_file());
        } else {
            assert!(json.contains(&ignored), "{json}");
            assert!(
                report.contains(&format!(
                    "    {deep_rel}.rt: outside the selected source root. [excluded]"
                )),
                "{report}"
            );
            assert!(!out.join(format!("src/{deep_rel}.rs")).exists());
        }
    }
}

#[test]
fn package_is_named_after_the_input_directory() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    success(migrate(&fixture("samples/modules"), &project, None));
    let manifest = fs::read_to_string(project.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("name = \"modules\""), "{manifest}");
}

#[test]
fn cli_help_version_usage_errors_and_exit_codes() {
    let temp = Scratch::new();
    let arg = |text: &'static str| std::ffi::OsStr::new(text);
    for args in [
        vec!["--help"],
        vec!["-h"],
        vec!["help"],
        vec!["convert", "--help"],
    ] {
        let args: Vec<_> = args.into_iter().map(arg).collect();
        let output = unrattle(&args, &temp.0);
        success(output.clone());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("unrattle new <dir>") && stdout.contains("Exit status:"));
    }
    let version = unrattle(&[arg("--version")], &temp.0);
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        format!("unrattle {}\n", env!("CARGO_PKG_VERSION"))
    );
    for (args, message) in [
        (vec![], "missing command"),
        (vec!["frobnicate"], "frobnicate:"),
        (vec!["convert", "x.rt"], "x.rt:"),
        (vec!["convert", "--out", "o"], "convert needs an input"),
        (
            vec!["convert", "x.rt", "--out", "o", "--fast"],
            "unknown option --fast",
        ),
        (
            vec!["convert", "x.rt", "--out", "o", "--checked", "--audit"],
            "cannot be combined",
        ),
        (vec!["convert", "missing.rt", "--out", "o"], "missing.rt:"),
    ] {
        let args: Vec<_> = args.into_iter().map(arg).collect();
        let output = unrattle(&args, &temp.0);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    // Options may come in any order, and --out=<dir> is accepted.
    let input = fixture("plain.rt");
    let output = unrattle(
        &[arg("convert"), arg("--out=reordered"), input.as_os_str()],
        &temp.0,
    );
    success(output);
    assert!(temp.0.join("reordered/Cargo.toml").is_file());
}

#[test]
fn new_writes_an_example_that_converts_and_runs_and_never_overwrites() {
    let temp = Scratch::new();
    let arg = std::ffi::OsStr::new;
    let created = unrattle(&[arg("new"), arg("hello")], &temp.0);
    success(created.clone());
    let created_stdout = String::from_utf8_lossy(&created.stdout);
    assert!(
        created_stdout.contains("unrattle convert hello --run")
            && !created_stdout.contains("--out hello-rs")
            && !created_stdout.contains("cargo run"),
        "{created_stdout}"
    );
    let again = unrattle(&[arg("new"), arg("hello")], &temp.0);
    assert_eq!(again.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&again.stderr).contains("not empty"));

    let converted = unrattle(
        &[arg("convert"), arg("hello"), arg("--out"), arg("hello-rs")],
        &temp.0,
    );
    success(converted.clone());
    assert!(String::from_utf8_lossy(&converted.stdout).contains("Next: cd hello-rs && cargo run"));
    let run = cargo(&temp.0.join("hello-rs"), "run", &["--quiet"]);
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    success(run);
    assert!(stdout.ends_with("total area 19\n"), "{stdout}");

    let before = fs::read_to_string(temp.0.join("hello-rs/src/main.rs")).unwrap();
    let overwrite = unrattle(
        &[arg("convert"), arg("hello"), arg("--out"), arg("hello-rs")],
        &temp.0,
    );
    assert_eq!(overwrite.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&overwrite.stderr).contains("never overwrites"));
    assert_eq!(
        fs::read_to_string(temp.0.join("hello-rs/src/main.rs")).unwrap(),
        before
    );

    let inside = unrattle(
        &[arg("convert"), arg("hello"), arg("--out"), arg("hello/out")],
        &temp.0,
    );
    assert_eq!(inside.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&inside.stderr).contains("outside the input directory"));
    assert!(!temp.0.join("hello/out").exists());
}

#[test]
fn shortcuts_and_cargo() {
    let temp = Scratch::new();
    let go = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args(args)
            .current_dir(&temp.0)
            .output()
            .unwrap()
    };
    success(go(&["new", "hello"]));
    let run = go(&["hello", "--run"]);
    assert!(String::from_utf8_lossy(&run.stdout).contains("total area 19"));
    let run_stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        run_stderr.contains("cargo run: OK.")
            && run_stderr.contains("Next: edit in hello-rs or review hello-rs/MIGRATION.md")
            && !run_stderr.contains("cd hello-rs && cargo run"),
        "{run_stderr}"
    );
    success(run);
    let file = temp.0.join("hello-rs/src/main.rs");
    let before = fs::read(&file).unwrap();
    assert!(!go(&["hello"]).status.success());
    assert_eq!(fs::read(file).unwrap(), before);
    fs::write(temp.0.join("foo.rt"), "#![dialect(Rust)]\nfn main(){}").unwrap();
    let checked = go(&["convert", "foo.rt", "--check"]);
    let checked_stderr = String::from_utf8_lossy(&checked.stderr);
    assert!(
        checked_stderr.contains("cargo check: OK.")
            && checked_stderr.contains("Next: cd foo-rs && cargo run"),
        "{checked_stderr}"
    );
    success(checked);
    assert!(temp.0.join("foo-rs/Cargo.toml").is_file());
    assert!(!go(&["foo.rt", "--audit", "--run"]).status.success());
    success(go(&["foo.rt", "--out", "other"]));
    assert!(!go(&["foo.rt", "--run", "--check"]).status.success());
    assert!(!go(&["file:///foo.rt"]).status.success());
    fs::create_dir(temp.0.join("empty-rs")).unwrap();
    fs::copy(temp.0.join("foo.rt"), temp.0.join("empty.rt")).unwrap();
    assert!(!go(&["empty.rt"]).status.success());
    assert!(temp.0.join("empty-rs").read_dir().unwrap().next().is_none());
    fs::write(
        temp.0.join("bad.rt"),
        "#![dialect(Rust)]\nfn main(){ missing(); }",
    )
    .unwrap();
    assert_eq!(go(&["bad.rt", "--check"]).status.code(), Some(1));
}

#[test]
fn migration_edges() {
    let tmp = Scratch::new();
    for name in ["unicode.rt", "empty.rs", "comment.rs", "nested"] {
        let out = tmp.0.join(name);
        let result = migrate(&fixture(&format!("edges/{name}")), &out, None);
        assert!(result.status.success(), "{result:?}");
        if name == "unicode.rt" {
            let text = fs::read_to_string(out.join("src/main.rs")).unwrap();
            assert!(
                text.contains("世界")
                    && text.contains("\r\n")
                    && text.contains("requires ensures #![dialect(Rust)]")
            );
        }
        if name == "nested" {
            assert!(out.join("src/a/b.rs").exists());
        }
    }
    let result = migrate(&fixture("edges/async_object"), &tmp.0.join("blocked"), None);
    assert!(!result.status.success());
    let report = String::from_utf8(result.stderr).unwrap();
    assert!(
        report.contains("src/main.rt:3: dyn Store") && report.contains("async-trait"),
        "{report}"
    );
    let file = tmp.0.join("lib.rs");
    fs::write(
        &file,
        "trait A { async fn f(&self); }\ntype T = Box<dyn A>;",
    )
    .unwrap();
    assert!(!migrate(&file, &tmp.0.join("plain"), None).status.success());
    fs::write(
        &file,
        "trait A { async fn f(&self) where Self: Sized; }\ntype T = Box<dyn A>;",
    )
    .unwrap();
    assert!(migrate(&file, &tmp.0.join("sized"), None).status.success());
    let large = "const _: u8 = 1;\n".repeat(20000);
    fs::write(&file, &large).unwrap();
    let out = tmp.0.join("large");
    assert!(migrate(&file, &out, None).status.success());
    assert_eq!(fs::read_to_string(out.join("src/lib.rs")).unwrap(), large);
}

#[test]
fn cargo_errors_reach_the_caller() {
    let tmp = Scratch::new();
    fs::write(tmp.0.join("main.rs"), "fn main(){missing();}").unwrap();
    for flag in ["check", "run"] {
        let output = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .current_dir(&tmp.0)
            .args(["main.rs", "--out", flag, &format!("--{flag}")])
            .output()
            .unwrap();
        let log = String::from_utf8(output.stderr).unwrap();
        assert!(
            !output.status.success()
                && log.contains("missing")
                && log.contains(&format!("cargo {flag}: failed"))
                && log.contains("MIGRATION.md"),
            "{log}"
        );
    }
}

#[test]
fn async_send_reassignment_is_located_in_strict_and_audit() {
    let tmp = Scratch::new();
    let crate_dir = tmp.0.join("many_awaits_case");
    fs::create_dir_all(crate_dir.join("src")).unwrap();
    fs::write(
        crate_dir.join("src/main.rs"),
        r#"use std::future::Future;
use std::rc::Rc;

async fn rest() -> u32 { 1 }

macro_rules! mk {
    ($name:ident) => {
        async fn $name() -> u32 {
            let (mut total, mut unshared) = (0u32, Ok::<_, Rc<u32>>(Rc::new(1u32)));
            total += match unshared { Ok(v) | Err(v) => *v };
            total += rest().await;
            (total, unshared) = (total + 1, Err(Rc::new(2u32)));
            total += match unshared { Ok(v) | Err(v) => *v };
            total
        }
    };
}
mk!(short);
fn run(_: impl Future<Output = u32> + Send) {}
fn main() { run(short()); }
"#,
    )
    .unwrap();

    let strict_out = tmp.0.join("strict");
    let rejected = migrate(&crate_dir, &strict_out, None);
    assert_eq!(rejected.status.code(), Some(1));
    assert!(!strict_out.exists());
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        stderr.contains("src/main.rs:11:")
            && stderr.contains("mut unshared")
            && stderr.contains("reassigned on line 12")
            && stderr.contains("[rejected]"),
        "{stderr}"
    );

    let audit_out = tmp.0.join("audit");
    success(migrate(&crate_dir, &audit_out, Some("--audit")));
    let report = fs::read_to_string(audit_out.join("MIGRATION.md")).unwrap();
    assert!(
        report.contains("src/main.rs:11:") && report.contains("[rejected]"),
        "{report}"
    );

    // Without any Send bound in the crate, local !Send futures are valid Rust.
    let local_dir = tmp.0.join("local_async");
    fs::create_dir_all(local_dir.join("src")).unwrap();
    fs::write(
        local_dir.join("src/main.rs"),
        r#"use std::rc::Rc;
async fn rest() -> u32 { 1 }
async fn local() -> u32 {
    let mut unshared = Rc::new(1u32);
    let a = *unshared;
    let b = rest().await;
    unshared = Rc::new(2u32);
    a + b + *unshared
}
fn main() { let _ = local(); }
"#,
    )
    .unwrap();
    let local_out = tmp.0.join("local_out");
    success(migrate(&local_dir, &local_out, None));
    success(cargo(&local_out, "check", &[]));

    // A Send mut local (u32) reassigned after .await under a Send bound is valid Rust.
    let send_dir = tmp.0.join("send_local_async");
    fs::create_dir_all(send_dir.join("src")).unwrap();
    fs::write(
        send_dir.join("src/main.rs"),
        r#"use std::future::Future;
async fn rest() -> u32 { 1 }
async fn ok_send() -> u32 {
    let mut counter = 1u32;
    counter += rest().await;
    counter = 42;
    counter
}
fn run(_: impl Future<Output = u32> + Send) {}
fn main() { run(ok_send()); }
"#,
    )
    .unwrap();
    let send_out = tmp.0.join("send_out");
    success(migrate(&send_dir, &send_out, None));
    success(cargo(&send_out, "check", &[]));
}

#[test]
fn submodule_rt_inherits_crate_root_rust_dialect_and_multiline_stdlib_deps() {
    let tmp = Scratch::new();
    let crate_dir = tmp.0.join("submod_crate");
    fs::create_dir_all(crate_dir.join("src")).unwrap();
    fs::write(
        crate_dir.join("BUILD.bazel"),
        "program_test(\n    name = \"submod\",\n    deps = [\n        \"//library/core\",\n        \"//library/std\",\n    ],\n)\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/main.rt"),
        "#![dialect(Rust)]\nmod helper;\nfn main() { println!(\"{}\", helper::answer()); }\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/helper.rt"),
        "pub fn answer() -> u32 { 42 }\n",
    )
    .unwrap();

    let out = tmp.0.join("out");
    success(migrate(&crate_dir, &out, None));
    let run = cargo(&out, "run", &["--quiet"]);
    success(run.clone());
    assert_eq!(String::from_utf8_lossy(&run.stdout), "42\n");
}

#[test]
fn rattle_pin_param_and_named_impl_give_targeted_diagnostics() {
    let tmp = Scratch::new();
    let pin_file = tmp.0.join("pin_param.rt");
    fs::write(
        &pin_file,
        "#![dialect(Rust)]\nstruct S(u8);\nimpl S { fn f(pin self) -> u8 { self.0 } }\n",
    )
    .unwrap();
    let res = migrate(&pin_file, &tmp.0.join("pin_out"), None);
    assert_eq!(res.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains("pin_param.rt:3:") && stderr.contains("std::pin::Pin"),
        "{stderr}"
    );

    let named_file = tmp.0.join("named_impl.rt");
    fs::write(
        &named_file,
        "#![dialect(Rust)]\ntrait T {}\nimpl T for u8 as Alias {}\n",
    )
    .unwrap();
    let res = migrate(&named_file, &tmp.0.join("named_out"), None);
    assert_eq!(res.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains("named_impl.rt:3:") && stderr.contains("named impl alias"),
        "{stderr}"
    );
}

#[test]
fn numeric_main_u8_lowers_to_exit_code_and_rejects_ineligible() {
    let tmp = Scratch::new();
    // Positive: non-zero exit status, early return, inner attribute.
    let nonzero = tmp.0.join("nonzero.rt");
    fs::write(
        &nonzero,
        "#![dialect(Rust)]\n\nfn main() -> u8 {\n    #![allow(unused)]\n    let unused_val = 1;\n    print!(\"exiting\");\n    if true { return 7; }\n    0\n}\n",
    )
    .unwrap();
    let out = tmp.0.join("nonzero_out");
    success(migrate(&nonzero, &out, None));
    success(cargo(&out, "build", &["--quiet"]));
    let exe = out
        .join("target/debug")
        .join(format!("nonzero{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&exe).current_dir(&out).output().unwrap();
    assert_eq!(run.status.code(), Some(7));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "exiting");

    // Negative: non-u8 integer return type, #![no_std], recursive main() call.
    for (name, src, expected) in [
        (
            "i32_main.rt",
            "#![dialect(Rust)]\nfn main() -> i32 { 0 }\n",
            "i32_main.rt:2: Rattle's numeric main exit status",
        ),
        (
            "no_std_main.rt",
            "#![dialect(Rust)]\n#![no_std]\nfn main() -> u8 { 0 }\n",
            "no_std_main.rt:3: Rattle's numeric main exit status",
        ),
        (
            "recursive_main.rt",
            "#![dialect(Rust)]\nfn main() -> u8 { if false { main() } else { 0 } }\n",
            "recursive_main.rt:2: Rattle's numeric main exit status",
        ),
    ] {
        let file = tmp.0.join(name);
        fs::write(&file, src).unwrap();
        let res = migrate(&file, &tmp.0.join(format!("{name}_out")), None);
        assert_eq!(res.status.code(), Some(1), "{name}");
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(stderr.contains(expected), "{name}: {stderr}");
    }
}

#[test]
fn local_module_paths_convert_and_unsafe_or_escaping_paths_reject() {
    let tmp = Scratch::new();
    // Positive: full local #[path] / #[cfg_attr(..., path = "...")] / non-.rs table.in fixture.
    let out = tmp.0.join("module_paths_out");
    success(migrate(&fixture("edges/module_paths"), &out, None));
    assert!(out.join("src/parts/table.in").is_file());
    let run = cargo(&out, "run", &["--quiet"]);
    success(run.clone());
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "other_name other_name 3\nplatform beside\nleaf leaf far\n"
    );

    // Negative cases: escaping .., absolute path, missing target, .rt target, #[path] in .rt,
    // unsafe inside .in target, and single-file mode.
    let bad_escape = tmp.0.join("bad_escape");
    fs::create_dir_all(bad_escape.join("src")).unwrap();
    fs::write(
        bad_escape.join("src/main.rs"),
        "#[path = \"../outside.rs\"]\nmod x;\nfn main() {}\n",
    )
    .unwrap();
    let res = migrate(&bad_escape, &tmp.0.join("bad_escape_out"), None);
    assert_eq!(res.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&res.stderr).contains("escapes the crate source root"),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );

    let bad_rt_target = tmp.0.join("bad_rt_target");
    fs::create_dir_all(bad_rt_target.join("src")).unwrap();
    fs::write(
        bad_rt_target.join("src/main.rs"),
        "#[path = \"sub.rt\"]\nmod sub;\nfn main() {}\n",
    )
    .unwrap();
    fs::write(bad_rt_target.join("src/sub.rt"), "#![dialect(Rust)]\n").unwrap();
    let res = migrate(&bad_rt_target, &tmp.0.join("bad_rt_target_out"), None);
    assert_eq!(res.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&res.stderr).contains("forbids .rt targets"),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );

    let bad_in_rt = tmp.0.join("bad_in_rt");
    fs::create_dir_all(bad_in_rt.join("src")).unwrap();
    fs::write(
        bad_in_rt.join("src/main.rt"),
        "#![dialect(Rust)]\n#[path = \"other.rs\"]\nmod other;\nfn main() {}\n",
    )
    .unwrap();
    fs::write(bad_in_rt.join("src/other.rs"), "").unwrap();
    let res = migrate(&bad_in_rt, &tmp.0.join("bad_in_rt_out"), None);
    assert_eq!(res.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&res.stderr).contains("src/main.rt:2:"),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );

    let bad_unsafe_in = tmp.0.join("bad_unsafe_in");
    fs::create_dir_all(bad_unsafe_in.join("src/parts")).unwrap();
    fs::write(
        bad_unsafe_in.join("src/main.rs"),
        "#[path = \"./parts/table.in\"]\nmod table;\nfn main() {}\n",
    )
    .unwrap();
    fs::write(
        bad_unsafe_in.join("src/parts/table.in"),
        "pub fn f() { unsafe {} }\n",
    )
    .unwrap();
    let res = migrate(&bad_unsafe_in, &tmp.0.join("bad_unsafe_in_out"), None);
    assert_eq!(res.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&res.stderr).contains("src/parts/table.in:1: Unsafe Rust"),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );

    let single = migrate(
        &fixture("edges/module_paths/src/main.rs"),
        &tmp.0.join("single_path_out"),
        None,
    );
    assert_eq!(single.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&single.stderr).contains("convert the crate directory"),
        "{}",
        String::from_utf8_lossy(&single.stderr)
    );
}

#[test]
fn crate_edition_carries_over_for_rs_and_errors_test_deps_are_ignored() {
    let tmp = Scratch::new();
    // Positive: crate_edition = "2021" on .rs crate preserves Rust 2021 temporary drop order.
    let ed_out = tmp.0.join("edition_2021_out");
    success(migrate(&fixture("edges/edition_2021"), &ed_out, None));
    let manifest = fs::read_to_string(ed_out.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("edition = \"2021\""), "{manifest}");
    let report = fs::read_to_string(ed_out.join("MIGRATION.md")).unwrap();
    assert!(
        report.contains("BUILD.bazel:5: crate_edition = \"2021\"") && report.contains("[lowered]"),
        "{report}"
    );
    let run = cargo(&ed_out, "run", &["--quiet"]);
    success(run.clone());
    // In Rust 2021, `variable` drops before `temporary`; in 2024 it is reversed.
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "variable temporary = 1\n"
    );

    // Positive: auxiliary errors_test self-dependency does not reject a stdlib-only library.
    let lib_dir = tmp.0.join("lib_with_errors_test");
    fs::create_dir_all(lib_dir.join("src")).unwrap();
    fs::write(
        lib_dir.join("BUILD.bazel"),
        "rattle_library(\n    name = \"gauges\",\n    deps = [\"//library/std\"],\n)\nerrors_test(\n    name = \"misuses_test\",\n    src = \"misuses.rs\",\n    deps = [\n        \":gauges\",\n        \"//library/std\",\n    ],\n)\n",
    )
    .unwrap();
    fs::write(lib_dir.join("src/lib.rs"), "pub fn ok() -> u8 { 1 }\n").unwrap();
    let lib_out = tmp.0.join("lib_out");
    success(migrate(&lib_dir, &lib_out, None));
    success(cargo(&lib_out, "check", &[]));

    // Negative: unsupported edition value is rejected.
    let bad_ed = tmp.0.join("bad_edition");
    fs::create_dir_all(bad_ed.join("src")).unwrap();
    fs::write(
        bad_ed.join("BUILD.bazel"),
        "program_test(\n    name = \"x\",\n    crate_edition = \"2026\",\n    deps = [\"//library/std\"],\n)\n",
    )
    .unwrap();
    fs::write(bad_ed.join("src/main.rs"), "fn main() {}\n").unwrap();
    let res = migrate(&bad_ed, &tmp.0.join("bad_ed_out"), None);
    assert_eq!(res.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&res.stderr).contains("BUILD.bazel:3: crate_edition"),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
}

#[test]
fn nested_type_and_raw_paths_generate_compilable_dependencies() {
    let temp = Scratch::new();
    let out = temp.0.join("typed");
    success(migrate(&fixture("edges/typed_paths"), &out, None));
    let manifest = fs::read_to_string(out.join("Cargo.toml")).unwrap();
    for name in ["codec", "model_kit", "ext"] {
        assert!(manifest.contains(&format!("crates/{name}")), "{manifest}");
    }
    success(cargo(&out, "check", &["--all-targets"]));
    cargo_clippy_or_check(&out);
}

#[test]
fn inline_module_shadows_only_its_own_dependency() {
    let temp = Scratch::new();
    let out = temp.0.join("scoped");
    success(migrate(&fixture("edges/scoped_paths"), &out, None));
    let manifest = fs::read_to_string(out.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("crates/real_ext"));
    assert!(manifest.contains("crates/auxiliary"));
    for shadowed in ["ext", "helpers", "local"] {
        assert!(!manifest.contains(&format!("crates/{shadowed}")));
        assert!(!out.join("crates").join(shadowed).exists());
    }
    cargo_clippy_or_check(&out);
}

#[test]
fn local_nested_library_crate_converts_and_blocks_on_subcrate_issues() {
    let tmp = Scratch::new();
    // Positive: self-contained nested library crate becomes a Cargo path dependency.
    let out = tmp.0.join("nested_ok");
    success(migrate(&fixture("edges/nested_crate"), &out, None));
    assert!(out.join("crates/below/Cargo.toml").is_file());
    assert!(out.join("crates/below/src/lib.rs").is_file());
    let manifest = fs::read_to_string(out.join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("below = { path = \"crates/below\" }"),
        "{manifest}"
    );
    let run = cargo(&out, "run", &["--quiet"]);
    success(run.clone());
    assert_eq!(String::from_utf8_lossy(&run.stdout), "below\n");

    // Negative: unsafe inside nested crate blocks the entire project and writes nothing.
    let bad = tmp.0.join("nested_unsafe");
    fs::create_dir_all(bad.join("src")).unwrap();
    fs::create_dir_all(bad.join("helper/src")).unwrap();
    fs::write(bad.join("src/main.rs"), "fn main() { helper::run(); }\n").unwrap();
    fs::write(
        bad.join("helper/src/lib.rs"),
        "pub fn run() { unsafe {} }\n",
    )
    .unwrap();
    let bad_out = tmp.0.join("nested_unsafe_out");
    let res = migrate(&bad, &bad_out, None);
    assert_eq!(res.status.code(), Some(1));
    assert!(!bad_out.exists());
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains("helper/src/lib.rs:1: Unsafe Rust"),
        "{stderr}"
    );

    // Negative: .antt proof inside nested crate blocks the entire project and writes nothing.
    let proof_dir = tmp.0.join("nested_proof");
    fs::create_dir_all(proof_dir.join("src")).unwrap();
    fs::create_dir_all(proof_dir.join("helper/src")).unwrap();
    fs::create_dir_all(proof_dir.join("helper/proofs")).unwrap();
    fs::write(
        proof_dir.join("src/main.rs"),
        "fn main() { helper::ok(); }\n",
    )
    .unwrap();
    fs::write(proof_dir.join("helper/src/lib.rs"), "pub fn ok() {}\n").unwrap();
    fs::write(proof_dir.join("helper/proofs/Lib.antt"), "theorem t\n").unwrap();
    let proof_out = tmp.0.join("nested_proof_out");
    let res = migrate(&proof_dir, &proof_out, None);
    assert_eq!(res.status.code(), Some(1));
    assert!(!proof_out.exists());
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains("helper/proofs/Lib.antt:1: AnTT proof/specification file"),
        "{stderr}"
    );
}

#[test]
fn missing_cargo_prints_friendly_hint_and_preserves_converted_project() {
    let tmp = Scratch::new();
    let out = tmp.0.join("word_freq-rs");
    let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            fixture("official/first_programs/word_frequency")
                .to_str()
                .unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--run",
        ])
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(1));
    assert!(out.join("Cargo.toml").is_file());
    assert!(out.join("src/main.rs").is_file());
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains("Conversion complete")
            && stderr.contains("curl https://sh.rustup.rs -sSf | sh")
            && stderr.contains("rustup default stable")
            && stderr.contains("cargo run")
            && !stderr.contains("rustup could not choose"),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn broken_stable_cargo_suggests_repair_and_keeps_source() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = Scratch::new();
    let proxy = tmp.0.join("cargo");
    fs::write(&proxy, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&proxy, fs::Permissions::from_mode(0o755)).unwrap();
    let out = tmp.0.join("converted project");
    let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg(fixture("official/first_programs/word_frequency"))
        .arg("--out")
        .arg(&out)
        .arg("--run")
        .env("PATH", &tmp.0)
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(1));
    assert!(out.join("src/main.rs").is_file());
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains("rustup component add cargo --toolchain stable"),
        "{stderr}"
    );
    assert!(stderr.contains("cargo +stable run"), "{stderr}");
}

fn spawn_mock_http_once(status_line: &str, headers: &str, body: &str) -> String {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
        body.len()
    );
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut req_buf = [0u8; 4096];
            let _ = stream.read(&mut req_buf);
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    format!("http://127.0.0.1:{port}/releases/latest")
}

#[test]
fn update_command_covers_newer_same_prerelease_rate_limit_offline_and_config_preservation() {
    let tmp = Scratch::new();
    let cfg_dir = tmp.0.join("config");
    fs::create_dir_all(&cfg_dir).unwrap();
    // Seed a custom user comment & key to prove config is preserved across update operations.
    fs::write(
        cfg_dir.join("config.toml"),
        "# user note\ncustom_flag = \"keep\"\nauto_update_check = true\n",
    )
    .unwrap();

    // 1. Old -> New stable release prints verified upgrade instructions without silent install.
    let url = spawn_mock_http_once(
        "200 OK",
        "",
        r#"{"tag_name":"v9.9.9","prerelease":false,"draft":false,"html_url":"https://github.com/wnzai/unrattle/releases/tag/v9.9.9"}"#,
    );
    let out = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("update")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_UPDATE_API_URL", &url)
        .env_remove("UNRATTLE_OFFLINE")
        .output()
        .unwrap();
    success(out.clone());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Latest stable:   unrattle 9.9.9")
            && stdout.contains("https://github.com/wnzai/unrattle/releases/tag/v9.9.9")
            && stdout.contains("SHA-256 verified")
            && stdout.contains("preserved across upgrades"),
        "{stdout}"
    );
    assert!(
        out.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 2. Non-TTY pipe & --version never get polluted even when a newer version is cached.
    let ver = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("--version")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .output()
        .unwrap();
    success(ver.clone());
    assert_eq!(
        String::from_utf8_lossy(&ver.stdout).trim(),
        format!("unrattle {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(ver.stderr.is_empty());

    let piped_out = tmp.0.join("piped-rs");
    let piped = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            fixture("plain.rt").to_str().unwrap(),
            "--out",
            piped_out.to_str().unwrap(),
        ])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env_remove("CI")
        .env_remove("NO_UPDATE_NOTIFIER")
        .env_remove("UNRATTLE_NO_UPDATE_CHECK")
        .env_remove("UNRATTLE_OFFLINE")
        .output()
        .unwrap();
    success(piped.clone());
    assert!(
        !String::from_utf8_lossy(&piped.stderr).contains("Update available"),
        "non-TTY pipe must not emit update reminders: {}",
        String::from_utf8_lossy(&piped.stderr)
    );

    // 3. Same version reports up to date.
    let same_url = spawn_mock_http_once(
        "200 OK",
        "",
        &format!(
            r#"{{"tag_name":"v{}","prerelease":false,"draft":false}}"#,
            env!("CARGO_PKG_VERSION")
        ),
    );
    let same = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("check-update")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_UPDATE_API_URL", &same_url)
        .env_remove("UNRATTLE_OFFLINE")
        .output()
        .unwrap();
    success(same.clone());
    assert!(
        String::from_utf8_lossy(&same.stdout).contains("is up to date"),
        "{}",
        String::from_utf8_lossy(&same.stdout)
    );

    // 4. Prerelease is ignored.
    let pre_url = spawn_mock_http_once(
        "200 OK",
        "",
        r#"{"tag_name":"v9.9.9-rc.1","prerelease":true,"draft":false}"#,
    );
    let pre = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["update", "--check"])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_UPDATE_API_URL", &pre_url)
        .env_remove("UNRATTLE_OFFLINE")
        .output()
        .unwrap();
    success(pre.clone());
    assert!(
        String::from_utf8_lossy(&pre.stdout).contains("prereleases are ignored"),
        "{}",
        String::from_utf8_lossy(&pre.stdout)
    );

    // 5. Rate limit (HTTP 429) gives friendly hint and exits 1.
    let rl_url = spawn_mock_http_once(
        "429 Too Many Requests",
        "x-ratelimit-remaining: 0\r\n",
        r#"{"message":"API rate limit exceeded"}"#,
    );
    let rl = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("update")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_UPDATE_API_URL", &rl_url)
        .env_remove("UNRATTLE_OFFLINE")
        .env_remove("GITHUB_TOKEN")
        .output()
        .unwrap();
    assert_eq!(rl.status.code(), Some(1));
    let rl_err = String::from_utf8_lossy(&rl.stderr);
    assert!(
        rl_err.contains("rate limit exceeded") && rl_err.contains("GITHUB_TOKEN"),
        "{rl_err}"
    );

    // 6. Offline mode skips network immediately and reports calmly.
    let off = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("update")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_OFFLINE", "1")
        .output()
        .unwrap();
    assert_eq!(off.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&off.stderr).contains("Offline mode"),
        "{}",
        String::from_utf8_lossy(&off.stderr)
    );

    // 7. Config toggle --disable / --skip / --status preserves custom user keys & comments.
    success(
        Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args(["update", "--disable"])
            .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
            .output()
            .unwrap(),
    );
    success(
        Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args(["update", "--skip", "v9.9.9"])
            .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
            .output()
            .unwrap(),
    );
    let cfg_text = fs::read_to_string(cfg_dir.join("config.toml")).unwrap();
    assert!(
        cfg_text.contains("# user note")
            && cfg_text.contains("custom_flag = \"keep\"")
            && cfg_text.contains("auto_update_check = false")
            && cfg_text.contains("skip_version = \"9.9.9\""),
        "{cfg_text}"
    );
    let st = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["update", "--status"])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .output()
        .unwrap();
    success(st.clone());
    let st_out = String::from_utf8_lossy(&st.stdout);
    assert!(
        st_out.contains("Auto update check: disabled")
            && st_out.contains("Skipped version:   9.9.9"),
        "{st_out}"
    );
}

#[test]
fn output_directory_conflicts_preserve_files_and_guide_next_step() {
    let arg = std::ffi::OsStr::new;
    let tmp = Scratch::new();
    let src = tmp.0.join("src_demo");
    success(unrattle(&[arg("new"), src.as_os_str()], &tmp.0));
    let main_rt = src.join("src/main.rt");
    let orig_rt = fs::read(&main_rt).unwrap();

    // 1. Existing non-empty output directory with user file: preserved, path + next step reported.
    let existing = tmp.0.join("existing_out");
    fs::create_dir(&existing).unwrap();
    let user_file = existing.join("keep_me.txt");
    fs::write(&user_file, b"precious user data").unwrap();
    let res = unrattle(
        &[
            arg("convert"),
            src.as_os_str(),
            arg("--out"),
            existing.as_os_str(),
        ],
        &tmp.0,
    );
    assert_eq!(res.status.code(), Some(2));
    let err = String::from_utf8_lossy(&res.stderr);
    assert!(
        err.contains("existing_out") && err.contains("choose a new --out path"),
        "{err}"
    );
    assert_eq!(fs::read(&user_file).unwrap(), b"precious user data");
    assert_eq!(fs::read(&main_rt).unwrap(), orig_rt);

    // 2. Read-only output directory & read-only parent (Unix non-root).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        struct RestoreMode(PathBuf, u32);
        impl Drop for RestoreMode {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
            }
        }

        let ro_empty = tmp.0.join("ro_empty_out");
        fs::create_dir(&ro_empty).unwrap();
        let _restore_empty = RestoreMode(ro_empty.clone(), 0o755);
        fs::set_permissions(&ro_empty, fs::Permissions::from_mode(0o555)).unwrap();

        let ro_res = unrattle(
            &[
                arg("convert"),
                src.as_os_str(),
                arg("--out"),
                ro_empty.as_os_str(),
            ],
            &tmp.0,
        );
        assert_eq!(ro_res.status.code(), Some(2));
        let ro_err = String::from_utf8_lossy(&ro_res.stderr);
        assert!(
            ro_err.contains("ro_empty_out")
                && ro_err.contains("check directory permissions or choose a writable --out path"),
            "{ro_err}"
        );
        assert_eq!(fs::read(&main_rt).unwrap(), orig_rt);

        let ro_parent = tmp.0.join("ro_parent");
        fs::create_dir(&ro_parent).unwrap();
        let _restore_parent = RestoreMode(ro_parent.clone(), 0o755);
        fs::set_permissions(&ro_parent, fs::Permissions::from_mode(0o555)).unwrap();
        let ro_child = ro_parent.join("new_out");
        // Skip only if running as root (where chmod 555 parent is still writable).
        if fs::create_dir(&ro_child).is_err() {
            let parent_res = unrattle(
                &[
                    arg("convert"),
                    src.as_os_str(),
                    arg("--out"),
                    ro_child.as_os_str(),
                ],
                &tmp.0,
            );
            assert_eq!(parent_res.status.code(), Some(2));
            let parent_err = String::from_utf8_lossy(&parent_res.stderr);
            assert!(
                parent_err.contains("ro_parent")
                    && parent_err
                        .contains("check directory permissions or choose a writable --out path"),
                "{parent_err}"
            );
        } else {
            let _ = fs::remove_dir(&ro_child);
        }
    }
}

#[test]
fn concurrent_convert_same_out_never_corrupts_and_guides_loser() {
    let arg = std::ffi::OsStr::new;
    let tmp = Scratch::new();
    let crate_a = tmp.0.join("crate_a");
    let crate_b = tmp.0.join("crate_b");
    fs::create_dir_all(crate_a.join("src")).unwrap();
    fs::create_dir_all(crate_b.join("src")).unwrap();

    let mut mods_a = String::from("#![dialect(Rust)]\n");
    let mut mods_b = String::from("#![dialect(Rust)]\n");
    for i in 0..24 {
        mods_a.push_str(&format!("mod a{i};\n"));
        mods_b.push_str(&format!("mod b{i};\n"));
        fs::write(
            crate_a.join(format!("src/a{i}.rt")),
            format!("#![dialect(Rust)]\npub fn fa{i}() -> u32 {{ {i} }}\n"),
        )
        .unwrap();
        fs::write(
            crate_b.join(format!("src/b{i}.rt")),
            format!(
                "#![dialect(Rust)]\npub fn fb{i}() -> u32 {{ {} }}\n",
                i + 100
            ),
        )
        .unwrap();
    }
    mods_a.push_str("fn main() { println!(\"A\"); }\n");
    mods_b.push_str("fn main() { println!(\"B\"); }\n");
    fs::write(crate_a.join("src/main.rt"), mods_a).unwrap();
    fs::write(crate_b.join("src/main.rt"), mods_b).unwrap();

    for trial in 0..6 {
        let out = tmp.0.join(format!("race_out_{trial}"));
        if trial % 2 == 1 {
            fs::create_dir(&out).unwrap();
        }
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let run_one =
            |src: PathBuf, out: PathBuf, cwd: PathBuf, b: std::sync::Arc<std::sync::Barrier>| {
                std::thread::spawn(move || {
                    b.wait();
                    unrattle(
                        &[
                            arg("convert"),
                            src.as_os_str(),
                            arg("--out"),
                            out.as_os_str(),
                        ],
                        &cwd,
                    )
                })
            };
        let t1 = run_one(crate_a.clone(), out.clone(), tmp.0.clone(), barrier.clone());
        let t2 = run_one(crate_b.clone(), out.clone(), tmp.0.clone(), barrier);
        let r1 = t1.join().unwrap();
        let r2 = t2.join().unwrap();

        let ok_count = usize::from(r1.status.success()) + usize::from(r2.status.success());
        assert_eq!(ok_count, 1, "exactly one concurrent convert must win");
        let loser = if r1.status.success() { &r2 } else { &r1 };
        assert_eq!(loser.status.code(), Some(2));
        let loser_err = String::from_utf8_lossy(&loser.stderr);
        assert!(
            loser_err.contains("choose a new --out path")
                && loser_err.contains("never overwrites files"),
            "loser error must include actionable next step: {loser_err}"
        );

        let src_entries: Vec<String> = fs::read_dir(out.join("src"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        let has_a = src_entries.iter().any(|n| n.starts_with('a'));
        let has_b = src_entries.iter().any(|n| n.starts_with('b'));
        assert!(
            has_a ^ has_b,
            "output files must not interleave: {src_entries:?}"
        );
        assert_eq!(src_entries.len(), 25, "all winner files must be present");

        let leftovers: Vec<String> = fs::read_dir(&tmp.0)
            .unwrap()
            .filter_map(|e| {
                let name = e.ok()?.file_name().to_string_lossy().into_owned();
                name.starts_with(".unrattle-").then_some(name)
            })
            .collect();
        assert!(
            leftovers.is_empty(),
            "no staging directories may remain: {leftovers:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn symlink_input_directory_converts_and_blocks_output_inside_target() {
    use std::os::unix::fs::symlink;

    let arg = std::ffi::OsStr::new;
    let tmp = Scratch::new();
    let real_dir = tmp.0.join("real_crate");
    success(unrattle(&[arg("new"), real_dir.as_os_str()], &tmp.0));
    let link_dir = tmp.0.join("link_crate");
    symlink(&real_dir, &link_dir).unwrap();

    // Symlink input directory converts cleanly to external --out.
    let ext_out = tmp.0.join("link_out");
    success(unrattle(
        &[
            arg("convert"),
            link_dir.as_os_str(),
            arg("--out"),
            ext_out.as_os_str(),
        ],
        &tmp.0,
    ));
    assert!(ext_out.join("Cargo.toml").is_file());
    assert!(ext_out.join("src/main.rs").is_file());

    // Symlink input directory rejects --out inside the resolved target directory.
    let inside_out = real_dir.join("nested_out");
    let bad = unrattle(
        &[
            arg("convert"),
            link_dir.as_os_str(),
            arg("--out"),
            inside_out.as_os_str(),
        ],
        &tmp.0,
    );
    assert_eq!(bad.status.code(), Some(2));
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(
        err.contains("output directory must be outside the input directory"),
        "{err}"
    );
}

#[test]
fn non_ascii_out_of_line_modules_lower_with_path_and_compile_cleanly() {
    let tmp = Scratch::new();
    let src_dir = tmp.0.join("unicode_mods");
    fs::create_dir_all(src_dir.join("src/sub")).unwrap();
    fs::create_dir_all(src_dir.join("src/outer/目录")).unwrap();
    fs::write(
        src_dir.join("src/main.rt"),
        "\u{feff}#![dialect(Rust)]\r\nmod 数学;\r\nmod sub;\r\nmod outer {\r\n    pub mod 目录;\r\n}\r\nfn main() -> u8 {\r\n    let v = 数学::计算(20, 2) + sub::val() + outer::目录::n();\r\n    println!(\"{v}\");\r\n    if v == 42 { return 0; }\r\n    1\r\n}\r\n",
    )
    .unwrap();
    fs::write(
        src_dir.join("src/数学.rt"),
        "pub fn 计算(a: u32, b: u32) -> u32 { a + b }\n",
    )
    .unwrap();
    fs::write(
        src_dir.join("src/sub.rt"),
        "mod 辅助;\npub fn val() -> u32 { 辅助::ten() }\n",
    )
    .unwrap();
    fs::write(
        src_dir.join("src/sub/辅助.rt"),
        "pub fn ten() -> u32 { 10 }\n",
    )
    .unwrap();
    fs::write(
        src_dir.join("src/outer/目录/mod.rt"),
        "mod 内层;\npub fn n() -> u32 { 内层::ten() }\n",
    )
    .unwrap();
    fs::write(
        src_dir.join("src/outer/目录/内层.rt"),
        "pub fn ten() -> u32 { 10 }\n",
    )
    .unwrap();

    let out = tmp.0.join("unicode_mods-rs");
    success(migrate(&src_dir, &out, None));
    let main_rs = fs::read_to_string(out.join("src/main.rs")).unwrap();
    assert!(main_rs.contains("#[path = \"数学.rs\"]"), "{main_rs}");
    assert!(main_rs.contains("#[path = \"目录/mod.rs\"]"), "{main_rs}");
    let sub_rs = fs::read_to_string(out.join("src/sub.rs")).unwrap();
    assert!(sub_rs.contains("#[path = \"sub/辅助.rs\"]"), "{sub_rs}");
    let run = cargo(&out, "run", &["--quiet"]);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "42");
    success(run);

    // A non-ASCII file module (`foo.rt`) that declares out-of-line submodules must reject
    // with E0754 guidance rather than emitting broken Rust.
    let bad_dir = tmp.0.join("unicode_mod_with_child");
    fs::create_dir_all(bad_dir.join("src/父模块")).unwrap();
    fs::write(
        bad_dir.join("src/main.rt"),
        "#![dialect(Rust)]\nmod 父模块;\nfn main() {}\n",
    )
    .unwrap();
    fs::write(bad_dir.join("src/父模块.rt"), "pub mod child;\n").unwrap();
    fs::write(
        bad_dir.join("src/父模块/child.rt"),
        "pub const X: u8 = 1;\n",
    )
    .unwrap();
    let bad_out = tmp.0.join("bad_out");
    let bad = migrate(&bad_dir, &bad_out, None);
    assert_eq!(bad.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("E0754") && stderr.contains("src/main.rt:2:"),
        "{stderr}"
    );
    assert!(!bad_out.exists());
}

#[test]
fn pinned_reference_does_not_emit_spurious_same_line_syntax_noise() {
    let tmp = Scratch::new();
    let out = tmp.0.join("pinned-out");
    let res = migrate(&fixture("rejected/pinned.rt"), &out, None);
    assert_eq!(res.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&res.stderr);
    let rejected_lines: Vec<&str> = stderr
        .lines()
        .filter(|line| line.ends_with("[rejected]"))
        .collect();
    assert_eq!(rejected_lines.len(), 1, "{stderr}");
    assert!(
        rejected_lines[0].contains("pinned.rt:11:") && rejected_lines[0].contains("&pin"),
        "{stderr}"
    );
}

#[test]
fn doctor_check_update_and_convert_json_offline_quiet_work_and_stay_silent() {
    let tmp = Scratch::new();
    let cfg_dir = tmp.0.join("cfg");
    let cache_dir = tmp.0.join("cache");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&cache_dir).unwrap();

    // 1. `unrattle doctor --offline --json` succeeds when rustc/cargo are on PATH.
    let doc_off = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["doctor", "--offline", "--json"])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_CACHE_DIR", &cache_dir)
        .output()
        .unwrap();
    success(doc_off.clone());
    let doc_off_out = String::from_utf8_lossy(&doc_off.stdout);
    assert!(
        doc_off_out.contains("\"status\":\"offline\"")
            && doc_off_out.contains("\"ready\":true")
            && doc_off_out.contains("\"check_interval_secs\":21600"),
        "{doc_off_out}"
    );
    assert!(doc_off.stderr.is_empty());

    // 2. `unrattle doctor` against mock HTTP returning newer release reports update + toolchain OK.
    let new_url = spawn_mock_http_once(
        "200 OK",
        "",
        r#"{"tag_name":"v9.9.9","prerelease":false,"draft":false,"html_url":"https://github.com/wnzai/unrattle/releases/tag/v9.9.9"}"#,
    );
    let doc_new = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("doctor")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_CACHE_DIR", &cache_dir)
        .env("UNRATTLE_UPDATE_API_URL", &new_url)
        .env_remove("UNRATTLE_OFFLINE")
        .output()
        .unwrap();
    success(doc_new.clone());
    let doc_new_out = String::from_utf8_lossy(&doc_new.stdout);
    assert!(
        doc_new_out.contains("UPDATE AVAILABLE")
            && doc_new_out.contains("9.9.9")
            && doc_new_out.contains("rustc:")
            && doc_new_out.contains("cargo:")
            && doc_new_out.contains("TTL: 6h"),
        "{doc_new_out}"
    );
    assert!(cache_dir.join("update-state.toml").is_file());

    // 3. `unrattle doctor --offline` exits 1 when rustc/cargo are missing from PATH.
    let doc_no_rust = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["doctor", "--offline"])
        .env("PATH", "")
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .output()
        .unwrap();
    assert_eq!(doc_no_rust.status.code(), Some(1));
    let doc_no_rust_out = String::from_utf8_lossy(&doc_no_rust.stdout);
    assert!(
        doc_no_rust_out.contains("rustc:     MISSING")
            && doc_no_rust_out.contains("cargo:     MISSING"),
        "{doc_no_rust_out}"
    );

    // 4. `--check-update --json` against mock HTTP returning newer release.
    let chk_url = spawn_mock_http_once(
        "200 OK",
        "",
        r#"{"tag_name":"v9.9.9","prerelease":false,"draft":false,"html_url":"https://github.com/wnzai/unrattle/releases/tag/v9.9.9"}"#,
    );
    let chk_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["--check-update", "--json"])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_CACHE_DIR", &cache_dir)
        .env("UNRATTLE_UPDATE_API_URL", &chk_url)
        .env_remove("UNRATTLE_OFFLINE")
        .output()
        .unwrap();
    success(chk_json.clone());
    let chk_out = String::from_utf8_lossy(&chk_json.stdout);
    assert!(
        chk_out.contains("\"status\":\"update_available\"")
            && chk_out.contains("\"update_available\":true")
            && chk_out.contains("\"latest\":\"9.9.9\""),
        "{chk_out}"
    );
    assert!(chk_json.stderr.is_empty());

    // 5. `convert --json` emits structured readiness summary for both convertible and blocked inputs,
    //    with zero stderr update noise.
    let ok_out = tmp.0.join("json-ok");
    let ok_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            fixture("samples/modules").to_str().unwrap(),
            "--out",
            ok_out.to_str().unwrap(),
            "--json",
        ])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_CACHE_DIR", &cache_dir)
        .output()
        .unwrap();
    success(ok_json.clone());
    let ok_stdout = String::from_utf8_lossy(&ok_json.stdout);
    assert!(
        ok_stdout.contains("\"write\":true")
            && ok_stdout.contains("\"convertible_pct\":100")
            && ok_stdout.contains("\"convertible_files\":4")
            && ok_stdout.contains("# UnRattle Migration Readiness"),
        "{ok_stdout}"
    );
    assert!(ok_json.stderr.is_empty());

    let bad_out = tmp.0.join("json-bad");
    let bad_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            fixture("rejected/contract.rt").to_str().unwrap(),
            "--out",
            bad_out.to_str().unwrap(),
            "--json",
        ])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_CACHE_DIR", &cache_dir)
        .output()
        .unwrap();
    assert_eq!(bad_json.status.code(), Some(1));
    assert!(!bad_out.exists());
    let bad_stdout = String::from_utf8_lossy(&bad_json.stdout);
    assert!(
        bad_stdout.contains("\"write\":false")
            && bad_stdout.contains("\"convertible_pct\":0")
            && bad_stdout.contains("\"blocker_items\":2")
            && bad_stdout.contains("contract.rt:3"),
        "{bad_stdout}"
    );
    assert!(bad_json.stderr.is_empty());

    // 6. `--quiet` produces empty stdout on success, and `--offline` rejects GitHub URLs.
    let quiet_out = tmp.0.join("quiet-ok");
    let quiet_res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            fixture("plain.rt").to_str().unwrap(),
            "--out",
            quiet_out.to_str().unwrap(),
            "--quiet",
            "--offline",
        ])
        .env("UNRATTLE_CONFIG_DIR", &cfg_dir)
        .env("UNRATTLE_CACHE_DIR", &cache_dir)
        .output()
        .unwrap();
    success(quiet_res.clone());
    assert!(quiet_res.stdout.is_empty());
    assert!(quiet_res.stderr.is_empty());

    let gh_offline = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            "https://github.com/anthropics/rattle/blob/main/rattle/tests/first_programs/word_frequency/src/main.rt",
            "--offline",
        ])
        .output()
        .unwrap();
    assert_eq!(gh_offline.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&gh_offline.stderr).contains("offline mode"),
        "{}",
        String::from_utf8_lossy(&gh_offline.stderr)
    );
}

#[test]
fn track_d_adversarial_regressions_are_guarded() {
    let tmp = Scratch::new();

    // 1. ASCII ambiguous module layout (src/dup.rt + src/dup/mod.rt) must be rejected (E0761).
    let ambig = tmp.0.join("ascii_ambig");
    fs::create_dir_all(ambig.join("src/dup")).unwrap();
    fs::write(
        ambig.join("src/main.rt"),
        "#![dialect(Rust)]\nmod dup;\nfn main() { let _ = dup::X; }\n",
    )
    .unwrap();
    fs::write(ambig.join("src/dup.rt"), "pub const X: u8 = 1;\n").unwrap();
    fs::write(ambig.join("src/dup/mod.rt"), "pub const X: u8 = 2;\n").unwrap();
    let ambig_out = tmp.0.join("ascii_ambig_out");
    let ambig_res = migrate(&ambig, &ambig_out, None);
    assert_eq!(ambig_res.status.code(), Some(1));
    assert!(!ambig_out.exists());
    let ambig_err = String::from_utf8_lossy(&ambig_res.stderr);
    assert!(
        ambig_err.contains("src/main.rt:2:")
            && ambig_err.contains("ambiguous")
            && ambig_err.contains("E0761"),
        "{ambig_err}"
    );

    // 2. Circular #[path] module dependencies (a.rs <-> b.rs and self-loop) must be rejected.
    let cyclic = tmp.0.join("cyclic_mod");
    fs::create_dir_all(cyclic.join("src")).unwrap();
    fs::write(
        cyclic.join("src/main.rs"),
        "mod a;\nfn main() { let _ = a::X; }\n",
    )
    .unwrap();
    fs::write(
        cyclic.join("src/a.rs"),
        "#[path = \"b.rs\"]\npub mod b;\npub const X: u8 = 1;\n",
    )
    .unwrap();
    fs::write(
        cyclic.join("src/b.rs"),
        "#[path = \"a.rs\"]\npub mod a;\npub const Y: u8 = 2;\n",
    )
    .unwrap();
    let cyclic_out = tmp.0.join("cyclic_mod_out");
    let cyclic_res = migrate(&cyclic, &cyclic_out, None);
    assert_eq!(cyclic_res.status.code(), Some(1));
    assert!(!cyclic_out.exists());
    let cyclic_err = String::from_utf8_lossy(&cyclic_res.stderr);
    assert!(
        cyclic_err.contains("src/b.rs:1:")
            && cyclic_err.contains("circular module dependency")
            && cyclic_err.contains("src/a.rs -> src/b.rs -> src/a.rs"),
        "{cyclic_err}"
    );

    // Self-loop #[path] must also be rejected.
    let self_loop = tmp.0.join("self_loop");
    fs::create_dir_all(self_loop.join("src")).unwrap();
    fs::write(
        self_loop.join("src/main.rs"),
        "#[path = \"main.rs\"]\nmod again;\nfn main() {}\n",
    )
    .unwrap();
    let self_out = tmp.0.join("self_loop_out");
    let self_res = migrate(&self_loop, &self_out, None);
    assert_eq!(self_res.status.code(), Some(1));
    assert!(!self_out.exists());
    let self_err = String::from_utf8_lossy(&self_res.stderr);
    assert!(
        self_err.contains("src/main.rs:1:") && self_err.contains("circular module dependency"),
        "{self_err}"
    );

    // 3. --checked u128 contracts must not emit unnecessary `as u128` casts and pass clippy -D warnings.
    let u128_file = tmp.0.join("u128_checked.rt");
    fs::write(
        &u128_file,
        "#![dialect(Rust)]\n\nfn exact_big(x: u128) -> u128\n    requires { x ≡ 42 }\n    ensures { result ≡ 42 }\n{ x }\n\nfn main() {\n    assert_eq!(exact_big(42), 42);\n}\n",
    )
    .unwrap();
    let u128_out = tmp.0.join("u128_checked_out");
    success(migrate(&u128_file, &u128_out, Some("--checked")));
    let u128_rs = fs::read_to_string(u128_out.join("src/main.rs")).unwrap();
    assert!(
        !u128_rs.contains("as ::core::primitive::u128") && u128_rs.contains("value == 42u128"),
        "{u128_rs}"
    );
    // 4. Single-file package name matches valid file stem and falls back for invalid stems.
    let u128_toml = fs::read_to_string(u128_out.join("Cargo.toml")).unwrap();
    assert!(u128_toml.contains("name = \"u128_checked\""), "{u128_toml}");
    cargo_clippy_or_check(&u128_out);
    success(cargo(&u128_out, "run", &["--quiet"]));

    let invalid_stem = tmp.0.join("123-bad.rt");
    fs::write(&invalid_stem, "#![dialect(Rust)]\nfn main() {}\n").unwrap();
    let invalid_out = tmp.0.join("invalid_stem_out");
    success(migrate(&invalid_stem, &invalid_out, None));
    let invalid_toml = fs::read_to_string(invalid_out.join("Cargo.toml")).unwrap();
    assert!(
        invalid_toml.contains("name = \"migrated-rattle\""),
        "{invalid_toml}"
    );

    // 5. Nested .rt library crate diagnostic entry points to real sub_lib/src/lib.rt, not .rs.
    let nested = tmp.0.join("nested_rt_app");
    fs::create_dir_all(nested.join("src")).unwrap();
    fs::create_dir_all(nested.join("sub_lib/src")).unwrap();
    fs::write(
        nested.join("src/main.rt"),
        "#![dialect(Rust)]\nfn main() { assert_eq!(sub_lib::val(), 9); }\n",
    )
    .unwrap();
    fs::write(
        nested.join("sub_lib/src/lib.rt"),
        "#![dialect(Rust)]\npub fn val() -> u8 { 9 }\n",
    )
    .unwrap();
    fs::write(
        nested.join("BUILD.bazel"),
        "program_test(name = \"nested_rt_app\", deps = [\"//library/std\", \"//tests/sub_lib\"])\n",
    )
    .unwrap();
    fs::write(
        nested.join("sub_lib/BUILD.bazel"),
        "rattle_library(name = \"sub_lib\", deps = [\"//library/std\"])\n",
    )
    .unwrap();
    let nested_out = tmp.0.join("nested_rt_out");
    let nested_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            nested.to_str().unwrap(),
            "--out",
            nested_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    success(nested_json.clone());
    let nested_stdout = String::from_utf8_lossy(&nested_json.stdout);
    assert!(
        nested_stdout.contains("\"file\":\"sub_lib/src/lib.rt\"")
            && !nested_stdout.contains("\"file\":\"sub_lib/src/lib.rs\""),
        "{nested_stdout}"
    );
    cargo_clippy_or_check(&nested_out);
}

#[test]
fn blocked_conversion_prints_actionable_next_step_and_keeps_json_clean() {
    let tmp = Scratch::new();
    let bad = tmp.0.join("malformed.rt");
    fs::write(&bad, "#![dialect(Rust)]\nfn main( {\n").unwrap();

    let out = tmp.0.join("out");
    let blocked = migrate(&bad, &out, None);
    assert_eq!(blocked.status.code(), Some(1));
    assert!(!out.exists());
    let stderr = String::from_utf8_lossy(&blocked.stderr);
    assert!(stderr.contains("No project written."), "{stderr}");
    assert!(
        stderr.contains("Next: fix the [rejected] file:line items above and retry, or pass --audit to write MIGRATION.md."),
        "{stderr}"
    );

    // Following the Next: hint with --audit writes MIGRATION.md and exits 0.
    let audit_out = tmp.0.join("audit-out");
    let audited = migrate(&bad, &audit_out, Some("--audit"));
    assert_eq!(audited.status.code(), Some(0));
    assert!(audit_out.join("MIGRATION.md").is_file());

    // --json mode stays strictly machine-readable with zero stderr noise.
    let json_out = tmp.0.join("json-out");
    let json_run = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            bad.to_str().unwrap(),
            "--out",
            json_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(json_run.status.code(), Some(1));
    assert!(json_run.stderr.is_empty(), "{:?}", json_run.stderr);
    let stdout = String::from_utf8_lossy(&json_run.stdout);
    assert!(stdout.starts_with("{\"write\":false,"), "{stdout}");
}

#[test]
fn local_zip_input_reports_extract_and_playground_hint_without_modifying_file() {
    let tmp = Scratch::new();
    for name in ["sample.zip", "ARCHIVE.ZIP"] {
        let archive = tmp.0.join(name);
        let original =
            b"PK\x05\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";
        fs::write(&archive, original).unwrap();

        let out = tmp.0.join(format!("out-{name}"));
        let run = migrate(&archive, &out, None);
        assert_eq!(run.status.code(), Some(2), "{name}");
        assert!(!out.exists(), "{name}");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(
            stderr.contains("expected a .rt, .rs, .antt file or directory"),
            "{name}: {stderr}"
        );
        assert!(
            stderr.contains("extract the archive first") && stderr.contains("Playground"),
            "{name}: {stderr}"
        );
        assert_eq!(fs::read(&archive).unwrap(), original, "{name}");
    }
}

#[test]
fn cfg_test_raw_ident_doc_checked_and_keyword_pkg_compile_clippy_clean_with_suggestions() {
    let tmp = Scratch::new();

    // 1. #[cfg(test)] non-ASCII module + raw-ident module `mod r#match;` + doc-commented --checked contract.
    let crate_dir = tmp.0.join("match");
    fs::create_dir_all(crate_dir.join("src")).unwrap();
    fs::write(
        crate_dir.join("src/main.rt"),
        "#![dialect(Rust)]\nmod r#match;\n#[cfg(test)]\nmod テスト;\n\n/// Documented function with checked contract.\nfn only_seven(x: u8) -> u8\n    requires { x ≡ 7 }\n    ensures { result ≡ 7 }\n{\n    x\n}\n\nfn main() {\n    assert_eq!(only_seven(7) + r#match::val(), 10);\n}\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/match.rt"),
        "pub fn val() -> u8 {\n    3\n}\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/テスト.rt"),
        "#[test]\nfn works() {\n    assert_eq!(super::only_seven(7), 7);\n}\n",
    )
    .unwrap();

    let out = tmp.0.join("match-out");
    let json_run = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            crate_dir.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--checked",
            "--json",
        ])
        .output()
        .unwrap();
    success(json_run.clone());
    let stdout = String::from_utf8_lossy(&json_run.stdout);
    assert!(
        stdout.contains("\"write\":true")
            && stdout.contains("\"suggestion\":")
            && stdout.contains("E0754"),
        "{stdout}"
    );
    // Keyword crate name `match` falls back safely to `migrated-rattle`.
    let manifest = fs::read_to_string(out.join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("name = \"migrated-rattle\""),
        "{manifest}"
    );
    let main_rs = fs::read_to_string(out.join("src/main.rs")).unwrap();
    assert!(main_rs.contains("#[path = \"テスト.rs\"]"), "{main_rs}");
    let report = fs::read_to_string(out.join("MIGRATION.md")).unwrap();
    assert!(report.contains("fix: "), "{report}");
    cargo_clippy_or_check(&out);
    success(cargo(&out, "test", &[]));
    success(cargo(&out, "run", &["--quiet"]));

    // 2. Missing #[cfg(test)] out-of-line module must be rejected with col, snippet, and suggestion.
    let bad_test_dir = tmp.0.join("missing_cfg_test");
    fs::create_dir_all(bad_test_dir.join("src")).unwrap();
    fs::write(
        bad_test_dir.join("src/main.rt"),
        "#![dialect(Rust)]\n#[cfg(test)]\nmod missing_tests;\nfn main() {}\n",
    )
    .unwrap();
    let bad_out = tmp.0.join("missing_cfg_test-out");
    let bad_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            bad_test_dir.to_str().unwrap(),
            "--out",
            bad_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(bad_json.status.code(), Some(1));
    assert!(!bad_out.exists());
    let bad_stdout = String::from_utf8_lossy(&bad_json.stdout);
    assert!(
        bad_stdout.contains("\"line\":3")
            && bad_stdout.contains("\"col\":5")
            && bad_stdout.contains("\"snippet\":\"mod missing_tests;\"")
            && bad_stdout.contains("\"suggestion\":\"Add `src/missing_tests.rt`"),
        "{bad_stdout}"
    );
}

#[test]
fn invalid_source_utf8_reports_the_first_bad_line_and_recovery() {
    let scratch = Scratch::new();
    let input = scratch.0.join("bad.rt");
    let mut bytes = b"// valid\r\n".repeat(67);
    bytes.extend_from_slice(b"// \xff\n// \xff");
    fs::write(&input, bytes).unwrap();
    let result = migrate(&input, &scratch.0.join("output"), None);
    assert!(!result.status.success());
    let diagnostics = String::from_utf8(result.stderr).unwrap();
    assert!(diagnostics.contains("bad.rt:68"), "{diagnostics}");
    assert!(
        diagnostics.contains("Re-save the file as UTF-8"),
        "{diagnostics}"
    );
}

#[test]
fn adversarial_matrix_stack_safety_malformed_cycles_diamonds_and_clippy_clean() {
    let tmp = Scratch::new();

    // 1. Deep nesting (parens, blocks, generics, inline modules) rejects cleanly without stack overflow.
    for (name, src) in [
        (
            "deep_parens.rt",
            format!(
                "#![dialect(Rust)]\nfn main() {{ let _ = {}1{}; }}\n",
                "(".repeat(2500),
                ")".repeat(2500)
            ),
        ),
        (
            "deep_blocks.rt",
            format!(
                "#![dialect(Rust)]\nfn main() {}1;{}\n",
                "{".repeat(2500),
                "}".repeat(2500)
            ),
        ),
        (
            "deep_generics.rt",
            format!(
                "#![dialect(Rust)]\ntype T = {}u8{};\nfn main() {{}}\n",
                "Option<".repeat(400),
                ">".repeat(400)
            ),
        ),
        (
            "deep_mods.rt",
            format!(
                "#![dialect(Rust)]\n{}pub const X: u8 = 1;{}\nfn main() {{}}\n",
                (0..400).map(|i| format!("mod m{i} {{")).collect::<String>(),
                "}".repeat(400)
            ),
        ),
    ] {
        let file = tmp.0.join(name);
        fs::write(&file, src).unwrap();
        let out = tmp.0.join(format!("out-{name}"));
        let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args([
                "convert",
                file.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--json",
            ])
            .output()
            .unwrap();
        assert_eq!(res.status.code(), Some(1), "{name}");
        assert!(!out.exists(), "{name}");
        let stdout = String::from_utf8_lossy(&res.stdout);
        assert!(
            stdout.contains("\"write\":false") && stdout.contains("stack-safety limit"),
            "{name}: {stdout}"
        );
    }

    // 2. Malformed unterminated block comment & raw string report exact line/col.
    let unterm_comment = tmp.0.join("unterm_comment.rt");
    fs::write(
        &unterm_comment,
        "#![dialect(Rust)]\n// line 2\n/* outer /* inner */\nfn main() {}\n",
    )
    .unwrap();
    let uc_res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            unterm_comment.to_str().unwrap(),
            "--out",
            tmp.0.join("out-uc").to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(uc_res.status.code(), Some(1));
    let uc_out = String::from_utf8_lossy(&uc_res.stdout);
    assert!(
        uc_out.contains("\"line\":3") && uc_out.contains("\"col\":1"),
        "{uc_out}"
    );

    let unterm_raw = tmp.0.join("unterm_raw.rt");
    fs::write(
        &unterm_raw,
        "#![dialect(Rust)]\nfn main() {\n    let _ = r##\"unclosed\"#;\n}\n",
    )
    .unwrap();
    let ur_res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            unterm_raw.to_str().unwrap(),
            "--out",
            tmp.0.join("out-ur").to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(ur_res.status.code(), Some(1));
    let ur_out = String::from_utf8_lossy(&ur_res.stdout);
    assert!(
        ur_out.contains("\"line\":3") && ur_out.contains("\"col\":13"),
        "{ur_out}"
    );

    // 3. Deep 250-module chain with a cycle back-edge at the end is rejected iteratively (stack-safe).
    let deep_cycle = tmp.0.join("deep_cycle");
    fs::create_dir_all(deep_cycle.join("src")).unwrap();
    fs::write(
        deep_cycle.join("src/main.rs"),
        "#[path = \"m_0000.rs\"]\nmod m0;\nfn main() {}\n",
    )
    .unwrap();
    for i in 0..250 {
        let body = if i + 1 < 250 {
            format!("#[path = \"m_{:04}.rs\"]\npub mod next;\n", i + 1)
        } else {
            "#[path = \"m_0000.rs\"]\npub mod loop_back;\n".to_owned()
        };
        fs::write(deep_cycle.join(format!("src/m_{i:04}.rs")), body).unwrap();
    }
    let dc_out = tmp.0.join("out-dc");
    let dc_res = migrate(&deep_cycle, &dc_out, None);
    assert_eq!(dc_res.status.code(), Some(1));
    assert!(!dc_out.exists());
    let dc_err = String::from_utf8_lossy(&dc_res.stderr);
    assert!(
        dc_err.contains("src/m_0249.rs:1:") && dc_err.contains("circular module dependency"),
        "{dc_err}"
    );

    // 4. Diamond #[path] DAG is allowed and passes cargo check + cargo test.
    let diamond = tmp.0.join("diamond_dag");
    fs::create_dir_all(diamond.join("src")).unwrap();
    fs::write(
        diamond.join("src/main.rs"),
        "mod left;\nmod right;\nfn main() { assert_eq!(left::shared::VAL + right::shared::VAL, 14); }\n",
    )
    .unwrap();
    fs::write(
        diamond.join("src/left.rs"),
        "#[path = \"shared.rs\"]\npub mod shared;\n",
    )
    .unwrap();
    fs::write(
        diamond.join("src/right.rs"),
        "#[path = \"shared.rs\"]\npub mod shared;\n",
    )
    .unwrap();
    fs::write(diamond.join("src/shared.rs"), "pub const VAL: u8 = 7;\n").unwrap();
    let dia_out = tmp.0.join("out-dia");
    success(migrate(&diamond, &dia_out, None));
    success(cargo(&dia_out, "check", &["--all-targets"]));
    success(cargo(&dia_out, "run", &["--quiet"]));

    // 5. Complex realistic Rattle edge-case crate (Unicode path + BOM + CRLF + nested comments +
    //    raw strings + raw C strings + nested generics/closures + Unicode --checked with inner docs +
    //    fn main() -> u8 + nested async fn) compiles with ZERO clippy warnings and passes cargo test!
    let complex = tmp.0.join("边界 综合 测试");
    fs::create_dir_all(complex.join("src")).unwrap();
    fs::write(
        complex.join("src/main.rt"),
        "\u{feff}#![dialect(Rust)]\r\n/* outer /* nested */ comment */\r\nmod 数学;\r\nmod 异步;\r\n\r\nfn 核验(数量: u8) -> u8\r\n    ensures { result ≡ 7 }\r\n    requires { 数量 ≡ 7 }\r\n{\r\n    //! Inner doc comment inside checked fn.\r\n    数量\r\n}\r\n\r\nfn main() -> u8 {\r\n    let raw = r##\"unsafe requires { x } /* not comment */\"##;\r\n    let raw_c = cr#\"unsafe ghost /* not comment */\"#;\r\n    let sum = 数学::求和::<u32>(&[1, 2, 3], |x| x * 2);\r\n    let ok = sum == 12 && 核验(7) == 7 && raw.len() + raw_c.to_bytes().len() > 0;\r\n    异步::check_send();\r\n    u8::from(!ok)\r\n}\r\n",
    )
    .unwrap();
    fs::write(
        complex.join("src/数学.rt"),
        "pub fn 求和<T>(items: &[T], f: impl Fn(T) -> T) -> T\nwhere\n    T: Copy + Default + std::ops::Add<Output = T>,\n{\n    items.iter().copied().fold(T::default(), |acc, x| acc + f(x))\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums_doubled() {\n        assert_eq!(求和(&[2u32, 3u32], |x| x * 2), 10);\n    }\n}\n",
    )
    .unwrap();
    fs::write(
        complex.join("src/异步.rt"),
        "use std::future::Future;\nuse std::rc::Rc;\n\nasync fn ready() {}\n\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    async fn inner() {\n        ready().await;\n    }\n    x = Rc::new(2u8);\n    let _ = (x, inner);\n}\n\nfn require_send(_: impl Future<Output = ()> + Send) {}\n\npub fn check_send() {\n    require_send(outer());\n}\n",
    )
    .unwrap();

    let complex_out = tmp.0.join("out-complex");
    success(migrate(&complex, &complex_out, Some("--checked")));
    cargo_clippy_or_check(&complex_out);
    success(cargo(&complex_out, "test", &[]));
    success(cargo(&complex_out, "run", &["--quiet"]));
}

#[test]
fn pr57_review_regressions_stack_flat_shebang_docs_async_and_pipe() {
    let tmp = Scratch::new();

    // 1. Alternating/prefix/right-recursive chains reject cleanly without stack overflow.
    for (name, src) in [
        (
            "and_mut_2500.rt",
            format!(
                "#![dialect(Rust)]\nfn f(mut x: i32) {{ let _ = {}x; }}\n",
                "&mut ".repeat(2500)
            ),
        ),
        (
            "and_lt_1000.rt",
            format!(
                "#![dialect(Rust)]\ntype T<'a> = {}i32;\n",
                "&'a ".repeat(1000)
            ),
        ),
        (
            "ptr_const_1000.rt",
            format!(
                "#![dialect(Rust)]\ntype T = {}i32;\n",
                "*const ".repeat(1000)
            ),
        ),
        (
            "fn_arrow_500.rt",
            format!(
                "#![dialect(Rust)]\ntype T = {}();\n",
                "fn() -> ".repeat(500)
            ),
        ),
        (
            "return_500.rt",
            format!(
                "#![dialect(Rust)]\nfn f() {{ {}(); }}\n",
                "return ".repeat(500)
            ),
        ),
        (
            "closure_500.rt",
            format!(
                "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                "|| ".repeat(500)
            ),
        ),
        (
            "range_1000.rt",
            format!(
                "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                ".. ".repeat(1000)
            ),
        ),
        (
            "assign_1000.rt",
            format!(
                "#![dialect(Rust)]\nfn f(mut a: i32) {{ {}1; }}\n",
                "a = ".repeat(1000)
            ),
        ),
    ] {
        let file = tmp.0.join(name);
        fs::write(&file, src).unwrap();
        let out = tmp.0.join(format!("out-{name}"));
        let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args([
                "convert",
                file.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--json",
            ])
            .output()
            .unwrap();
        assert_eq!(res.status.code(), Some(1), "{name}");
        assert!(!out.exists(), "{name}");
        let stdout = String::from_utf8_lossy(&res.stdout);
        assert!(
            stdout.contains("\"write\":false") && stdout.contains("stack-safety limit"),
            "{name}: {stdout}"
        );
    }

    // 2. Valid flat Rust (130 closures, 70 shifts after `as`, struct literal shifts, 130 slice `<`).
    let flat_dir = tmp.0.join("flat_rust");
    fs::create_dir_all(flat_dir.join("src")).unwrap();
    let flat_src = format!(
        "#![dialect(Rust)]\nstruct S {{ f: u32 }}\nfn sink(_: &[bool]) {{}}\nfn main() {{\n    let fs: [fn(i32) -> bool; 130] = [\n{}    ];\n    assert!(fs[0](-1));\n    let x: u32 = 1;\n    let shift: u32 = 0;\n    let y = (x as u64){};\n    assert_eq!(y, 1);\n    let s = S {{ f: {} }};\n    assert_eq!(s.f, 70);\n    let z: i32 = 1;\n    sink(&[\n{}    ]);\n    for _ in 0..2 {{}}\n}}\n",
        "        |v: i32| v < 0,\n".repeat(130),
        " << shift".repeat(70),
        vec!["(x << shift)"; 70].join(" + "),
        (1..=130)
            .map(|i| format!("        (z as u32) < {i},\n"))
            .collect::<String>(),
    );
    fs::write(flat_dir.join("src/main.rt"), flat_src).unwrap();
    let flat_out = tmp.0.join("out-flat");
    success(migrate(&flat_dir, &flat_out, None));
    cargo_clippy_or_check(&flat_out);
    success(cargo(&flat_out, "run", &["--quiet"]));

    // 3. ASCII and multi-byte UTF-8 shebang + non-ASCII `mod 数学;` compile cleanly.
    for (dir_name, shebang) in [
        ("shebang_ascii", "#!/usr/bin/env rattle"),
        ("shebang_utf8", "#!/usr/bin/env 编程工具"),
    ] {
        let dir = tmp.0.join(dir_name);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("src/main.rt"),
            format!("{shebang}\n#![dialect(Rust)]\n// padding\nmod 数学;\nfn main() {{ assert_eq!(数学::val(), 42); }}\n"),
        )
        .unwrap();
        fs::write(dir.join("src/数学.rt"), "pub fn val() -> u32 { 42 }\n").unwrap();
        let out = tmp.0.join(format!("out-{dir_name}"));
        success(migrate(&dir, &out, None));
        let main_rs = fs::read_to_string(out.join("src/main.rs")).unwrap();
        assert!(
            main_rs.contains("#[path = \"数学.rs\"]\nmod 数学;"),
            "{main_rs}"
        );
        cargo_clippy_or_check(&out);
        success(cargo(&out, "run", &["--quiet"]));
    }

    // 4. `--checked` with inner doc + outer `///` and `/** */` doc comments passes `clippy -D warnings`.
    let doc_dir = tmp.0.join("checked_outer_docs");
    fs::create_dir_all(doc_dir.join("src")).unwrap();
    fs::write(
        doc_dir.join("src/main.rt"),
        "#![dialect(Rust)]\nfn f(x: u8) -> u8\n    requires { x ≡ 7 }\n{\n    //! Inner line doc\n    /// Outer line doc on helper\n    fn helper(v: u8) -> u8 { v }\n    helper(x)\n}\nfn g(x: u8) -> u8\n    requires { x ≡ 7 }\n{\n    /*! Inner block doc */\n    /** Outer block doc on const */\n    const K: u8 = 0;\n    x + K\n}\nfn main() { assert_eq!(f(7) + g(7), 14); }\n",
    )
    .unwrap();
    let doc_out = tmp.0.join("out-checked-docs");
    success(migrate(&doc_dir, &doc_out, Some("--checked")));
    cargo_clippy_or_check(&doc_out);
    success(cargo(&doc_out, "run", &["--quiet"]));

    // 5. Expression-bodied `async || ready().await` is accepted and clippy-clean; `let _v = ready().await;` rejects.
    let async_ok = tmp.0.join("async_expr_closure");
    fs::create_dir_all(async_ok.join("src")).unwrap();
    fs::write(
        async_ok.join("src/main.rs"),
        "use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn hold<F>(_: F) {}\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    hold(async || ready().await);\n    x = Rc::new(2u8);\n    let _ = x;\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n",
    )
    .unwrap();
    let async_ok_out = tmp.0.join("out-async-ok");
    success(migrate(&async_ok, &async_ok_out, None));
    cargo_clippy_or_check(&async_ok_out);

    let async_bad = tmp.0.join("async_let_await");
    fs::create_dir_all(async_bad.join("src")).unwrap();
    fs::write(
        async_bad.join("src/main.rs"),
        "use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() -> u8 { 1 }\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    let _v = ready().await;\n    x = Rc::new(2u8);\n    let _ = x;\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n",
    )
    .unwrap();
    let async_bad_out = tmp.0.join("out-async-bad");
    let bad = migrate(&async_bad, &async_bad_out, None);
    assert_eq!(bad.status.code(), Some(1));
    assert!(!async_bad_out.exists());
    let bad_err = String::from_utf8_lossy(&bad.stderr);
    assert!(
        bad_err.contains("src/main.rs:7:") && bad_err.contains("mut x"),
        "{bad_err}"
    );

    // 6. 2000-element bitwise `|` chain ending in `always` converts linearly and runs.
    let pipe_file = tmp.0.join("pipe_always_2k.rt");
    fs::write(
        &pipe_file,
        format!(
            "#![dialect(Rust)]\nfn main() {{ let always = 1u32; let x = {}always; assert_eq!(x, 1); }}\n",
            "1 | ".repeat(2000)
        ),
    )
    .unwrap();
    let pipe_out = tmp.0.join("out-pipe-2k");
    success(migrate(&pipe_file, &pipe_out, None));
    success(cargo(&pipe_out, "run", &["--quiet"]));

    // 7. Round-2 DepthTracker edges: 5000-deep `else if` rejects cleanly, while <= 128 `else if`,
    //    sequential `if`s, 150-range `match` or-patterns, 140-clause Rust 2024 `if let` chains,
    //    and 130 `<u32 as Val>::N < i` comparisons convert and pass `cargo check` + `cargo run`.
    let else_if_5k = tmp.0.join("else_if_5000.rt");
    fs::write(
        &else_if_5k,
        format!(
            "#![dialect(Rust)]\nfn main() {{ if true {{}}{} }}\n",
            " else if true {}".repeat(5000)
        ),
    )
    .unwrap();
    let else_if_out = tmp.0.join("out-else-if-5k");
    let else_if_res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            else_if_5k.to_str().unwrap(),
            "--out",
            else_if_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(else_if_res.status.code(), Some(1));
    assert!(!else_if_out.exists());
    let else_if_stdout = String::from_utf8_lossy(&else_if_res.stdout);
    assert!(
        else_if_stdout.contains("\"write\":false") && else_if_stdout.contains("stack-safety limit"),
        "{else_if_stdout}"
    );

    let r2_flat_dir = tmp.0.join("r2_flat_edges");
    fs::create_dir_all(r2_flat_dir.join("src")).unwrap();
    let r2_flat_src = format!(
        "#![dialect(Rust)]\ntrait Val {{ const N: u32 = 1; }}\nimpl Val for u32 {{}}\nfn range_or(x: u32) -> u8 {{\n    match x {{\n        {} => 1,\n        _ => 0,\n    }}\n}}\nfn let_chain(x: Option<u8>) -> bool {{\n    if {} {{ v == 1 }} else {{ false }}\n}}\nfn qself_arr() -> [bool; 130] {{\n    [{}]\n}}\nfn seq_ifs(n: u32) -> u32 {{\n    let mut out = n;\n    if out == 0 {{ out += 1; }}{} else {{}}\n    {}\n    out\n}}\nfn main() {{\n    assert_eq!(range_or(10), 1);\n    assert!(let_chain(Some(1)));\n    assert!(qself_arr()[2]);\n    assert_eq!(seq_ifs(1), 1);\n}}\n",
        (0..150)
            .map(|i| format!("{}..={}", i * 2, i * 2 + 1))
            .collect::<Vec<_>>()
            .join(" | "),
        vec!["let Some(v) = x"; 140].join(" && "),
        (0..130)
            .map(|i| format!("<u32 as Val>::N < {i}"))
            .collect::<Vec<_>>()
            .join(", "),
        " else if out == 999 {}".repeat(100),
        "if out == 999 {} ".repeat(150),
    );
    fs::write(r2_flat_dir.join("src/main.rt"), r2_flat_src).unwrap();
    let r2_flat_out = tmp.0.join("out-r2-flat");
    success(migrate(&r2_flat_dir, &r2_flat_out, None));
    success(cargo(&r2_flat_out, "check", &["--all-targets"]));
    success(cargo(&r2_flat_out, "run", &["--quiet"]));
}

#[test]
fn cli_json_multi_file_readiness_severity_cols_and_deterministic_ordering() {
    let tmp = Scratch::new();
    let crate_dir = tmp.0.join("multi_readiness");
    fs::create_dir_all(crate_dir.join("src")).unwrap();
    fs::create_dir_all(crate_dir.join("specs")).unwrap();
    fs::write(
        crate_dir.join("BUILD.bazel"),
        "program_test(name = \"multi\", debug_assertions = False)\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/main.rt"),
        "#![dialect(Rust)]\nmod clean;\nmod bad;\nfn main() { let _ = clean::val(); bad::run(); }\n",
    )
    .unwrap();
    fs::write(crate_dir.join("src/clean.rs"), "pub fn val() -> u8 { 7 }\n").unwrap();
    fs::write(
        crate_dir.join("src/bad.rt"),
        "#[total]\npub fn run() { let _ = unsafe { 1u8 }; }\n",
    )
    .unwrap();
    fs::write(crate_dir.join("specs/spec.antt"), "theorem t : True\n").unwrap();

    let out = tmp.0.join("audit-out");
    let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            crate_dir.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--audit",
            "--json",
        ])
        .output()
        .unwrap();
    success(res.clone());
    assert!(res.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&res.stdout);
    assert!(
        stdout.contains("\"severity\":\"blocker\"")
            && stdout.contains("\"severity\":\"review\"")
            && stdout.contains("\"compatible_files\":1")
            && stdout.contains("\"review_files\":1")
            && stdout.contains(
                "{\"file\":\"src/clean.rs\",\"status\":\"compatible\",\"blockers\":0,\"reviews\":0}"
            )
            && stdout.contains(
                "{\"file\":\"src/main.rt\",\"status\":\"review\",\"blockers\":0,\"reviews\":1}"
            )
            && stdout.contains(
                "{\"file\":\"src/bad.rt\",\"status\":\"blocked\",\"blockers\":2,\"reviews\":0}"
            )
            && stdout.contains("## Compatible files (no edits needed)")
            && stdout.contains("\"file\":\"BUILD.bazel\",\"line\":1,\"col\":30"),
        "{stdout}"
    );
    // Canonical order in entries: BUILD.bazel appears before specs/spec.antt, which appears before src/bad.rt.
    let pos_bazel = stdout.find("\"file\":\"BUILD.bazel\",\"line\":1").unwrap();
    let pos_antt = stdout
        .find("\"file\":\"specs/spec.antt\",\"line\":1")
        .unwrap();
    let pos_bad = stdout.find("\"file\":\"src/bad.rt\",\"line\":1").unwrap();
    let pos_main = stdout.find("\"file\":\"src/main.rt\",\"line\":1").unwrap();
    assert!(
        pos_bazel < pos_antt && pos_antt < pos_bad && pos_bad < pos_main,
        "{stdout}"
    );
}

#[test]
fn cli_json_readiness_md_escapes_backticks_in_path_attribute_suggestions() {
    let tmp = Scratch::new();
    let crate_dir = tmp.0.join("path_backtick");
    fs::create_dir_all(crate_dir.join("src")).unwrap();
    fs::write(
        crate_dir.join("src/main.rs"),
        "#[path = \"missing`mod.rs\"]\nmod a;\n#[path = \"`triple```edge.rs`\"]\nmod b;\nfn main() {}\n",
    )
    .unwrap();

    let out = tmp.0.join("audit-out");
    let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            crate_dir.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--audit",
            "--json",
        ])
        .output()
        .unwrap();
    success(res.clone());
    assert!(res.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&res.stdout);
    assert!(
        stdout.contains(
            "  - Fix: Place ``missing`mod.rs`` under the crate source root or update ``#[path = \\\"missing`mod.rs\\\"]`` to point to an existing local module."
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "  - Fix: Place ```` `triple```edge.rs` ```` under the crate source root or update ````#[path = \\\"`triple```edge.rs`\\\"]```` to point to an existing local module."
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "- `src/main.rs:1:1` — ``#[path = \\\"missing`mod.rs\\\"]`` target ``missing`mod.rs`` was not found"
        ),
        "{stdout}"
    );
    assert!(
        !stdout.contains("Place `missing`mod.rs`"),
        "unescaped backtick span leaked into readiness markdown: {stdout}"
    );
}

#[test]
fn cli_help_documents_convert_run_clearly() {
    let out = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("--help")
        .output()
        .unwrap();
    success(out.clone());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("unrattle convert <file-or-dir>") && stdout.contains("[--check | --run]"),
        "expected `unrattle convert` usage to include `[--check | --run]`:\n{stdout}"
    );
    assert!(
        stdout.contains("unrattle convert <dir> --run"),
        "expected `--help` to document `unrattle convert <dir> --run`:\n{stdout}"
    );
    assert!(
        stdout.contains("unrattle new hello && unrattle convert hello --run"),
        "expected `--help` example to show `unrattle convert hello --run`:\n{stdout}"
    );
}

#[test]
fn adversarial_rattle_syntax_and_complex_paths_pass_clippy_and_test() {
    let tmp = Scratch::new();
    let crate_dir = tmp.0.join("adv_combo");
    fs::create_dir_all(crate_dir.join("src/sub")).unwrap();
    fs::create_dir_all(crate_dir.join("src/子目录")).unwrap();
    fs::create_dir_all(crate_dir.join("src/shared")).unwrap();
    fs::write(
        crate_dir.join("BUILD.bazel"),
        concat!(
            "program_test(\n",
            "    name = \"adv_combo\",\n",
            "    deps = [\n",
            "        # std lib\n",
            "        \"//library/std\",\n",
            "    ])\n",
            "errors_test(name = \"neg\", deps = [\":missing\"], debug_assertions = False)\n",
        ),
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/main.rt"),
        r##"#![dialect(Rust)]
/* outer /* nested */ comment */
mod sub;
mod 数学;

macro_rules! pair_vals {
    ($a:expr, $b:expr) => {
        [$a, $b]
    };
}

struct Buf<const N: usize>([u8; N]);

fn take_raw<'r#unsafe, 'r#ghost, 'r#async, 'r#type>(
    a: &'r#unsafe str,
    b: &'r#ghost str,
    c: &'r#async str,
    d: &'r#type str,
) -> (&'r#unsafe str, &'r#ghost str, &'r#async str, &'r#type str) {
    (a, b, c, d)
}

fn checked_doc(x: u8) -> u8
    requires { x ≡ 7 }
    ensures { result ≡ 7 }
{
    #![doc = r#"a" [ b"#]
    x
}

#[cfg(unix)]
fn main() -> u8 {
    let cs = c"unsafe ghost requires /* not comment */";
    let rcs = cr#"&pin mut #[total]"#;
    let rbs = br#"unsafe { 1 }"#;
    let chars = ['{', '}', '\'', '"'];
    let buf = Buf::<2>([1, 2]);
    let p1 = pair_vals!(1u32, 2u32);
    let p2 = pair_vals![3u32, 4u32];
    let p3 = pair_vals! { 5u32, 6u32 };
    let x = 10i32;
    let y = 1u32;
    assert!(x as u32 - y < 20 && x as u32 * y < 20 && (x as u32 & y) < 20);
    let (ra, rb, rc, rd) = take_raw("a", "b", "c", "d");
    let sum = ra.len()
        + rb.len()
        + rc.len()
        + rd.len()
        + cs.to_bytes().len()
        + rcs.to_bytes().len()
        + rbs.len()
        + chars.len()
        + buf.0.len()
        + (p1[0] + p2[0] + p3[0]) as usize
        + usize::from(checked_doc(7))
        + usize::from(sub::val())
        + usize::from(数学::VAL);
    assert!(sum > 0);
    0
}

#[cfg(not(unix))]
fn main() -> u8 {
    let _ = (
        Buf::<2>(pair_vals!(1u8, 2u8)).0,
        take_raw("a", "b", "c", "d"),
        checked_doc(7),
        sub::val(),
        数学::VAL,
    );
    0
}
"##,
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/数学.rt"),
        "pub const VAL: u8 = 5;\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn ok() { assert_eq!(super::VAL, 5); }\n}\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/sub/mod.rs"),
        r##"#[path = "../子目录"]
mod inline_box {
    /* /* nested */ */
    #[path = "模块 名称.rs"]
    pub mod unicode_space;
}
#[path = r#"../shared/table.in"#]
pub mod table;
pub fn val() -> u8 {
    inline_box::unicode_space::U + table::T
}
"##,
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/子目录/模块 名称.rs"),
        "pub const U: u8 = 2;\n",
    )
    .unwrap();
    fs::write(
        crate_dir.join("src/shared/table.in"),
        "pub const T: u8 = 3;\n",
    )
    .unwrap();

    let out = tmp.0.join("out-adv-combo");
    success(migrate(&crate_dir, &out, Some("--checked")));
    cargo_clippy_or_check(&out);
    success(cargo(&out, "test", &[]));
    success(cargo(&out, "run", &["--quiet"]));
}

#[cfg(unix)]
#[test]
fn symlinked_subdir_loop_and_broken_source_symlink_report_location_and_next_step() {
    use std::os::unix::fs::symlink;

    let tmp = Scratch::new();
    let arg = std::ffi::OsStr::new;

    // 1. Symlinked subdirectory loop inside crate must not be silently skipped.
    let loop_dir = tmp.0.join("loop_crate");
    fs::create_dir_all(loop_dir.join("src")).unwrap();
    let main_src = "#![dialect(Rust)]\nfn main() {}\n";
    fs::write(loop_dir.join("src/main.rt"), main_src).unwrap();
    symlink(&loop_dir, loop_dir.join("src/self_loop")).unwrap();

    let loop_out = tmp.0.join("out-loop");
    let loop_res = unrattle(
        &[
            arg("convert"),
            loop_dir.as_os_str(),
            arg("--out"),
            loop_out.as_os_str(),
            arg("--offline"),
        ],
        &tmp.0,
    );
    assert_eq!(loop_res.status.code(), Some(2));
    let loop_err = String::from_utf8_lossy(&loop_res.stderr);
    assert!(
        loop_err.contains("self_loop:1:")
            && loop_err.contains("symlinks are not supported")
            && loop_err.contains("regular file"),
        "{loop_err}"
    );
    assert!(
        !loop_out.exists(),
        "rejected symlink loop must not write out"
    );
    assert_eq!(
        fs::read_to_string(loop_dir.join("src/main.rt")).unwrap(),
        main_src
    );

    // 2. Broken .rt symlink inside crate reports exact path:1 and actionable next step.
    let broken_dir = tmp.0.join("broken_crate");
    fs::create_dir_all(broken_dir.join("src")).unwrap();
    fs::write(broken_dir.join("src/main.rt"), main_src).unwrap();
    symlink(
        "/nonexistent/missing_target.rt",
        broken_dir.join("src/broken.rt"),
    )
    .unwrap();

    let broken_out = tmp.0.join("out-broken");
    let broken_res = unrattle(
        &[
            arg("convert"),
            broken_dir.as_os_str(),
            arg("--out"),
            broken_out.as_os_str(),
            arg("--offline"),
        ],
        &tmp.0,
    );
    assert_eq!(broken_res.status.code(), Some(2));
    let broken_err = String::from_utf8_lossy(&broken_res.stderr);
    assert!(
        broken_err.contains("broken.rt:1:")
            && broken_err.contains("symlinks are not supported")
            && broken_err.contains("regular file"),
        "{broken_err}"
    );
    assert!(!broken_out.exists(), "broken symlink must not write out");
}

#[test]
fn cli_hints_shell_quote_paths_with_spaces_unicode_and_single_quotes() {
    let tmp = Scratch::new();
    let arg = std::ffi::OsStr::new;

    let cases = [("a b", "c 1"), ("中文 目录", "项目 1"), ("it's dir", "c'1")];

    for (parent_name, crate_name) in cases {
        let parent = tmp.0.join(parent_name);
        fs::create_dir_all(&parent).unwrap();

        // 1. `unrattle new <name>` quotes both the created src dir and the Next command.
        let created = unrattle(&[arg("new"), arg(crate_name)], &parent);
        success(created.clone());
        let created_out = String::from_utf8_lossy(&created.stdout);
        let q_crate = format!("'{}'", crate_name.replace('\'', "'\\''"));
        let q_crate_src = format!("'{}/src/'", crate_name.replace('\'', "'\\''"));
        assert!(
            created_out.contains(&format!(
                "Wrote an example Rattle crate to {q_crate_src}. Next:"
            )) && created_out.contains(&format!("unrattle convert {q_crate} --run")),
            "new output for ({parent_name}, {crate_name}): {created_out}"
        );

        // 2. `unrattle convert <abs_dir> --run` quotes BOTH output dir and MIGRATION.md path.
        let input_abs = parent.join(crate_name);
        let expected_out = parent.join(format!("{crate_name}-rs"));
        let expected_out_slash = expected_out.to_string_lossy().replace('\\', "/");
        let q_out = format!("'{}'", expected_out_slash.replace('\'', "'\\''"));
        let q_report = format!(
            "'{}'",
            format!("{expected_out_slash}/MIGRATION.md").replace('\'', "'\\''")
        );
        let run = unrattle(
            &[arg("convert"), input_abs.as_os_str(), arg("--run")],
            &parent,
        );
        success(run.clone());
        let run_err = String::from_utf8_lossy(&run.stderr);
        assert!(
            run_err.contains(&format!("Wrote {q_out}."))
                && run_err.contains(&format!("Next: edit in {q_out} or review {q_report}")),
            "convert --run stderr for ({parent_name}, {crate_name}): {run_err}"
        );

        #[cfg(unix)]
        {
            let check_shell = Command::new("sh")
                .args(["-c", &format!("test -d {q_out} && test -f {q_report}")])
                .status()
                .unwrap();
            assert!(
                check_shell.success(),
                "quoted paths must paste directly into sh: {q_out} / {q_report}"
            );
        }

        // 3. `unrattle convert <dir> --out <explicit_dir>` quotes both Wrote and Next cd path.
        let explicit_out = parent.join(format!("{crate_name} out"));
        let explicit_slash = explicit_out.to_string_lossy().replace('\\', "/");
        let q_explicit = format!("'{}'", explicit_slash.replace('\'', "'\\''"));
        let conv = unrattle(
            &[
                arg("convert"),
                input_abs.as_os_str(),
                arg("--out"),
                explicit_out.as_os_str(),
            ],
            &parent,
        );
        success(conv.clone());
        let conv_out = String::from_utf8_lossy(&conv.stdout);
        assert!(
            conv_out.contains(&format!("Wrote {q_explicit}."))
                && conv_out.contains(&format!("Next: cd {q_explicit} && cargo run")),
            "convert --out stdout: {conv_out}"
        );

        // 4. `--audit` quotes the written MIGRATION.md path.
        let audit_out = parent.join(format!("{crate_name} audit"));
        let audit_slash = audit_out.to_string_lossy().replace('\\', "/");
        let q_audit_report = format!(
            "'{}'",
            format!("{audit_slash}/MIGRATION.md").replace('\'', "'\\''")
        );
        let audited = unrattle(
            &[
                arg("convert"),
                input_abs.as_os_str(),
                arg("--out"),
                audit_out.as_os_str(),
                arg("--audit"),
            ],
            &parent,
        );
        success(audited.clone());
        let audit_stdout = String::from_utf8_lossy(&audited.stdout);
        assert!(
            audit_stdout.contains(&format!("Wrote {q_audit_report}.")),
            "audit stdout: {audit_stdout}"
        );

        // 5. Cargo failures point to the quoted report instead of suggesting another run.
        let bad_file = parent.join(format!("{crate_name} bad.rt"));
        fs::write(
            &bad_file,
            "#![dialect(Rust)]\nfn main() { missing_fn(); }\n",
        )
        .unwrap();
        for action in ["--check", "--run"] {
            let bad_out = parent.join(format!("{crate_name} bad{action}-rs"));
            let bad_slash = bad_out.to_string_lossy().replace('\\', "/");
            let q_bad_out = format!("'{}'", bad_slash.replace('\'', "'\\''"));
            let q_bad_report = format!(
                "'{}'",
                format!("{bad_slash}/MIGRATION.md").replace('\'', "'\\''")
            );
            let bad_check = unrattle(
                &[
                    arg("convert"),
                    bad_file.as_os_str(),
                    arg("--out"),
                    bad_out.as_os_str(),
                    arg(action),
                ],
                &parent,
            );
            assert_eq!(bad_check.status.code(), Some(1));
            let bad_err = String::from_utf8_lossy(&bad_check.stderr);
            assert!(
                bad_err.trim_end().ends_with(&format!(
                    "Next: fix the Cargo errors above, then review {q_bad_report} before retrying."
                )) && bad_err.contains(&format!("Wrote {q_bad_out}."))
                    && !bad_err.contains("&& cargo run"),
                "failed {action} stderr: {bad_err}"
            );
        }

        // 6. Missing Cargo hint quotes both the Wrote path and the follow-up cd command.
        let no_cargo_out = parent.join(format!("{crate_name} nocargo-rs"));
        let no_cargo_slash = no_cargo_out.to_string_lossy().replace('\\', "/");
        let q_no_cargo = format!("'{}'", no_cargo_slash.replace('\'', "'\\''"));
        let no_cargo = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args([
                arg("convert"),
                input_abs.as_os_str(),
                arg("--out"),
                no_cargo_out.as_os_str(),
                arg("--run"),
            ])
            .current_dir(&parent)
            .env("PATH", "")
            .output()
            .unwrap();
        assert_eq!(no_cargo.status.code(), Some(1));
        let no_cargo_err = String::from_utf8_lossy(&no_cargo.stderr);
        assert!(
            no_cargo_err.contains(&format!("Conversion complete. Wrote {q_no_cargo}."))
                && no_cargo_err.contains(&format!("  cd {q_no_cargo} && cargo run")),
            "missing cargo stderr: {no_cargo_err}"
        );
    }
}

#[test]
fn complex_multi_module_readiness_rule_codes_degraded_contracts_and_clippy_zero_warnings() {
    let tmp = Scratch::new();

    // 1. Complex convertible multi-module crate (nested crate with non-.rs #[path],
    //    #[inline]/#[must_use] --checked contracts, non-ASCII module, fn main() -> u8,
    //    and untouched compatible .rs module) converts with --checked, reports exact rule codes
    //    & degraded runtime-only checks, and passes offline cargo clippy --all-targets -D warnings.
    let checked_out = tmp.0.join("multi_checked_out");
    let checked_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            fixture("edges/multi_module_checked").to_str().unwrap(),
            "--out",
            checked_out.to_str().unwrap(),
            "--checked",
            "--json",
        ])
        .output()
        .unwrap();
    success(checked_json.clone());
    assert!(checked_json.stderr.is_empty());
    let checked_stdout = String::from_utf8_lossy(&checked_json.stdout);
    assert!(
        checked_stdout.contains("\"write\":true")
            && checked_stdout.contains("\"ready_to_compile\":true")
            && checked_stdout.contains("\"convertible_pct\":100")
            && checked_stdout.contains("\"degraded_items\":2")
            && checked_stdout.contains("\"code\":\"UR2102\"")
            && checked_stdout.contains("\"category\":\"contract\"")
            && checked_stdout.contains("\"code\":\"UR4004\"")
            && checked_stdout.contains("\"code\":\"UR4009\"")
            && checked_stdout.contains("\"code\":\"UR3204\"")
            && checked_stdout.contains("crates/ledger/src/parts/rates.in")
            && checked_stdout.contains(
                "## Degraded proof/contract checks (runtime-only — formal proofs NOT preserved)"
            )
            && checked_stdout.contains("## Automated rewrites & review items")
            && checked_stdout.contains("## Compatible files (no edits needed)"),
        "{checked_stdout}"
    );
    let migration_md = fs::read_to_string(checked_out.join("MIGRATION.md")).unwrap();
    assert!(
        migration_md.contains(
            "2 degraded proof/contract check(s) (runtime-only, formal proofs NOT preserved)"
        ) && migration_md.contains("rule: UR2102 (contract) | loc: src/main.rt:9:5")
            && migration_md.contains("rule: UR2102 (contract) | loc: src/main.rt:10:5")
            && migration_md.contains("rule: UR4004 (module) | loc: src/main.rt:4:5"),
        "{migration_md}"
    );
    assert!(
        checked_out
            .join("crates/ledger/src/parts/rates.in")
            .is_file()
    );
    cargo_clippy_or_check(&checked_out);
    success(cargo(&checked_out, "test", &[]));
    success(cargo(&checked_out, "run", &["--quiet"]));

    // 2. Mixed multi-module crate (compatible + manual-review + multi-category blockers
    //    including bare Rust 2024 #[no_mangle], AnTT proof, #[total], ghost, ensures,
    //    unsafe block, missing module, and BUILD.bazel debug_assertions) reports every
    //    category, rule code, exact file:line:col, snippet, and actionable Rust fix.
    let mixed_out = tmp.0.join("multi_mixed_out");
    let mixed_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            fixture("rejected/multi_module_mixed").to_str().unwrap(),
            "--out",
            mixed_out.to_str().unwrap(),
            "--audit",
            "--json",
        ])
        .output()
        .unwrap();
    success(mixed_json.clone());
    assert!(mixed_json.stderr.is_empty());
    let mixed_stdout = String::from_utf8_lossy(&mixed_json.stdout);
    for needle in [
        "\"compatible_files\":1",
        "\"code\":\"UR2001\"",
        "\"code\":\"UR2002\"",
        "\"code\":\"UR2003\"",
        "\"code\":\"UR2101\"",
        "\"code\":\"UR3001\"",
        "\"code\":\"UR3002\"",
        "\"code\":\"UR4001\"",
        "\"code\":\"UR5003\"",
        "\"category\":\"proof\"",
        "\"category\":\"contract\"",
        "\"category\":\"unsafe\"",
        "\"category\":\"module\"",
        "\"category\":\"build\"",
        "#[unsafe(...)]",
        "\"categories\":[",
        "Rule: `UR3002` (`unsafe`)",
        "Rule: `UR2001` (`proof`)",
    ] {
        assert!(
            mixed_stdout.contains(needle),
            "missing {needle} in:\n{mixed_stdout}"
        );
    }
    let mixed_md = fs::read_to_string(mixed_out.join("MIGRATION.md")).unwrap();
    assert!(
        mixed_md.contains("rule: UR3002 (unsafe) | loc: src/audited.rt:2:1")
            && mixed_md.contains("rule: UR4001 (module) | loc: src/main.rt:6:5")
            && mixed_md.contains("rule: UR5003 (build) | loc: BUILD.bazel:3:5"),
        "{mixed_md}"
    );

    // 3. Bare Rust 2024 unsafe FFI/linker attributes (#[export_name], #[link_section])
    //    are rejected with UR3002 instead of silently emitting broken Edition 2024 code.
    for attr in ["#[export_name = \"c_api\"]", "#[link_section = \".text\"]"] {
        let f = tmp.0.join("bare_unsafe_attr.rt");
        fs::write(&f, format!("#![dialect(Rust)]\n{attr}\npub fn f() {{}}\n")).unwrap();
        let out = tmp.0.join("bare_unsafe_out");
        let res = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .args([
                "convert",
                f.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--json",
            ])
            .output()
            .unwrap();
        assert_eq!(res.status.code(), Some(1), "{attr}");
        assert!(!out.exists(), "{attr}");
        let stdout = String::from_utf8_lossy(&res.stdout);
        assert!(
            stdout.contains("\"code\":\"UR3002\"")
                && stdout.contains("\"category\":\"unsafe\"")
                && stdout.contains("#[unsafe(...)]"),
            "{attr}: {stdout}"
        );
    }

    // 4. Duplicate #[path] module loading emits UR4011 (`clippy::duplicate_mod`) advisory
    //    while keeping the diamond DAG convertible.
    let dup_dir = tmp.0.join("dup_mod_advisory");
    fs::create_dir_all(dup_dir.join("src")).unwrap();
    fs::write(
        dup_dir.join("src/main.rs"),
        "mod a;\nmod b;\nfn main() { assert_eq!(a::shared::X + b::shared::X, 2); }\n",
    )
    .unwrap();
    fs::write(
        dup_dir.join("src/a.rs"),
        "#[path = \"shared.rs\"]\npub mod shared;\n",
    )
    .unwrap();
    fs::write(
        dup_dir.join("src/b.rs"),
        "#[path = \"shared.rs\"]\npub mod shared;\n",
    )
    .unwrap();
    fs::write(dup_dir.join("src/shared.rs"), "pub const X: u8 = 1;\n").unwrap();
    let dup_out = tmp.0.join("dup_mod_out");
    let dup_json = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args([
            "convert",
            dup_dir.to_str().unwrap(),
            "--out",
            dup_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    success(dup_json.clone());
    let dup_stdout = String::from_utf8_lossy(&dup_json.stdout);
    assert!(
        dup_stdout.contains("\"write\":true")
            && dup_stdout.contains("\"code\":\"UR4011\"")
            && dup_stdout.contains("clippy::duplicate_mod")
            && dup_stdout.contains("use crate::..."),
        "{dup_stdout}"
    );
}

#[test]
fn unsafe_conditional_inline_path_blocks_migration_at_attribute() {
    let tmp = Scratch::new();
    let src = tmp.0.join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("main.rs"), "#[path = \"safe\"]\n  #[cfg_attr(all(), path = \"../escape\")]\nmod child {}\nfn main() {}\n").unwrap();
    let out = tmp.0.join("out");
    let result = migrate(&src, &out, Some("--json"));
    let json = String::from_utf8(result.stdout).unwrap();
    assert_eq!(result.status.code(), Some(1), "{json}");
    assert!(
        json.contains("UR4006") && json.contains("\"line\":2,\"col\":3"),
        "{json}"
    );
    assert!(json.contains("relative directory"), "{json}");
    assert!(!out.exists());
}

/// Escapes a string the way the CLI's JSON writer does for these inputs.
fn json_str(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn convert_json(input: &Path, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["convert"])
        .arg(input)
        .arg("--out")
        .arg(out)
        .arg("--json")
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn json_rejected_symlink_prints_error_object_on_stdout() {
    let temp = Scratch::new();
    let input = temp.0.join("linked");
    fs::create_dir_all(input.join("src")).unwrap();
    fs::write(
        input.join("src/main.rt"),
        "#![dialect(Rust)]\nfn main() {}\n",
    )
    .unwrap();
    fs::write(input.join("stray.rt"), "const X: u8 = 1;\n").unwrap();
    std::os::unix::fs::symlink(
        fixture("samples/strings/src/main.rt"),
        input.join("src/link.rt"),
    )
    .unwrap();
    let out = temp.0.join("out");
    let result = convert_json(&input, &out);
    assert_eq!(result.status.code(), Some(2));
    let message = format!(
        "{}: {}:1: symlinks are not supported; replace this entry with a regular file and retry",
        input.display(),
        input.join("src/link.rt").display()
    );
    let expected = format!(
        "{{\"status\":\"error\",\"exit_code\":2,\"code\":\"symlink\",\"message\":{},\"path\":\"src/link.rt\",\"ignored_files\":[{{\"path\":\"stray.rt\",\"reason\":\"outside the selected source root\"}}]}}\n",
        json_str(&message)
    );
    assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        format!("unrattle: {message}\n")
    );
    assert!(!out.exists());

    // Without --json, stdout stays empty and stderr is unchanged.
    let plain = migrate(&input, &out, None);
    assert_eq!(plain.status.code(), Some(2));
    assert!(plain.stdout.is_empty());
    assert_eq!(
        String::from_utf8(plain.stderr).unwrap(),
        format!("unrattle: {message}\n")
    );
}

#[test]
fn json_rejected_deep_path_prints_error_object_on_stdout() {
    let temp = Scratch::new();
    let input = temp.0.join("deep");
    // src/ + 255 x d/ + deep.rt is 257 segments from the selected root.
    let deep = (0..255).fold(input.join("src"), |p, _| p.join("d"));
    fs::create_dir_all(&deep).unwrap();
    fs::write(
        input.join("src/main.rt"),
        "#![dialect(Rust)]\nfn main() {}\n",
    )
    .unwrap();
    fs::write(deep.join("deep.rt"), "const X: u8 = 1;\n").unwrap();
    let out = temp.0.join("out");
    let result = convert_json(&input, &out);
    assert_eq!(result.status.code(), Some(2));
    let rel = format!("src/{}deep.rt", "d/".repeat(255));
    let message = format!(
        "{}: {}:1: path exceeds maximum depth (256); move the source closer to the selected root and retry",
        input.display(),
        deep.join("deep.rt").display()
    );
    let expected = format!(
        "{{\"status\":\"error\",\"exit_code\":2,\"code\":\"path_depth\",\"message\":{},\"path\":{},\"ignored_files\":[]}}\n",
        json_str(&message),
        json_str(&rel)
    );
    assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        format!("unrattle: {message}\n")
    );
    assert!(!out.exists());
}

#[test]
fn json_input_and_usage_errors_print_error_object_on_stdout() {
    let temp = Scratch::new();
    let missing = temp.0.join("missing");
    let result = convert_json(&missing, &temp.0.join("out"));
    assert_eq!(result.status.code(), Some(2));
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(
        stdout.starts_with("{\"status\":\"error\",\"exit_code\":2,\"code\":\"error\",\"message\":")
            && stdout.ends_with(",\"path\":null,\"ignored_files\":[]}\n")
            && stdout.contains(&format!(
                "\"message\":{}",
                json_str(&format!("{}: ", missing.display())).trim_end_matches('"')
            ))
            && stdout.lines().count() == 1,
        "{stdout}"
    );
    let usage = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .args(["convert", "--bogus", "--json"])
        .output()
        .unwrap();
    assert_eq!(usage.status.code(), Some(2));
    let stdout = String::from_utf8(usage.stdout).unwrap();
    assert!(
        stdout.starts_with(
            "{\"status\":\"error\",\"exit_code\":2,\"code\":\"usage\",\"message\":\"unknown option --bogus\\nUsage: unrattle"
        ) && stdout.ends_with(",\"path\":null,\"ignored_files\":[]}\n")
            && stdout.lines().count() == 1,
        "{stdout}"
    );
}

#[test]
fn playground_platform_cfg_repairs_clear_both_blockers() {
    let temp = Scratch::new();
    let input = temp.0.join("platform_cfg");
    let src = input.join("src");
    fs::create_dir_all(&src).unwrap();
    for file in ["lib.rs", "platform.rs", "storage.rs"] {
        fs::copy(
            fixture("rejected/platform_cfg/src").join(file),
            src.join(file),
        )
        .unwrap();
    }
    let out = temp.0.join("out");
    let blocked = migrate(&input, &out, None);
    assert!(!blocked.status.success() && !out.exists());
    let report = String::from_utf8(blocked.stderr).unwrap();
    assert!(report.contains("UR4012 (module) | loc: src/platform.rs:5:5"));
    assert!(report.contains("UR4013 (module) | loc: src/storage.rs:2:5"));

    for (file, from, to) in [
        ("platform.rs", "cfg(unix)", "cfg(not(unix))"),
        ("storage.rs", "not(unix, windows)", "not(unix)"),
    ] {
        let path = src.join(file);
        let source = fs::read_to_string(&path).unwrap();
        fs::write(path, source.replace(from, to)).unwrap();
    }
    success(migrate(&input, &out, None));
    success(cargo(&out, "check", &[]));
}

#[test]
fn contract_migration_diagnostics_name_each_clause_once() {
    let temp = Scratch::new();
    let out = temp.0.join("out");
    let input = fixture("contracts.rt");
    let strict = migrate(&input, &out, None);
    assert_eq!(strict.status.code(), Some(1));
    success(migrate(&input, &out, Some("--audit")));
    for report in [
        String::from_utf8(strict.stderr).unwrap(),
        fs::read_to_string(out.join("MIGRATION.md")).unwrap(),
    ] {
        for clause in ["requires", "ensures"] {
            assert!(report.contains(&format!(": {clause} clause needs migration because")));
        }
    }
}

#[test]
fn retry_removes_only_recognizable_dead_stages() {
    let temp = Scratch::new();
    let mut child = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let dead = child.id();
    assert!(child.wait().unwrap().success());
    drop(child);
    let stage = |suffix: &str| temp.0.join(format!(".unrattle-{suffix}"));
    let old = stage(&format!("{dead}-0"));
    let marked = stage(&format!("{dead}-1"));
    let live = stage(&format!("{}-0", std::process::id()));
    let similar = stage(&format!("{dead}-0.bak"));
    let unrelated = stage(&format!("{dead}-2"));
    let regular = stage(&format!("{dead}-3"));
    let src_only = stage(&format!("{dead}-6"));
    fs::create_dir_all(src_only.join("src")).unwrap();
    fs::write(src_only.join("src/main.rs"), "keep").unwrap();
    let invalid = stage(&format!("{dead}-100"));
    let padded = stage(&format!("0{dead}-4"));
    for path in [&old, &live, &similar, &invalid, &padded] {
        fs::create_dir(path).unwrap();
        fs::write(path.join("MIGRATION.md"), "# UnRattle migration\n").unwrap();
    }
    fs::create_dir(&marked).unwrap();
    fs::write(marked.join(".unrattle-stage"), "UnRattle staging\n").unwrap();
    fs::create_dir(&unrelated).unwrap();
    fs::write(unrelated.join("MIGRATION.md"), "# UnRattle migration\n").unwrap();
    fs::write(unrelated.join("keep"), "user data").unwrap();
    fs::write(&regular, "keep").unwrap();
    #[cfg(unix)]
    let link = stage(&format!("{dead}-5"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&live, &link).unwrap();
    let out = temp.0.join("out");
    let result = migrate(&fixture("contracts.rt"), &out, Some("--audit"));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{stderr}");
    for path in [&old, &marked] {
        assert!(!path.exists(), "{stderr}");
        assert!(stderr.contains(&format!("已清理过期暂存目录 {}", path.display())));
    }
    for path in [&live, &similar, &invalid, &padded] {
        assert!(path.join("MIGRATION.md").exists());
    }
    assert!(unrelated.join("keep").exists() && regular.is_file());
    assert!(src_only.join("src/main.rs").is_file());
    #[cfg(unix)]
    assert!(link.is_symlink());
    assert!(!out.join(".unrattle-stage").exists());
}

#[cfg(unix)]
#[test]
fn signals_during_staging_cancel_normally_and_allow_retry() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    let temp = Scratch::new();
    let input = temp.0.join("big");
    fs::create_dir(&input).unwrap();
    let mut main = String::from("#![dialect(Rust)]\n");
    for i in 0..2000 {
        main.push_str(&format!("mod m{i};\n"));
        fs::write(
            input.join(format!("m{i}.rt")),
            "#![dialect(Rust)]\npub fn f() {}\n",
        )
        .unwrap();
    }
    main.push_str("fn main() {}\n");
    fs::write(input.join("main.rt"), main).unwrap();
    let out = temp.0.join("out");
    for sig in [2, 15] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .current_dir(&temp.0)
            .args(["convert", "big", "--out", "out"])
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stage = temp.0.join(format!(".unrattle-{}-0", child.id()));
        let start = Instant::now();
        while !stage.join("src").is_dir() {
            assert!(child.try_wait().unwrap().is_none(), "missed staging window");
            assert!(start.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(1));
        }
        // SAFETY: the unreaped child owns this positive PID. Its handlers are
        // installed before creating the staging directory.
        assert_eq!(unsafe { kill(child.id() as i32, sig) }, 0);
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.code(), Some(130), "{result:?}");
        assert_eq!(
            String::from_utf8(result.stderr).unwrap().trim(),
            "已取消，未写入 out"
        );
        assert!(!out.exists() && !stage.exists());
    }
    for delay in [0, 5, 10, 50] {
        let mut recovered = 0;
        for attempt in 0..10 {
            let mut child = Command::new(env!("CARGO_BIN_EXE_unrattle"))
                .current_dir(&temp.0)
                .args(["convert", "big", "--out", "out"])
                .stderr(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let pid = child.id() as i32;
            let stage = temp.0.join(format!(".unrattle-{pid}-0"));
            let start = Instant::now();
            while !stage.join("src/m1200.rs").exists() {
                assert!(child.try_wait().unwrap().is_none(), "missed staging window");
                assert!(start.elapsed() < Duration::from_secs(60));
                std::thread::sleep(Duration::from_millis(1));
            }
            // SAFETY: the child PID cannot be reused until we reap it. The
            // first cancellation may already be complete by the second call.
            assert_eq!(unsafe { kill(pid, 2) }, 0);
            std::thread::sleep(Duration::from_millis(delay));
            unsafe { kill(pid, 15) };
            let result = child.wait_with_output().unwrap();
            assert_eq!(result.status.code(), Some(130), "{result:?}");
            assert!(!out.exists());
            recovered += usize::from(stage.exists());
            let retry = temp.0.join(format!("retry-{delay}-{attempt}"));
            success(migrate(&fixture("contracts.rt"), &retry, Some("--audit")));
            assert!(!stage.exists(), "unrecoverable stage after {delay}ms");
        }
        eprintln!("{delay}ms: 10 cancellations, {recovered} stages recovered on retry");
    }
    success(migrate(&input, &out, None));
    assert!(out.join("src/m1999.rs").is_file());
}

#[cfg(unix)]
#[test]
fn stalled_github_downloads_cancel_and_reap_every_curl() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    for (phase, suffix, requests, twice) in [
        ("metadata", "", 1, false),
        ("zip", "", 2, false),
        ("tree", "/tree/main/src", 9, false),
        ("blob", "/blob/main/main.rt", 1, false),
        ("zip", "", 2, true),
        ("tree", "/tree/main/src", 9, true),
    ] {
        let temp = Scratch::new();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let shim = temp.0.join("curl");
        // Preserve the real curl process, arguments and pipes, replacing only
        // the destination and protocol. exec keeps the recorded PID.
        fs::write(
            &shim,
            r#"#!/bin/sh
echo "$$" >> pids
for arg do
    shift
    case "$arg" in
        =https) arg='=http' ;;
        https://*) arg="http://$MOCK_ADDR/${arg#https://}" ;;
    esac
    set -- "$@" "$arg"
done
PATH="$ORIGINAL_PATH" exec curl "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .current_dir(&temp.0)
            .env("ORIGINAL_PATH", std::env::var_os("PATH").unwrap())
            .env("PATH", &temp.0)
            .env("TMPDIR", &temp.0)
            .env("NO_PROXY", "*")
            .env("no_proxy", "*")
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_TOKEN")
            .env_remove("UNRATTLE_OFFLINE")
            .env("MOCK_ADDR", listener.local_addr().unwrap().to_string())
            .args([
                "convert",
                &format!("https://github.com/o/r{suffix}"),
                "--out",
                "out",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stalled = Vec::new();
        let start = Instant::now();
        // Once multiple raw requests are stalled, wait for the rest of the
        // worker pool to spawn. TCP connections may still be queued by the OS.
        let connections = if phase == "tree" { 3 } else { requests };
        for n in 0..connections {
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            start.elapsed() < Duration::from_secs(10),
                            "{phase} request {n}"
                        );
                        assert!(child.try_wait().unwrap().is_none(), "{phase} request {n}");
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(e) => panic!("{e}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut buf = [0; 4096];
            assert!(socket.read(&mut buf).unwrap() > 0);
            if n == 0 && requests > 1 {
                let body = if phase == "zip" {
                    r#"{"size":123}"#.to_owned()
                } else {
                    let files = (0..40)
                        .map(|i| {
                            format!(
                                r#"{{"path":"m{i}.rt","type":"blob","mode":"100644","size":30}}"#
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(",");
                    format!(r#"{{"truncated":false,"tree":[{files}]}}"#)
                };
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            } else {
                socket
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 65536\r\n\r\npartial")
                    .unwrap();
                stalled.push(socket);
            }
        }
        while fs::read_to_string(temp.0.join("pids"))
            .unwrap()
            .lines()
            .count()
            < requests
        {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(2));
        }
        let sent = Instant::now();
        // SAFETY: only signal our unreaped CLI child, never the curl processes.
        assert_eq!(
            unsafe { kill(child.id() as i32, if phase == "metadata" { 2 } else { 15 }) },
            0
        );
        if twice {
            // SAFETY: second, distinct signal to the same unreaped child.
            unsafe { kill(child.id() as i32, 2) };
        }
        while child.try_wait().unwrap().is_none() {
            if sent.elapsed() >= Duration::from_secs(2) {
                drop(stalled);
                drop(listener);
                let _ = child.wait();
                panic!("{phase} cancellation timed out");
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let elapsed = sent.elapsed();
        eprintln!("{phase} cancellation (twice={twice}): {elapsed:?}");
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.code(), Some(130), "{phase}: {result:?}");
        assert!(elapsed < Duration::from_secs(2));
        assert!(result.stdout.is_empty());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            (twice || stderr.contains("已取消，未写入 out"))
                && !stderr.contains("# UnRattle migration")
        );
        let pids = fs::read_to_string(temp.0.join("pids")).unwrap();
        assert_eq!(pids.lines().count(), requests);
        for pid in pids.lines() {
            let pid = pid.parse::<i32>().unwrap();
            // SAFETY: signal zero only probes a PID recorded by our shim.
            while unsafe { kill(pid, 0) } == 0 {
                assert!(
                    sent.elapsed() < Duration::from_secs(1),
                    "curl {pid} survived {phase}"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 2, "{phase}");
    }
}

#[test]
fn retry_recovers_only_dead_download_files_in_temp_dir() {
    let temp = Scratch::new();
    let downloads = temp.0.join("downloads");
    fs::create_dir(&downloads).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let dead = child.id();
    assert!(child.wait().unwrap().success());
    drop(child);
    let zip = downloads.join(format!("unrattle-gh-{dead}-0.zip"));
    let hdr = downloads.join(format!("unrattle-hdr-{dead}-1.txt"));
    let keep = [
        format!("unrattle-gh-{}-0.zip", std::process::id()),
        format!("unrattle-gh-{dead}-0.zip.bak"),
        format!("unrattle-hdr-{dead}-01.txt"),
        format!("unrattle-gh-0{dead}-2.zip"),
        format!("unrattle-gh-{dead}-0.txt"),
    ];
    for name in &keep {
        fs::write(downloads.join(name), "keep").unwrap();
    }
    fs::write(&zip, "partial").unwrap();
    fs::write(&hdr, "headers").unwrap();
    let dir = downloads.join(format!("unrattle-gh-{dead}-3.zip"));
    fs::create_dir(&dir).unwrap();
    #[cfg(unix)]
    let link = downloads.join(format!("unrattle-gh-{dead}-4.zip"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(downloads.join(&keep[0]), &link).unwrap();
    success(
        Command::new(env!("CARGO_BIN_EXE_unrattle"))
            .env("TMPDIR", &downloads)
            .env("TMP", &downloads)
            .env("TEMP", &downloads)
            .arg("convert")
            .arg(fixture("contracts.rt"))
            .arg("--audit")
            .arg("--out")
            .arg(temp.0.join("out"))
            .output()
            .unwrap(),
    );
    assert!(!zip.exists() && !hdr.exists() && dir.is_dir());
    for name in keep {
        assert!(downloads.join(name).is_file());
    }
    #[cfg(unix)]
    assert!(link.is_symlink());
}
