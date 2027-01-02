use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    process::Command,
};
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

#[test]
fn checked_contracts_compile_across_macro_and_import_scopes() {
    let definition = "macro_rules! def_value { () => { #[allow(non_upper_case_globals)] pub const value:u32=7; } }";
    for (setup, defs) in [
        ("#[macro_use] mod defs;\ndef_value!();".to_owned(), Some(definition)),
        ("mod defs; pub use defs::value;".into(), Some("#[allow(non_upper_case_globals)] pub const value:u32=7;")),
        (format!("{definition}\ndef_value!();"), None),
        ("#[allow(non_upper_case_globals)] pub const r#value:u32=7;".into(), None),
        ("#![allow(non_upper_case_globals)]\npub const value:u32=7; pub const result:u32=7; pub const r#requires:u32=7;".into(), None),
    ] {
        let mut files = vec![SourceFile {
            path: "src/lib.rt".into(),
            text: Ok(format!("#![dialect(Rust)]\n{setup}\npub fn f()->u32 ensures {{ result ≡ 7 }} {{7}}\npub fn g(x:u32)->u32 requires {{ x ≡ 7 }} {{x}}")),
        }];
        if let Some(defs) = defs {
            files.push(SourceFile { path: "src/defs.rt".into(), text: Ok(defs.into()) });
        }
        let migration = migrate(project(files), Mode::Checked);
        assert!(migration.write, "{setup}: {}", migration.report);
        let rust = &migration.files.iter().find(|(p, _)| p.ends_with("lib.rs")).unwrap().1;
        assert!(rust.contains("UnRattle ensures failed") && rust.contains("UnRattle requires failed"), "{rust}");
        assert!(!rust.contains("let "), "{rust}");
        verify_generated(migration, true);
    }
}

#[test]
fn checked_contracts_compile_with_local_value_and_requires_constants() {
    let migration = migrate(
        project(vec![SourceFile {
            path: "src/lib.rt".into(),
            text: Ok("#![dialect(Rust)]\n\
                #[allow(non_upper_case_globals)] pub const value:u32=7;\n\
                pub fn f()->u32 ensures { result ≡ 7 } {7}\n\
                #[allow(non_upper_case_globals)] pub const r#requires:u32=7;\n\
                pub fn g(x:u32)->u32 requires { x ≡ 7 } {x}"
                .into()),
        }]),
        Mode::Checked,
    );
    assert!(migration.write, "{}", migration.summary);
    let rust = &migration.files[0].1;
    assert!(rust.contains("UnRattle ensures failed"));
    assert!(rust.contains("UnRattle requires failed"));
    verify_generated(migration, true);
}

#[test]
fn checked_contracts_avoid_imported_constants_in_nested_modules() {
    let mut source = String::from(
        "\u{feff}#![dialect(Rust)]\r\npub mod inner {\r\n\
         pub const SEVEN: u32 = 7;\r\npub const EIGHT: u32 = 8;\r\n\
         use self::{SEVEN as value, EIGHT as value_1};\r\n\
         pub fn eight() -> u32 ensures { result ≡ 8 } {value_1}\r\n",
    );
    let prefix = "pub fn 雪(r#type: u32) -> u32 ";
    source.push_str(prefix);
    source.push_str("ensures { result ≡ 7 } requires { r#type ≡ 7 } {r#type}\r\n");
    for i in 0..256 {
        source.push_str(&format!(
            "/// Checked identity {i}\r\npub fn f{i}() -> u32 ensures {{ result ≡ 7 }} {{value}}\r\n"
        ));
    }
    source.push_str("}\r\n");
    let migration = migrate(
        project(vec![SourceFile {
            path: "src/lib.rt".into(),
            text: Ok(source),
        }]),
        Mode::Checked,
    );
    assert!(migration.write, "{}", migration.summary);
    let edits: Vec<_> = migration
        .entries
        .iter()
        .filter(|e| e.code == "UR2102")
        .collect();
    assert_eq!(edits.len(), 259);
    assert_eq!(
        (edits[1].line, edits[1].col),
        (Some(7), Some(prefix.chars().count() + 1))
    );
    assert!(edits[1].message.contains("ensures"));
    assert!(edits[2].message.contains("requires"));
    let rust = &migration.files[0].1;
    let body = rust
        .split_once(prefix)
        .unwrap()
        .1
        .split_once("///")
        .unwrap()
        .0;
    assert!(body.find("requires failed").unwrap() < body.find("ensures failed").unwrap());
    verify_generated(migration, true);
}

