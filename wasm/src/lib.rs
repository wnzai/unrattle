//! Browser entry point for the Playground. It calls the same
//! `unrattle::project::migrate` as the CLI; this file only adapts JSON.

use std::fmt::Write as _;
use std::path::PathBuf;
use unrattle::convert::Mode;
use unrattle::project::{
    self, Input, SourceFile, push_entries_json, push_json_quoted, push_migration_readiness_json,
    slash,
};
use wasm_bindgen::prelude::*;

fn mode(name: &str) -> Result<Mode, String> {
    match name {
        "strict" => Ok(Mode::Strict),
        "checked" => Ok(Mode::Checked),
        "audit" => Ok(Mode::Audit),
        other => Err(format!("unknown mode {other:?}")),
    }
}

/// Converts files given as `[path, text, path, text, ...]` and returns JSON:
/// `{write, summary, counts, report, manifest, files: [[path, rust]], entries: [...], output_targets: [...], readiness: {...}}`.
/// `directory` selects crate-directory semantics, as `unrattle convert <dir>`.
pub fn migrate_json(
    files: &[String],
    directory: bool,
    package: &str,
    build_bazel: Option<String>,
    mode_name: &str,
) -> Result<String, String> {
    migrate_json_owned(files.to_vec(), directory, package, build_bazel, mode_name)
}

fn migrate_json_owned(
    files: Vec<String>,
    directory: bool,
    package: &str,
    build_bazel: Option<String>,
    mode_name: &str,
) -> Result<String, String> {
    if files.len() & 1 != 0 {
        return Err("files must be path/text pairs".into());
    }
    let inferred_pkg = if !directory && package.is_empty() {
        files
            .first()
            .and_then(|name| std::path::Path::new(name).file_stem())
            .and_then(|stem| stem.to_str())
            .map(str::to_owned)
    } else {
        Some(package.to_owned())
    };
    let mut source_files = Vec::with_capacity(files.len() / 2);
    let mut iter = files.into_iter();
    while let (Some(path), Some(text)) = (iter.next(), iter.next()) {
        source_files.push(SourceFile {
            path: PathBuf::from(path),
            text: Ok(text),
        });
    }
    let migration = project::migrate(
        Input {
            directory,
            files: source_files,
            build_bazel,
            package: project::package_name(inferred_pkg.as_deref()),
        },
        mode(mode_name)?,
    );
    // Pre-size a single JSON output buffer to avoid intermediate Vec<String>
    // allocations and double copies across WASM linear memory.
    let files_bytes: usize = migration
        .files
        .iter()
        .map(|(_, rust)| rust.len() + 64)
        .sum();
    let extra_bytes: usize = migration
        .extra_files
        .iter()
        .map(|(_, text)| text.len() + 64)
        .sum();
    let cap = 768
        + migration.summary.len()
        + migration.report.len()
        + migration.manifest.len()
        + files_bytes
        + extra_bytes
        + migration.entries.len() * 240;
    let mut out = String::with_capacity(cap);

    let _ = write!(out, "{{\"write\":{},\"summary\":", migration.write);
    push_json_quoted(&mut out, &migration.summary);
    let _ = write!(out, ",\"counts\":{:?},\"report\":", migration.counts);
    push_json_quoted(&mut out, &migration.report);
    out.push_str(",\"manifest\":");
    push_json_quoted(&mut out, &migration.manifest);

    out.push_str(",\"files\":[");
    for (idx, (path, rust)) in migration.files.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('[');
        push_json_quoted(&mut out, &slash(path));
        out.push(',');
        push_json_quoted(&mut out, rust);
        out.push(']');
    }

    out.push_str("],\"extra_files\":[");
    for (idx, (path, text)) in migration.extra_files.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('[');
        push_json_quoted(&mut out, &slash(path));
        out.push(',');
        push_json_quoted(&mut out, text);
        out.push(']');
    }

    out.push_str("],\"entries\":");
    push_entries_json(&mut out, &migration.entries);
    // Keep the CLI diagnostic schema and report identical. The editor uses
    // this parallel array to navigate even when conversion changes line counts.
    out.push_str(",\"output_targets\":[");
    for (idx, entry) in migration.entries.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        if let Some((path, line)) = &entry.output {
            out.push('[');
            push_json_quoted(&mut out, path);
            let _ = write!(out, ",{line}]");
        } else {
            out.push_str("null");
        }
    }
    out.push(']');
    out.push_str(",\"readiness\":");
    push_migration_readiness_json(&mut out, &migration);
    out.push('}');
    Ok(out)
}

