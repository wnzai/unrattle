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
    assert!(String::from_utf8_lossy(&repeated.stderr).contains("new or empty"));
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
    let mut passes = 0;
    let mut failures = 0;
    for (name, expected_error) in [
        ("prime_explorer", None),
        ("sequences", None),
        ("settings_parser", None),
        ("shape_report", None),
        (
            "early_return",
            Some("early_return.rt:8: Rattle's numeric main exit status"),
        ),
        (
            "unwrapping-sure",
            Some("unwrapping-sure.rt:6: Unsupported Rattle attribute"),
        ),
    ] {
        let project = temp.0.join(name);
        let result = migrate(&upstream.join(format!("{name}.rt")), &project, None);
        if let Some(expected) = expected_error {
            assert!(!result.status.success(), "{name}");
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(stderr.contains(expected), "{stderr}");
            assert!(!project.exists());
            eprintln!("{name}: {expected}");
            failures += 1;
        } else {
            success(result);
            let run = cargo(&project, "run", &["--quiet"]);
            let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
            success(run);
            let expected =
                fs::read_to_string(upstream.join(format!("expected/{name}.txt"))).unwrap();
            assert_eq!(stdout, expected, "{name} output differs from upstream");
            passes += 1;
        }
    }
    eprintln!("Official corpus: {passes} migrated and ran, {failures} blocked.");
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