#[test]
fn checked_globs_need_no_binding_and_trivia_keeps_default_output() {
    let mut files = Vec::new();
    let mut root = String::from("#![dialect(Rust)]\n");
    let checked = "pub fn f(x:u32)->u32 ensures { result ≡ 7 } requires { x ≡ 7 } {x}\n";
    for (module, import, extra) in [
        ("suffix", "pub use crate::defs::suffix::*;", "// value"),
        ("plain", "pub use crate::defs::{plain::*};", ""),
        ("literal", "", r#"pub const S: &str = "devalued";"#),
        ("comment", "", "/* value */ // value"),
        ("raw", "", "pub use crate::defs::plain::value as r#value;"),
    ] {
        root.push_str(&format!("pub mod {module};\n"));
        files.push(SourceFile {
            path: format!("src/{module}.rt").into(),
            text: Ok(format!(
                "{import}\n{extra}\n{checked}pub fn g()->u32 ensures {{ result ≡ 7 }} {{7}}"
            )),
        });
    }
    files.push(SourceFile {
        path: "src/defs.rt".into(),
        text: Ok(
            "pub mod suffix { #[allow(non_upper_case_globals)] pub const value_1:u32=7; }\n\
                  pub mod plain { #[allow(non_upper_case_globals)] pub const value:u32=7; }"
                .into(),
        ),
    });
    root.push_str("pub mod defs;\n");
    files.push(SourceFile {
        path: "src/lib.rt".into(),
        text: Ok(root),
    });
    let migration = migrate(project(files), Mode::Checked);
    assert!(migration.write, "{}", migration.report);
    for (path, rust) in &migration.files {
        if matches!(
            path.to_str(),
            Some("literal.rs" | "comment.rs" | "plain.rs" | "suffix.rs" | "raw.rs")
        ) {
            assert_eq!(rust.matches("::core::convert::identity").count(), 3);
            assert!(!rust.contains("let value"));
        }
    }
    verify_generated(migration, true);
}

#[test]
fn macro_tokens_do_not_turn_multiplication_into_a_glob() {
    let mut reference = None;
    for expression in [
        "stringify!(abc).len() * 2",
        "stringify!(use).len() * 2",
        "core::stringify!(use).len() * 2",
        "r#stringify!(use).len() * 2",
        "bar!(use $(x)) * 2",
        "bar!(use $(x)+) * 2",
        "bar!(use $(x)*) * 2",
        "bar!(use $(x)?) * 2",
        "tokens!(bar(use)) * 2",
        "tokens!(use foo(bar)) * 2",
        "stringify![use].len() * 2",
        "stringify!{use}.len() * 2",
        "tokens!(use) * 2",
        "tokens![use] * 2",
        "tokens!{use} * 2",
        "tokens!(use x = y * 2) * 2",
        "tokens!(use x: *const u8) * 2",
    ] {
        let definition = if expression.starts_with("bar!") {
            "macro_rules! bar { ($($t:tt)*) => { 3usize } }"
        } else if expression.starts_with("tokens!") {
            "macro_rules! tokens { ($($t:tt)*) => { 3usize } }"
        } else {
            ""
        };
        let result = migrate(
            project(vec![SourceFile {
                path: "src/lib.rt".into(),
                text: Ok(format!(
                    "#![dialect(Rust)]\n{definition}\n\
                     pub const N: usize = {expression};\npub fn f() -> u32 ensures {{ result ≡ 7 }} {{ 7 }}"
                )),
            }]),
            Mode::Checked,
        );
        assert!(result.write, "{expression}: {}", result.report);
        let lowered = result.files[0].1.lines().last().unwrap();
        assert!(
            lowered.contains("::core::convert::identity"),
            "{expression}: {lowered}"
        );
        assert_eq!(reference.get_or_insert_with(|| lowered.to_owned()), lowered);
        verify_generated(result, true);
    }
}

#[test]
fn builtin_macro_text_does_not_change_checked_output() {
    for expression in [
        "stringify!(value)",
        "r#stringify!(value)",
        "stringify!(use a::*;)",
        "std::stringify!(value)",
        "::core::stringify!((use defs::{*, X}; value))",
    ] {
        let result = migrate(
            project(vec![SourceFile {
                path: "src/lib.rt".into(),
                text: Ok(format!(
                    "#![dialect(Rust)]\npub const S: &str = {expression};\n\
                     pub fn f()->u32 ensures {{ result ≡ 7 }} {{7}}"
                )),
            }]),
            Mode::Checked,
        );
        assert!(result.write, "{}", result.report);
        assert!(
            result.files[0].1.contains("::core::convert::identity"),
            "{expression}"
        );
        verify_generated(result, true);
    }
}

#[test]
fn checked_globs_survive_nested_groups_visibility_and_block_scope() {
    let mut files = vec![SourceFile {
        path: "src/defs.rt".into(),
        text: Ok("pub mod b { #[allow(non_upper_case_globals)] pub const value:u32=7; pub const X:u32=1; } pub const C:u32=2;".into()),
    }];
    let mut root = String::from("#![dialect(Rust)]\npub mod defs;\n");
    let checked = "fn f() -> u32 ensures { result ≡ 7 } { 7 }";
    for (module, source) in [
        (
            "local",
            format!("pub fn run()->u32 {{ use crate::defs::b::*; {checked} f()+X }}"),
        ),
        (
            "visible",
            format!("pub(crate) use crate::defs::b::*; {checked} pub fn run()->u32 {{ f()+X }}"),
        ),
        (
            "nested",
            format!("pub use crate::defs::{{b::*, C}}; pub {checked}"),
        ),
        (
            "group",
            format!("pub use crate::defs::b::{{*, X}}; pub {checked}"),
        ),
    ] {
        root.push_str(&format!("pub mod {module};\n"));
        files.push(SourceFile {
            path: format!("src/{module}.rt").into(),
            text: Ok(source),
        });
    }
    files.push(SourceFile {
        path: "src/lib.rt".into(),
        text: Ok(root),
    });
    let result = migrate(project(files), Mode::Checked);
    assert!(result.write, "{}", result.report);
    assert_eq!(
        result
            .files
            .iter()
            .filter(|(_, rust)| rust.contains("::core::convert::identity"))
            .count(),
        4
    );
    verify_generated(result, true);
}

#[test]
fn checked_macro_imports_and_shadowed_stringify_avoid_constant_patterns() {
    let constant = "#[allow(non_upper_case_globals)] pub const value:u32=7;";
    let passthrough = "macro_rules! stringify { ($i:item) => { $i } }";
    let exported = "macro_rules! stringify { ($i:item) => { $i } } pub(crate) use stringify;";
    for (source, defs) in [
        (
            "macro_rules! import { ($($p:ident)::+) => { pub use $($p::)+*; } } import!(defs);"
                .into(),
            Some(constant),
        ),
        (
            "macro_rules! import { ($($p:ident)::+) => { pub use $($p::)* *; } } import!(defs);"
                .into(),
            Some(constant),
        ),
        (
            "macro_rules! import { ($($p:ident)?) => { pub use $($p::)?*; } } import!(defs);"
                .into(),
            Some(constant),
        ),
        (
            "macro_rules! import { ($($x:ident),*) => { pub use defs::{$($x,)* *}; } } import!(X);"
                .into(),
            Some("#[allow(non_upper_case_globals)] pub const value:u32=7; pub const X:u32=7;"),
        ),
        (
            "macro_rules! import { ($($p:ident)::+) => { pub use $($p)::+::*; } } import!(defs);"
                .into(),
            Some(constant),
        ),
        (
            format!("use crate::defs as core; core::r#stringify!{{{constant}}}"),
            Some(exported),
        ),
        (
            format!("use crate::defs as std; std::r#stringify!{{{constant}}}"),
            Some(exported),
        ),
        (
            format!("pub mod core {{ {exported} }} core::stringify!{{{constant}}}"),
            None,
        ),
        (
            "macro_rules! import { ($p:ident) => { pub use $p::*; } } import!(defs);".into(),
            Some(constant),
        ),
        (
            "macro_rules! import { () => { pub use $crate::defs::*; } } import!();".into(),
            Some(constant),
        ),
        (format!("{passthrough} stringify!{{{constant}}}"), None),
        (
            format!("{passthrough} stringify!{{pub use defs::*;}}"),
            Some(constant),
        ),
        (
            format!("stringify!{{{constant}}} use crate::defs::emit as stringify;"),
            Some("macro_rules! emit { ($i:item) => { $i } } pub(crate) use emit;"),
        ),
        (
            format!("use crate::defs::stringify; r#stringify!{{{constant}}}"),
            Some(exported),
        ),
        (format!("defs::stringify!{{{constant}}}"), Some(exported)),
    ] {
        let mut files = Vec::new();
        let mut root = String::from("#![dialect(Rust)]\n");
        if let Some(text) = defs {
            root.push_str("pub mod defs;\n");
            files.push(SourceFile {
                path: "src/defs.rt".into(),
                text: Ok(text.into()),
            });
        }
        root.push_str(&source);
        root.push_str("\npub fn f()->u32 ensures { result ≡ 7 } {7}\n");
        files.push(SourceFile {
            path: "src/lib.rt".into(),
            text: Ok(root),
        });
        let result = migrate(project(files), Mode::Checked);
        assert!(result.write, "{source}: {}", result.report);
        assert!(
            result
                .files
                .iter()
                .any(|(_, rust)| rust.contains("::core::convert::identity")),
            "{source}"
        );
        verify_generated(result, true);
    }
}

#[test]
fn macro_use_can_shadow_raw_stringify_across_files() {
    let result = migrate(
        project(vec![
            SourceFile {
                path: "src/macs.rt".into(),
                text: Ok("macro_rules! stringify { ($i:item) => { $i } }".into()),
            },
            SourceFile {
                path: "src/lib.rt".into(),
                text: Ok("#![dialect(Rust)]\n#[macro_use] mod macs;\n\
                    r#stringify!{#[allow(non_upper_case_globals)] pub const value:u32=7;}\n\
                    pub fn f()->u32 ensures { result ≡ 7 } {7}"
                    .into()),
            },
        ]),
        Mode::Checked,
    );
    assert!(result.write, "{}", result.report);
    verify_generated(result, true);
}

#[test]
fn checked_binding_does_not_search_numbered_suffixes() {
    let mut names = String::from("value");
    for i in 1..=16_000 {
        names.push_str(&format!(",value_{i}"));
    }
    for source in [
        format!("// {names}"),
        format!("pub enum Names {{ {names} }}"),
    ] {
        let result = migrate(
            project(vec![SourceFile {
                path: "src/lib.rt".into(),
                text: Ok(format!(
                    "#![dialect(Rust)]\n{source}\npub fn f()->u32 ensures {{ result ≡ 7 }} {{7}}"
                )),
            }]),
            Mode::Checked,
        );
        assert!(result.write);
        let rust = &result.files[0].1;
        assert!(!rust.contains("let value:"));
        assert!(!rust.contains("let value_"));
    }
}

fn verify_generated(a: unrattle::project::Migration, lint: bool) {
    let tmp = Command::new("mktemp")
        .arg("-d")
        .arg(std::env::temp_dir().join("orca-unrattle-run23-cfg-implications-XXXX"))
        .output()
        .unwrap();
    assert!(tmp.status.success());
    let dir = Workspace(String::from_utf8(tmp.stdout).unwrap().trim_end().into());
    fs::create_dir(dir.0.join("src")).unwrap();
    fs::write(dir.0.join("Cargo.toml"), a.manifest).unwrap();
    for (path, text) in a.files {
        let target = dir.0.join("src").join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, text).unwrap();
    }
    for args in [
        &["check", "--offline"][..],
        &[
            "clippy",
            "--offline",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    ] {
        if !lint && args[0] == "clippy" {
            continue;
        }
        let output = Command::new("cargo")
            .args(args)
            .current_dir(&dir.0)
            .env("CARGO_TARGET_DIR", dir.0.join("target"))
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
    let mut observed: BTreeMap<String, BTreeSet<[bool; 3]>> = BTreeMap::new();
    for target in print(&["--print", "target-list"]).lines() {
        let cfg = print(&["--print", "cfg", "--target", target]);
        let os = cfg
            .lines()
            .find_map(|line| {
                line.strip_prefix("target_os=\"")
                    .and_then(|os| os.strip_suffix('"'))
            })
            .unwrap_or_else(|| panic!("{target} has no target_os"));
        let families = ["unix", "windows", "wasm"].map(|platform| {
            let family = format!("target_family=\"{platform}\"");
            let member = cfg.lines().any(|line| line == family);
            if platform != "wasm" {
                assert_eq!(cfg.lines().any(|line| line == platform), member, "{target}");
            }
            member
        });
        observed.entry(os.to_owned()).or_default().insert(families);
    }

    // A duplicate against an unconditional declaration probes whether each
    // exact family combination is considered live for the selected OS.
    for (os, observed) in observed {
        for mask in 0..8 {
            let families = [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0];
            let predicates = ["unix", "windows", r#"target_family = "wasm""#]
                .into_iter()
                .zip(families)
                .map(|(predicate, enabled)| {
                    if enabled {
                        predicate.to_owned()
                    } else {
                        format!("not({predicate})")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let source =
                format!(r#"#[cfg(all(target_os = "{os}", {predicates}))] mod x {{}} mod x {{}}"#);
            let result = modules(&source, Mode::Strict);
            assert_eq!(
                result.entries.iter().any(|entry| entry.code == "UR4012"),
                observed.contains(&families),
                "{source}\n{}",
                result.report
            );
        }
    }
}

#[test]
fn conditional_unicode_paths_and_numeric_main_keep_exact_locations() {
    let root = "\u{feff}#![dialect(Rust)]\r\n\
                fn main() -> u8 { if std::env::args().len() > 1 { return 7; } return /* 雪 */ ((0)) }\r\n\
                /// Unix\r\n#[cfg(unix)]\r\npub mod 数学;\r\n\
                #[cfg(not(unix))]\r\npub mod 数学;\r\n\
                #[cfg(any())] mod 缺少;\r\n";
    let result = migrate(
        project(vec![
            SourceFile {
                path: "src/main.rt".into(),
                text: Ok(root.into()),
            },
            SourceFile {
                path: "src/数学.rt".into(),
                text: Ok("pub fn first<T>(s: &[T]) -> Option<&T> { s.first() }".into()),
            },
        ]),
        Mode::Strict,
    );
    assert!(result.write, "{}", result.report);
    let rust = &result
        .files
        .iter()
        .find(|(p, _)| p.ends_with("main.rs"))
        .unwrap()
        .1;
    assert!(rust.contains("return 7;"));
    assert!(rust.contains("/* 雪 */ 0"));
    assert_eq!(rust.matches("#[path = \"数学.rs\"]").count(), 2);
    let mut lines = Vec::new();
    for entry in result.entries.iter().filter(|e| e.code == "UR4004") {
        let (path, line) = entry.output.as_ref().unwrap();
        assert_eq!(path, "main.rs");
        assert!(
            rust.lines()
                .nth(line - 1)
                .unwrap()
                .contains("UnRattle: added")
        );
        lines.push((entry.line.unwrap(), *line));
    }
    assert_eq!(lines, [(5, 6), (7, 11)]);
    verify_generated(result, true);
}

#[test]
fn inline_module_conversion_scales_with_source_size() {
    // No cfg attributes. A full-source search for each child item makes the
    // padded comment disproportionately expensive as the module grows.
    fn best(items: usize) -> std::time::Duration {
        let mut src = String::from("#![dialect(Rust)]\npub mod inner {\n");
        for i in 0..items {
            src.push_str(&format!(
                "// {:256}\npub fn f{i}() -> u32 {{ {i} }}\n",
                "雪"
            ));
        }
        src.push('}');
        (0..3)
            .map(|_| {
                let start = std::time::Instant::now();
                let out = unrattle::convert::convert(&src, true, true, Mode::Strict);
                let elapsed = start.elapsed();
                assert!(out.rust.ends_with('}'));
                elapsed
            })
            .min()
            .unwrap()
    }
    // Eight times the input, with headroom for scheduler noise on CI.
    let small = best(256);
    let large = best(2048);
    assert!(
        large < small * 24,
        "256 items {small:?}, 2048 items {large:?}"
    );
}

#[test]
fn unicode_module_subtrees_respect_guard_liveness() {
    for (attr, expected, compile) in [
        ("#[cfg(any())] ", None, true),
        ("#[cfg(not(all()))] ", None, true),
        ("#[cfg(all(unix, windows))] ", None, true),
        ("#[cfg(windows)] ", Some("retained"), !cfg!(windows)),
        ("#[cfg(unix)] ", Some("retained"), !cfg!(unix)),
        ("#[cfg(feature = \"snow\")] ", Some("retained"), false),
        ("#[cfg(all())] ", Some("rejected"), false),
        ("", Some("rejected"), false),
    ] {
        for mode in [Mode::Strict, Mode::Checked] {
            let root = format!("#![dialect(Rust)]\n{attr}pub mod 雪;\n");
            let files = [
                ("src/lib.rt", root.as_str()),
                ("src/雪.rt", "pub mod next;"),
                ("src/雪/next.rt", "pub fn f() {}"),
            ]
            .into_iter()
            .map(|(path, text)| SourceFile {
                path: path.into(),
                text: Ok(text.into()),
            })
            .collect();
            let result = migrate(project(files), mode);
            assert_eq!(
                result.write,
                expected != Some("rejected"),
                "{}",
                result.report
            );
            let hits: Vec<_> = result
                .entries
                .iter()
                .filter(|e| e.code == "UR4005")
                .collect();
            assert_eq!(hits.len(), usize::from(expected.is_some()), "{attr}");
            if let Some(label) = expected {
                let hit = hits[0];
                assert_eq!(
                    (hit.label, hit.line, hit.col),
                    (label, Some(2), Some(attr.chars().count() + 9))
                );
                assert!(hit.suggestion.as_ref().unwrap().contains("雪/mod.rs"));
                if label == "retained" {
                    assert!(result.report.contains("On targets where its cfg is active"));
                    assert!(hit.message.contains("and add #[path]"));
                }
            }
            assert!(!result.entries.iter().any(|e| e.code == "UR4004"));
            if result.write {
                let lib = &result
                    .files
                    .iter()
                    .find(|(p, _)| p.ends_with("lib.rs"))
                    .unwrap()
                    .1;
                assert!(lib.contains(&format!("{attr}pub mod 雪;")));
                assert!(!lib.contains("#[path"));
            }
            if compile {
                verify_generated(result, true);
            }
        }
    }
}

#[test]
fn unicode_subtree_inherits_inline_and_external_guards() {
    for (outer, inner, expected) in [
        ("any()", "", None),
        ("unix", "windows", None),
        ("windows", "", Some("retained")),
        ("unix", "", Some("retained")),
        ("feature = \"snow\"", "", Some("retained")),
        ("all()", "", Some("rejected")),
        ("", "", Some("rejected")),
    ] {
        let attr = |s: &str| {
            if s.is_empty() {
                String::new()
            } else {
                format!("#[cfg({s})] ")
            }
        };
        for inline in [true, false] {
            let child = format!("{}pub mod layer {{\n    pub mod 雪;\n}}", attr(inner));
            let parent = if inline {
                format!("pub mod outer {{ {child} }}")
            } else {
                "pub mod outer;".into()
            };
            let root = format!("#![dialect(Rust)]\n{}{parent}\n", attr(outer));
            for repaired in [false, true] {
                let mut files = vec![
                    ("src/lib.rt", root.as_str()),
                    (
                        if repaired {
                            "src/outer/layer/雪/mod.rt"
                        } else {
                            "src/outer/layer/雪.rt"
                        },
                        "pub mod next;",
                    ),
                    ("src/outer/layer/雪/next.rt", "pub fn f() {}"),
                ];
                if !inline {
                    files.push(("src/outer.rt", &child));
                }
                let result = migrate(
                    project(
                        files
                            .into_iter()
                            .map(|(path, text)| SourceFile {
                                path: path.into(),
                                text: Ok(text.into()),
                            })
                            .collect(),
                    ),
                    Mode::Strict,
                );
                let hits: Vec<_> = result
                    .entries
                    .iter()
                    .filter(|e| e.code == "UR4005")
                    .collect();
                assert_eq!(
                    hits.len(),
                    usize::from(!repaired && expected.is_some()),
                    "{}",
                    result.report
                );
                if let Some(hit) = hits.first() {
                    assert_eq!(Some(hit.label), expected);
                    assert_eq!(
                        (hit.line, hit.col),
                        (Some(if inline { 3 } else { 2 }), Some(13))
                    );
                    assert!(
                        hit.suggestion
                            .as_ref()
                            .unwrap()
                            .contains("outer/layer/雪/mod.rs")
                    );
                    if hit.label == "retained" {
                        assert!(hit.message.contains("mod.rt"));
                        assert!(hit.suggestion.as_ref().unwrap().contains("mod.rt"));
                    }
                }
                assert_eq!(
                    result.write,
                    repaired || expected != Some("rejected"),
                    "{}",
                    result.report
                );
                assert_eq!(
                    result.entries.iter().any(|e| e.code == "UR4004"),
                    repaired && expected.is_some()
                );
                if (repaired || expected.is_none())
                    && outer != "all()"
                    && !outer.starts_with("feature")
                {
                    verify_generated(result, true);
                }
            }
        }
    }
}

#[test]
fn unicode_subtree_checks_every_explicit_parent_route() {
    for (alias, expected) in [
        ("", "retained"),
        ("#[path = \"shared.rs\"] pub mod alias;", "rejected"),
    ] {
        let root = format!("#[cfg(windows)] #[path = \"shared.rs\"] pub mod outer;\n{alias}");
        let files = [
            ("src/lib.rs", root.as_str()),
            ("src/shared.rs", "pub mod 雪;"),
            ("src/雪.rs", "pub mod next;"),
            ("src/雪/next.rs", "pub fn f() {}"),
        ]
        .into_iter()
        .map(|(path, text)| SourceFile {
            path: path.into(),
            text: Ok(text.into()),
        })
        .collect();
        let result = migrate(project(files), Mode::Strict);
        let hit = result.entries.iter().find(|e| e.code == "UR4005").unwrap();
        assert_eq!(hit.label, expected, "{}", result.report);
    }
}

#[test]
fn unconditional_unicode_route_wins_over_shared_cfg_fanout() {
    for depth in [7, 8] {
        for direct in ["aa", "zz"] {
            let file = |name: &str, text: String| SourceFile {
                path: format!("src/{name}.rs").into(),
                text: Ok(text),
            };
            let mut files = vec![
                file(
                    "lib",
                    if direct == "aa" {
                        "pub mod aa; pub mod m0;"
                    } else {
                        "pub mod m0; pub mod zz;"
                    }
                    .into(),
                ),
                file(direct, "#[path=\"shared.rs\"] pub mod s;".into()),
                file("shared", "// shared\npub mod 雪;".into()),
                file("雪", "pub mod next;".into()),
                file("雪/next", "pub fn f() {}".into()),
            ];
            for i in 0..depth {
                let next = if i + 1 == depth {
                    "shared".into()
                } else {
                    format!("m{}", i + 1)
                };
                files.push(file(&format!("m{i}"), format!(
                    "#[cfg(windows)] #[path=\"{next}.rs\"] pub mod left;\n#[cfg(windows)] #[path=\"{next}.rs\"] pub mod right;"
                )));
            }
            let inactive = files
                .iter()
                .map(|f| SourceFile {
                    path: f.path.clone(),
                    text: if f.path.ends_with("lib.rs") {
                        Ok(format!(
                            "#[cfg(any())] pub mod {direct}; #[cfg(unix)] pub mod m0;"
                        ))
                    } else {
                        f.text.clone()
                    },
                })
                .collect();
            let result = migrate(project(inactive), Mode::Strict);
            assert!(
                !result.entries.iter().any(|e| e.code == "UR4005"),
                "{}",
                result.report
            );
            let result = migrate(project(files), Mode::Strict);
            let hit = result.entries.iter().find(|e| e.code == "UR4005").unwrap();
            assert_eq!(hit.label, "rejected", "{direct} depth {depth}");
            assert!(!result.write);
        }
    }
}

#[test]
fn nested_paths_keep_first_scalar_location_and_ignore_non_roots() {
    let prefix = "pub fn f(雪: /*😀*/ ";
    let line = format!("{prefix}r#zeta::Value, _: alpha::Value) {{ zeta::call(); }}");
    let source = format!(
        "\u{feff}#![dialect(Rust)]\r\n\
         // zeta:: alpha::\r\n\
         const S: &str = \"zeta::\";\r\n\
         use outer::zeta::Other;\r\n\
         {line}\r\n"
    );
    for mode in [Mode::Strict, Mode::Checked, Mode::Audit] {
        let files = [
            ("src/lib.rt", source.as_str()),
            ("vendor/zeta/src/lib.rs", ""),
            ("vendor/alpha/src/lib.rs", ""),
        ]
        .into_iter()
        .map(|(path, text)| SourceFile {
            path: path.into(),
            text: Ok(text.into()),
        })
        .collect();
        let result = migrate(project(files), mode);
        let findings: Vec<_> = result
            .entries
            .iter()
            .filter(|e| e.code == "UR4010")
            .collect();
        assert_eq!(findings.len(), 2, "{}", result.report);
        for (name, col) in [
            ("zeta", prefix.chars().count() + 1),
            (
                "alpha",
                line.split_once("alpha").unwrap().0.chars().count() + 1,
            ),
        ] {
            let entry = findings.iter().find(|e| e.message.contains(name)).unwrap();
            assert_eq!((entry.line, entry.col), (Some(5), Some(col)));
            assert_eq!(entry.snippet.as_deref(), Some(line.as_str()));
            assert!(entry.suggestion.as_ref().unwrap().contains("Cargo.toml"));
        }
    }
}

#[test]
fn path_roots_skip_qualified_segments_and_macro_variables() {
    use unrattle::convert::path_root_location;
    for source in [
        "outer::dep::item",
        "obj.dep::item",
        "$dep::item",
        "dep: :item /* :: */",
        "cr#\"dep::item\"#",
    ] {
        assert_eq!(path_root_location(source, "dep"), None, "{source}");
    }
    assert_eq!(
        path_root_location("雪: r#dep /* comment */ ::Item", "dep"),
        Some((1, 4))
    );
}

#[test]
fn raw_local_module_shadows_a_nested_crate() {
    let files = [
        (
            "src/lib.rs",
            "mod r#type; pub fn value() -> u8 { r#type::VALUE }",
        ),
        ("src/type.rs", "pub const VALUE: u8 = 1;"),
        ("vendor/type/src/lib.rs", "pub const VALUE: u8 = 2;"),
    ]
    .into_iter()
    .map(|(path, text)| SourceFile {
        path: path.into(),
        text: Ok(text.into()),
    })
    .collect();
    let result = migrate(project(files), Mode::Strict);
    assert!(result.write, "{}", result.report);
    assert!(!result.manifest.contains("[dependencies]"));
    assert!(!result.entries.iter().any(|e| e.code == "UR4010"));
}

#[test]
fn nested_dependencies_respect_module_scopes_and_path_boundaries() {
    for row in include_str!("fixtures/nested-paths.txt")
        .lines()
        .filter(|s| !s.starts_with('#'))
    {
        let (expected, body) = row.split_once(' ').unwrap();
        for root in ["vendor/ext", "ext"] {
            let result = migrate(
                project(vec![
                    SourceFile {
                        path: "src/lib.rt".into(),
                        text: Ok(format!("#![dialect(Rust)]\n{body}\n")),
                    },
                    SourceFile {
                        path: format!("{root}/src/lib.rs").into(),
                        text: Ok(String::new()),
                    },
                ]),
                Mode::Strict,
            );
            if root == "vendor/ext" && body.starts_with("use ext::{self, T}") {
                let entry = result.entries.iter().find(|e| e.code == "UR4010").unwrap();
                assert_eq!((entry.line, entry.col), (Some(2), Some(5)));
            }
            assert_eq!(
                result.entries.iter().any(|e| e.code == "UR4010"),
                expected == "+" && root != "ext",
                "{row}\n{}",
                result.report
            );
            assert_eq!(
                result.manifest.contains("crates/ext"),
                expected == "+" && root == "ext",
                "{row}\n{}",
                result.report
            );
        }
    }
}

#[test]
fn reserved_roots_and_qualified_segments_are_never_external() {
    use unrattle::convert::path_root_location;
    for name in ["crate", "self", "super", "Self"] {
        for prefix in ["", "r#"] {
            assert_eq!(
                path_root_location(&format!("{prefix}{name}::T"), name),
                None
            );
        }
    }
    for prefix in ["foo", "(a)", "<T>", "[a]", "$x"] {
        assert_eq!(
            path_root_location(&format!("{prefix}::ext::run()"), "ext"),
            None
        );
    }
}