#[wasm_bindgen]
pub fn migrate(
    files: Vec<String>,
    directory: bool,
    package: &str,
    build_bazel: Option<String>,
    mode: &str,
) -> Result<String, JsError> {
    migrate_json_owned(files, directory, package, build_bazel, mode)
        .map_err(|error| JsError::new(&error))
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[cfg(test)]
mod tests {
    use super::migrate_json;

    #[test]
    fn wasm_shares_submodule_dialect_and_async_send_diagnostics() {
        let ok = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\nmod helper;\nfn main() {}\n".into(),
                "src/helper.rt".into(),
                "pub fn x() -> u8 { 1 }\n".into(),
            ],
            true,
            "submod",
            Some("deps = [\n \"//library/core\",\n \"//library/std\",\n]".into()),
            "strict",
        )
        .unwrap();
        assert!(ok.contains("\"write\":true"), "{ok}");

        let blocked = migrate_json(
            &[
                "src/main.rs".into(),
                "use std::future::Future;\nuse std::rc::Rc;\nasync fn r(){}\nasync fn f(){\nlet mut x = Rc::new(1);\ndrop(x);\nr().await;\nx = Rc::new(2);\nlet _ = x;\n}\nfn g(_: impl Future<Output=()> + Send){}\nfn main(){g(f());}\n".into(),
            ],
            true,
            "async_send",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            blocked.contains("\"write\":false")
                && blocked.contains("\"line\":7")
                && blocked.contains("mut x"),
            "{blocked}"
        );

        let audit = migrate_json(
            &[
                "src/main.rs".into(),
                "use std::future::Future;\nuse std::rc::Rc;\nasync fn r(){}\nasync fn f(){\nlet mut x = Rc::new(1);\ndrop(x);\nr().await;\nx = Rc::new(2);\nlet _ = x;\n}\nfn g(_: impl Future<Output=()> + Send){}\nfn main(){g(f());}\n".into(),
            ],
            true,
            "async_send",
            None,
            "audit",
        )
        .unwrap();
        assert!(
            audit.contains("\"write\":true")
                && audit.contains("\"label\":\"rejected\"")
                && audit.contains("mut x"),
            "{audit}"
        );
    }

    #[test]
    fn wasm_supports_exit_code_local_path_and_edition_with_rejections() {
        // Numeric `fn main() -> u8` lowered to ExitCode, while `-> i32` is rejected.
        let exit_ok = migrate_json(
            &[
                "main.rt".into(),
                "#![dialect(Rust)]\nfn main() -> u8 { return 3; }\n".into(),
            ],
            false,
            "exit_ok",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            exit_ok.contains("\"write\":true")
                && exit_ok.contains("ExitCode::from")
                && exit_ok.contains("\"label\":\"lowered\""),
            "{exit_ok}"
        );
        let exit_bad = migrate_json(
            &[
                "main.rt".into(),
                "#![dialect(Rust)]\nfn main() -> i32 { 3 }\n".into(),
            ],
            false,
            "exit_bad",
            None,
            "strict",
        )
        .unwrap();
        assert!(exit_bad.contains("\"write\":false"), "{exit_bad}");

        // Local #[path] including non-.rs target passes; escaping path rejects.
        let path_ok = migrate_json(
            &[
                "src/main.rs".into(),
                "#[path = \"./parts/table.in\"]\nmod table;\nfn main() { let _ = table::N; }\n"
                    .into(),
                "src/parts/table.in".into(),
                "pub const N: u8 = 1;\n".into(),
            ],
            true,
            "path_ok",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            path_ok.contains("\"write\":true") && path_ok.contains("\"parts/table.in\""),
            "{path_ok}"
        );
        let path_bad = migrate_json(
            &[
                "src/main.rs".into(),
                "#[path = \"../outside.rs\"]\nmod x;\nfn main() {}\n".into(),
            ],
            true,
            "path_bad",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            path_bad.contains("\"write\":false") && path_bad.contains("escapes"),
            "{path_bad}"
        );

        // crate_edition = "2021" carries over for .rs crates and rejects .rt crates.
        let ed_ok = migrate_json(
            &["src/main.rs".into(), "fn main() {}\n".into()],
            true,
            "ed_ok",
            Some("program_test(\n    name = \"ed\",\n    crate_edition = \"2021\",\n    deps = [\"//library/std\"],\n)\n".into()),
            "strict",
        )
        .unwrap();
        assert!(
            ed_ok.contains("\"write\":true") && ed_ok.contains("edition = \\\"2021\\\""),
            "{ed_ok}"
        );
        let ed_bad = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\nfn main() {}\n".into(),
            ],
            true,
            "ed_bad",
            Some("program_test(\n    name = \"ed\",\n    crate_edition = \"2021\",\n    deps = [\"//library/std\"],\n)\n".into()),
            "strict",
        )
        .unwrap();
        assert!(
            ed_bad.contains("\"write\":false") && ed_bad.contains("applies only to .rs"),
            "{ed_bad}"
        );

        // Self-contained nested library crate converts to extra_files; blocked subcrate rejects.
        let nested_ok = migrate_json(
            &[
                "src/main.rs".into(),
                "fn main() { println!(\"{}\", below::here()); }\n".into(),
                "below/src/lib.rs".into(),
                "pub fn here() -> &'static str { \"below\" }\n".into(),
                "below/BUILD.bazel".into(),
                "rattle_library(name = \"below\", deps = [\"//library/std\"])\n".into(),
            ],
            true,
            "nested_ok",
            Some("program_test(name = \"nested_ok\", deps = [\"//library/std\", \"//tests/below\"])\n".into()),
            "strict",
        )
        .unwrap();
        assert!(
            nested_ok.contains("\"write\":true")
                && nested_ok.contains("crates/below/Cargo.toml")
                && nested_ok.contains("crates/below/src/lib.rs"),
            "{nested_ok}"
        );
        let nested_bad = migrate_json(
            &[
                "src/main.rs".into(),
                "fn main() { below::here(); }\n".into(),
                "below/src/lib.rs".into(),
                "pub fn here() {}\n".into(),
                "below/BUILD.bazel".into(),
                "rattle_library(name = \"below\", debug_assertions = False)\n".into(),
            ],
            true,
            "nested_bad",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            nested_bad.contains("\"write\":false") && nested_bad.contains("below/BUILD.bazel"),
            "{nested_bad}"
        );
    }

    #[test]
    fn wasm_lowers_non_ascii_modules_and_includes_project_issue_entries() {
        let unicode_ok = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\nmod 数学;\nfn main() { let _ = 数学::x(); }\n".into(),
                "src/数学.rt".into(),
                "pub fn x() -> u8 { 1 }\n".into(),
            ],
            true,
            "unicode_ok",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            unicode_ok.contains("\"write\":true")
                && unicode_ok.contains("#[path = \\\"数学.rs\\\"]")
                && unicode_ok.contains("E0754"),
            "{unicode_ok}"
        );

        let no_entry = migrate_json(
            &[
                "a.rt".into(),
                "#![dialect(Rust)]\npub fn a() {}\n".into(),
                "b.rt".into(),
                "#![dialect(Rust)]\npub fn b() {}\n".into(),
            ],
            true,
            "no_entry",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            no_entry.contains("\"write\":false")
                && no_entry.contains("\"file\":\".\"")
                && no_entry.contains("conventional main/lib entry")
                && no_entry.contains("\"ready_to_compile\":false")
                && no_entry.contains("\"convertible_pct\":66")
                && no_entry.contains("\"blocker_items\":1"),
            "{no_entry}"
        );
        assert!(
            unicode_ok.contains("\"ready_to_compile\":true")
                && unicode_ok.contains("\"convertible_pct\":100")
                && unicode_ok.contains("# UnRattle Migration Readiness")
                && unicode_ok.contains("\"col\":1")
                && unicode_ok.contains("\"snippet\":\"#![dialect(Rust)]\"")
                && unicode_ok.contains("\"suggestion\":"),
            "{unicode_ok}"
        );

        let cfg_test_raw = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\nmod r#match;\n#[cfg(test)]\nmod テスト;\nfn main() {}\n".into(),
                "src/match.rt".into(),
                "pub fn x() -> u8 { 1 }\n".into(),
                "src/テスト.rt".into(),
                "#[test]\nfn ok() {}\n".into(),
            ],
            true,
            "match",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            cfg_test_raw.contains("\"write\":true")
                && cfg_test_raw.contains("name = \\\"migrated-rattle\\\"")
                && cfg_test_raw.contains("#[path = \\\"テスト.rs\\\"]")
                && cfg_test_raw.contains("\"suggestion\":"),
            "{cfg_test_raw}"
        );
    }

    #[test]
    fn wasm_guards_deep_nesting_usize_parity_inner_docs_and_nested_async() {
        let deep_blocks = format!(
            "#![dialect(Rust)]\nfn main() {}1;{}\n",
            "{".repeat(350),
            "}".repeat(350)
        );
        let deep_res = migrate_json(
            &["main.rt".into(), deep_blocks],
            false,
            "deep",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            deep_res.contains("\"write\":false") && deep_res.contains("stack-safety limit"),
            "{deep_res}"
        );

        let usize_big = migrate_json(
            &[
                "main.rt".into(),
                "#![dialect(Rust)]\nfn big(n: usize) -> usize requires { n ≡ 5000000000 } { n }\n"
                    .into(),
            ],
            false,
            "usize_big",
            None,
            "checked",
        )
        .unwrap();
        assert!(usize_big.contains("\"write\":false"), "{usize_big}");

        let inner_doc = migrate_json(
            &[
                "main.rt".into(),
                "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires { x ≡ 7 } ensures { result ≡ 7 } {\n    //! inner doc\n    x\n}\nfn main() { assert_eq!(f(7), 7); }\n".into(),
            ],
            false,
            "inner_doc",
            None,
            "checked",
        )
        .unwrap();
        assert!(inner_doc.contains("\"write\":true"), "{inner_doc}");
    }
}
