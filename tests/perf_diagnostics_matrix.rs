use std::{fs, path::PathBuf, process::Command};
use unrattle::{
    convert::Mode,
    project::{Input, SourceFile, migrate, push_entries_json},
};

fn project(files: Vec<SourceFile>) -> Input {
    Input {
        directory: true,
        files,
        package: "matrix".into(),
        build_bazel: None,
    }
}

#[test]
fn scalar_columns_and_safe_diagnostics() {
    for newline in ["\n", "\r\n"] {
        let prefix = "\tfn f(){ /*雪😀*/ ";
        let controls = "\u{200b}\u{feff}\u{202e}\u{2066}\u{2028}\u{2029}\u{1b}";
        let source = format!(
            "#![dialect(Rust)]{newline}{prefix}unsafe {{}} /* ``<img>{controls} */ }}{newline}"
        );
        let result = migrate(
            project(vec![SourceFile {
                path: "src/lib.rt".into(),
                text: Ok(source),
            }]),
            Mode::Checked,
        );
        let entry = result.entries.iter().find(|e| e.code == "UR3001").unwrap();
        assert_eq!(
            (entry.line, entry.col),
            (Some(2), Some(prefix.chars().count() + 1))
        );
        let mut json = String::new();
        push_entries_json(&mut json, &result.entries);
        for text in [
            entry.snippet.as_ref().unwrap(),
            &result.report,
            &result.readiness_markdown(),
            &json,
        ] {
            for ch in controls.chars() {
                assert!(!text.contains(ch), "{text}");
                assert!(text.contains(&format!("\\u{{{:X}}}", ch as u32)), "{text}");
            }
        }
    }
}

#[test]
fn missing_module_path_is_safe_in_message_and_fix() {
    let result = migrate(
        project(vec![SourceFile {
            path: "src/lib.rs".into(),
            text: Ok("#[path = \"[link](x)\u{200b}\u{2028}.rs\"]\nmod missing;\n".into()),
        }]),
        Mode::Checked,
    );
    let entry = result.entries.iter().find(|e| e.code == "UR4006").unwrap();
    for value in [&entry.message, entry.suggestion.as_ref().unwrap()] {
        assert!(
            value.contains("`[link](x)\\u{200B}\\u{2028}.rs`"),
            "{value}"
        );
    }
}

struct Workspace(PathBuf);
impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn checked_modules_are_deterministic_and_warning_free() {
    let mut root = String::from("#![dialect(Rust)]\n");
    let mut files = Vec::new();
    for i in 0..200 {
        root.push_str(&format!("pub mod m{i};\n"));
        files.push(SourceFile {
            path: format!("src/m{i}.rt").into(),
            text: Ok("pub fn f(x:u8)->u8 requires { x ≡ 7 } { x }\n".into()),
        });
    }
    files.push(SourceFile {
        path: "src/lib.rt".into(),
        text: Ok(root),
    });
    let a = migrate(
        project(
            files
                .iter()
                .map(|f| SourceFile {
                    path: f.path.clone(),
                    text: f.text.clone(),
                })
                .collect(),
        ),
        Mode::Checked,
    );
    files.reverse();
    let b = migrate(project(files), Mode::Checked);
    assert!(a.write && b.write);
    assert_eq!(a.files.len(), 201);
    assert_eq!(a.files, b.files);
    assert_eq!(a.manifest, b.manifest);
    assert_eq!(a.report, b.report);
    assert_eq!(a.readiness_markdown(), b.readiness_markdown());
    verify_generated(a, true);
}

