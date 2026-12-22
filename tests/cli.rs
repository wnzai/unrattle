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
        .output()
        .unwrap()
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
            "/* UnRattle: Rust dialect (edition 2024). */",
            1
        )
    );
    success(cargo(&project, "check", &[]));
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
        .join(format!("migrated-rattle{}", std::env::consts::EXE_SUFFIX));
    success(Command::new(&exe).current_dir(&project).output().unwrap());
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
    for (name, expected) in [
        (
            "early_return",
            "early_return.rt:8: Rattle's numeric main exit status",
        ),
        (
            "unwrapping-sure",
            "unwrapping-sure.rt:6: Unsupported Rattle attribute",
        ),
    ] {
        let project = temp.0.join(name);
        let result = migrate(&upstream.join(format!("{name}.rt")), &project, None);
        assert!(!result.status.success(), "{name}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains(expected), "{stderr}");
        assert!(!project.exists());
    }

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
        let run = cargo(&project, "run", &["--quiet"]);
        let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
        // Six upstream programs end in a deliberate panic; only stdout is compared.
        let expected = fs::read_to_string(programs.join(name).join("expected.txt")).unwrap();
        assert_eq!(stdout, expected, "{name} output differs from upstream");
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
        ("contract.rt", "contract.rt:5: ensures requires migration"),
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
            "src/main.rs:2: uses crate `below` from below/",
        ),
        (
            "old_edition",
            "BUILD.bazel:5: crate_edition selects an older edition",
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
        assert!(stderr.ends_with("No project written.\n"), "{stderr}");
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
fn symlinked_sources_are_followed() {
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
    success(migrate(&crate_dir, &project, None));
    assert!(project.join("src/main.rs").is_file());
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
    assert!(
        String::from_utf8_lossy(&created.stdout).contains("unrattle convert hello --out hello-rs")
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
    success(run);
    let file = temp.0.join("hello-rs/src/main.rs");
    let before = fs::read(&file).unwrap();
    assert!(!go(&["hello"]).status.success());
    assert_eq!(fs::read(file).unwrap(), before);
    fs::write(temp.0.join("foo.rt"), "#![dialect(Rust)]\nfn main(){}").unwrap();
    success(go(&["convert", "foo.rt", "--check"]));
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
