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
            .env_remove("CARGO_TARGET_DIR")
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