fn verify_generated(a: unrattle::project::Migration, lint: bool) {
    let tmp = Command::new("mktemp")
        .arg("-d")
        .arg(std::env::temp_dir().join("orca-unrattle-run22-XXXX"))
        .output()
        .unwrap();
    assert!(tmp.status.success());
    let dir = Workspace(String::from_utf8(tmp.stdout).unwrap().trim_end().into());
    fs::create_dir(dir.0.join("src")).unwrap();
    fs::write(dir.0.join("Cargo.toml"), a.manifest).unwrap();
    for (path, text) in a.files {
        fs::write(dir.0.join("src").join(path), text).unwrap();
    }
    for args in [
        &["check", "--offline"][..],
        &["clippy", "--offline", "--", "-D", "warnings"],
    ] {
        if !lint && args[0] == "clippy" {
            continue;
        }
        let output = Command::new("cargo")
            .args(args)
            .current_dir(&dir.0)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn modules(root: &str, mode: Mode) -> unrattle::project::Migration {
    let files = [
        ("src/lib.rs", root),
        ("src/x.rs", ""),
        ("src/a.rs", "#[path = \"x.rs\"] pub mod x;"),
        ("src/b.rs", "#[path = \"x.rs\"] pub mod x;"),
    ];
    migrate(
        project(
            files
                .into_iter()
                .map(|(path, text)| SourceFile {
                    path: path.into(),
                    text: Ok(text.into()),
                })
                .collect(),
        ),
        mode,
    )
}

#[test]
fn duplicate_modules_block_only_matching_names_and_guards_in_one_scope() {
    for mode in [Mode::Strict, Mode::Checked, Mode::Audit] {
        let result = modules("mod x; mod x;", mode);
        assert!(!result.readiness().ready_to_compile);
        assert_eq!(result.write, matches!(mode, Mode::Audit));
        let e = result.entries.iter().find(|e| e.code == "UR4012").unwrap();
        assert_eq!(
            (e.line, e.col, e.severity()),
            (Some(1), Some(12), "blocker")
        );
        assert!(e.suggestion.as_ref().unwrap().contains("rename"));
    }
    for source in [
        "#[cfg(unix)] mod x;\n#[cfg( unix )] mod x;",
        "mod a { mod x {} mod r#x {} }",
        "mod x; #[path=\"a.rs\"] mod x;",
    ] {
        assert!(
            modules(source, Mode::Checked)
                .entries
                .iter()
                .any(|e| e.code == "UR4012")
        );
    }
    assert!(
        !modules(
            "#[cfg(unix)] mod x; #[cfg(not(unix))] mod x;",
            Mode::Checked
        )
        .entries
        .iter()
        .any(|e| e.code == "UR4012")
    );
    for root in [
        "pub mod a; pub mod b;",
        "pub mod x; #[path=\"x.rs\"] pub mod other;",
    ] {
        let result = modules(root, Mode::Strict);
        assert!(
            result.write && result.readiness().ready_to_compile,
            "{}",
            result.report
        );
        assert!(
            result
                .entries
                .iter()
                .any(|e| e.code == "UR4011" && e.label == "retained")
        );
        verify_generated(result, false);
    }
}

#[test]
fn module_guards_normalize_without_assuming_the_host_target() {
    for root in [
        "#[cfg(unix)] mod x; #[cfg(windows)] mod x;",
        "#[cfg(all(unix, windows))] mod x; #[cfg(unix)] mod x;",
        "#[cfg(feature = \"a\")] mod x; #[cfg(feature = \"b\")] mod x;",
        "#[cfg(target_os=\"linux\")] mod x; #[cfg(target_os=\"macos\")] mod x;",
        "#[cfg(all(target_os=\"linux\",target_os=\"macos\"))] mod x; mod x;",
        "#[cfg(any())] mod x; #[cfg(any())] mod x;",
        "#[cfg(unix)] mod x; #[cfg(not(unix))] mod x;",
        "#[cfg(not(all()))] mod x; #[cfg(not(all()))] mod x;",
        "#[cfg(all(unix, not(unix)))] mod x; #[cfg(all(unix, not(unix)))] mod x;",
        "#[cfg(false)] mod x; #[cfg(false)] mod x;",
        "#[cfg(all(unix,test))] #[cfg(not(all(test,unix)))] mod x; #[cfg(all(unix,test))] #[cfg(not(all(test,unix)))] mod x;",
    ] {
        let result = modules(root, Mode::Strict);
        assert!(!result.entries.iter().any(|e| e.code == "UR4012"), "{root}");
        assert!(
            result.write && result.readiness().ready_to_compile,
            "{}",
            result.report
        );
        verify_generated(result, false);
    }
    for root in [
        "#[cfg_attr(unix, path = \"x.rs\")] mod x; mod x;",
        "#[cfg(unix)] mod x; mod x;",
        "#[cfg(unix)] mod x; #[cfg(any(unix, windows))] mod x;",
        "#[cfg(all(unix, any(unix, windows)))] mod x; #[cfg(unix)] mod x;",
        "#[cfg(not(any(unix, windows)))] mod x; #[cfg(all(not(unix), not(windows)))] mod x;",
        "mod x; #[cfg(all())] mod x;",
        "#[cfg(any(a,b,c,d,e,f,g,h,i))] mod x; #[cfg(any(i,h,g,f,e,d,c,b,a))] mod x;",
        "#[cfg(windows)] mod x; #[cfg(unix)] mod x; #[cfg(all(unix,test))] mod x;",
        "mod x; #[cfg(true)] mod x;",
        "mod x; #[cfg(any(unix,not(unix)))] mod x;",
        "#[cfg(unix)] mod x; #[cfg(all(unix))] mod x;",
        "#[cfg(unix)] mod x; #[cfg(any(unix))] mod x;",
        "#[cfg(unix)] mod x; #[cfg(not(not(unix)))] mod x;",
        "#[cfg(unix)] #[cfg(test)] mod x; #[cfg(all(test, all(unix,unix),true))] mod x;",
        r#"#[cfg(any(unix,target_os="linux"))] mod x; #[cfg(any(target_os = "linux", any(unix, false),))] mod x;"#,
    ] {
        let result = modules(root, Mode::Checked);
        assert!(
            !result.write && !result.readiness().ready_to_compile,
            "{root}"
        );
        assert!(
            result
                .entries
                .iter()
                .any(|e| e.code == "UR4012" && e.severity() == "blocker"),
            "{root}"
        );
    }
}

#[test]
fn module_guards_keep_all_prior_declarations_and_bound_the_truth_table() {
    // The second declaration implies the first. Only the third implies neither
    // the first nor its negation, but the second implies the third.
    let result = modules(
        "#[cfg(a)] mod x;\n#[cfg(all(a,b))] mod x;\n#[cfg(b)] mod x;",
        Mode::Checked,
    );
    let blocked: Vec<_> = result
        .entries
        .iter()
        .filter(|e| e.code == "UR4012")
        .map(|e| e.line)
        .collect();
    assert_eq!(blocked, [Some(2), Some(3)]);
    for key in [
        "target_os",
        "target_arch",
        "target_env",
        "target_endian",
        "target_pointer_width",
        "target_vendor",
    ] {
        let source = format!(r#"#[cfg(all({key}="a", {key}="b"))] mod x; mod x;"#);
        assert!(
            !modules(&source, Mode::Checked)
                .entries
                .iter()
                .any(|e| e.code == "UR4012"),
            "{key}"
        );
    }
    for (atoms, duplicate) in [("a,b,c,d,e,f,g,h", true), ("a,b,c,d,e,f,g,h,i", false)] {
        let source = format!("#[cfg(a)] mod x; #[cfg(any({atoms}))] mod x;");
        assert_eq!(
            modules(&source, Mode::Checked)
                .entries
                .iter()
                .any(|e| e.code == "UR4012"),
            duplicate
        );
    }
}

#[test]
fn module_platform_guards_and_malformed_predicates() {
    for case in include_str!("fixtures/module-cfg-matrix.txt").lines() {
        let (expected, source) = case.split_once('\t').unwrap();
        if expected != "!" {
            let result = modules(source, Mode::Checked);
            assert_eq!(
                result.entries.iter().any(|e| e.code == "UR4012"),
                expected == "+",
                "{source}\n{}",
                result.report
            );
            assert_eq!(result.write, expected == "-", "{source}");
            assert_eq!(
                result.readiness().ready_to_compile,
                expected == "-",
                "{source}"
            );
            continue;
        }
        let source = format!(
            "// header\r\nmod 普通 {{}} {source} /*\u{1b}\u{202e}*/\n pub(crate) mod x;\nmod x;"
        );
        for mode in [Mode::Strict, Mode::Checked, Mode::Audit] {
            let result = modules(&source, mode);
            assert_eq!(result.write, mode == Mode::Audit, "{source}");
            assert!(!result.readiness().ready_to_compile, "{}", result.report);
            let blockers: Vec<_> = result
                .entries
                .iter()
                .filter(|e| e.severity() == "blocker")
                .collect();
            assert_eq!(blockers.len(), 1, "{source}\n{}", result.report);
            let entry = blockers[0];
            assert_eq!(
                (entry.code, entry.file.as_str(), entry.line, entry.col),
                ("UR4013", "src/lib.rs", Some(2), Some(11)),
                "{source}"
            );
            assert!(
                entry.snippet.as_ref().unwrap().contains(r"\u{1B}\u{202E}"),
                "{source}"
            );
            assert!(
                entry
                    .suggestion
                    .as_ref()
                    .unwrap()
                    .contains("#[cfg(any(unix, windows))]")
            );
            assert!(
                result.report.contains("loc: src/lib.rs:2:11"),
                "{}",
                result.report
            );
        }
    }
    for source in [
        r#"#[cfg(unix)] mod outer { #[cfg(target_os = "windows")] mod x {} mod x {} }"#,
        r#"#[cfg(windows)] mod outer { #[cfg(unix)] mod x {} mod x {} }"#,
        r#"#[cfg(unix)] mod x; #[cfg(target_os = "windows")] mod x;"#,
        r#"#[cfg(not(unix))] mod x; #[cfg(target_os = "macos")] mod x;"#,
        r#"#[cfg(all(not(unix), not(target_family = "windows")))] mod x; #[cfg(unix)] mod x;"#,
    ] {
        verify_generated(modules(source, Mode::Strict), false);
    }
    let source = "mod outer { fn local() { #[cfg()] mod x {} } }";
    let result = modules(source, Mode::Strict);
    assert_eq!(
        result
            .entries
            .iter()
            .find(|e| e.code == "UR4013")
            .map(|e| (e.line, e.col)),
        Some((Some(1), Some(26))),
        "{}",
        result.report
    );
}

#[test]
fn rustc_target_cfgs_confirm_cross_key_rules() {
    let print = |args: &[&str]| {
        let output = Command::new("rustc").args(args).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let targets = print(&["--print", "target-list"]);
    for (target, os, families) in [
        ("powerpc64-ibm-aix", "aix", &["unix"][..]),
        ("aarch64-linux-android", "android", &["unix"][..]),
        ("x86_64-pc-cygwin", "cygwin", &["unix"][..]),
        ("x86_64-unknown-dragonfly", "dragonfly", &["unix"][..]),
        (
            "wasm32-unknown-emscripten",
            "emscripten",
            &["unix", "wasm"][..],
        ),
        ("x86_64-unknown-freebsd", "freebsd", &["unix"][..]),
        ("x86_64-unknown-haiku", "haiku", &["unix"][..]),
        ("i686-unknown-hurd-gnu", "hurd", &["unix"][..]),
        ("x86_64-unknown-illumos", "illumos", &["unix"][..]),
        ("aarch64-apple-ios", "ios", &["unix"][..]),
        ("x86_64-unknown-linux-gnu", "linux", &["unix"][..]),
        ("wasm32-wali-linux-musl", "linux", &["unix", "wasm"][..]),
        ("aarch64-apple-darwin", "macos", &["unix"][..]),
        ("x86_64-unknown-netbsd", "netbsd", &["unix"][..]),
        ("x86_64-unknown-openbsd", "openbsd", &["unix"][..]),
        ("x86_64-unknown-redox", "redox", &["unix"][..]),
        ("sparcv9-sun-solaris", "solaris", &["unix"][..]),
        ("aarch64-apple-tvos", "tvos", &["unix"][..]),
        ("aarch64-apple-watchos", "watchos", &["unix"][..]),
        ("aarch64-apple-visionos", "visionos", &["unix"][..]),
        ("x86_64-pc-windows-msvc", "windows", &["windows"][..]),
        ("wasm32-wasip1", "wasi", &["wasm"][..]),
        ("x86_64-unknown-uefi", "uefi", &[][..]),
        ("thumbv7em-none-eabi", "none", &[][..]),
        ("aarch64-nintendo-switch-freestanding", "horizon", &[][..]),
        ("armv6k-nintendo-3ds", "horizon", &["unix"][..]),
    ] {
        // Tier 3 targets can be added or removed between compiler releases.
        if !targets.lines().any(|candidate| candidate == target) {
            continue;
        }
        let cfg = print(&["--print", "cfg", "--target", target]);
        assert!(
            cfg.lines()
                .any(|line| line == format!("target_os=\"{os}\"")),
            "{target}"
        );
        for platform in ["unix", "windows", "wasm"] {
            let family = format!("target_family=\"{platform}\"");
            assert_eq!(
                cfg.lines().any(|line| line == family),
                families.contains(&platform),
                "{target}"
            );
            if platform != "wasm" {
                assert_eq!(
                    cfg.lines().any(|line| line == platform),
                    families.contains(&platform),
                    "{target}"
                );
            }
        }
    }
}
