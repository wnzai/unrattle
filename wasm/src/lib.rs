//! Browser entry point for the Playground. It calls the same
//! `unrattle::project::migrate` as the CLI; this file only adapts JSON.

use std::fmt::Write as _;
use std::path::PathBuf;
use unrattle::convert::Mode;
use unrattle::project::{
    self, Input, SourceFile, push_entries_json, push_json_quoted, push_migration_readiness_json,
    slash_cow,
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
        .map(|(_, rust)| rust.len() + rust.len() / 8 + 64)
        .sum();
    let extra_bytes: usize = migration
        .extra_files
        .iter()
        .map(|(_, text)| text.len() + text.len() / 8 + 64)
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
    let [c0, c1, c2, c3] = migration.counts;
    let _ = write!(out, ",\"counts\":[{c0}, {c1}, {c2}, {c3}],\"report\":");
    push_json_quoted(&mut out, &migration.report);
    out.push_str(",\"manifest\":");
    push_json_quoted(&mut out, &migration.manifest);

    out.push_str(",\"files\":[");
    for (idx, (path, rust)) in migration.files.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('[');
        push_json_quoted(&mut out, &slash_cow(path));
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
        push_json_quoted(&mut out, &slash_cow(path));
        out.push(',');
        push_json_quoted(&mut out, text);
        out.push(']');
    }

    out.push_str("],\"ignored_files\":[");
    for (idx, item) in migration.ignored_files.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"path\":");
        push_json_quoted(&mut out, &item.path);
        out.push_str(",\"reason\":");
        push_json_quoted(&mut out, &item.reason);
        out.push('}');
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
    fn strict_contract_diagnostics_name_each_clause_once() {
        let result = migrate_json(
            &[
                "contracts.rt".into(),
                include_str!("../../tests/fixtures/contracts.rt").into(),
            ],
            false,
            "contracts",
            None,
            "strict",
        )
        .unwrap();
        for clause in ["requires", "ensures"] {
            assert!(result.contains(&format!("{clause} clause needs migration because")));
        }
        assert!(!result.contains("requires requires migration"));
    }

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

    #[test]
    fn wasm_guards_alternating_chains_flat_rust_shebang_outer_docs_async_and_pipes() {
        for (label, src) in [
            (
                "and_mut_500",
                format!(
                    "#![dialect(Rust)]\nfn f(mut x: i32) {{ let _ = {}x; }}\n",
                    "&mut ".repeat(500)
                ),
            ),
            (
                "fn_arrow_500",
                format!(
                    "#![dialect(Rust)]\ntype T = {}();\n",
                    "fn() -> ".repeat(500)
                ),
            ),
            (
                "closure_500",
                format!(
                    "#![dialect(Rust)]\nfn f() {{ let _ = {}1; }}\n",
                    "|| ".repeat(500)
                ),
            ),
            (
                "assign_500",
                format!(
                    "#![dialect(Rust)]\nfn f(mut a: i32) {{ {}1; }}\n",
                    "a = ".repeat(500)
                ),
            ),
        ] {
            let res = migrate_json(&["main.rt".into(), src], false, label, None, "strict").unwrap();
            assert!(
                res.contains("\"write\":false") && res.contains("stack-safety limit"),
                "{label}: {res}"
            );
        }

        let flat_closures = format!(
            "#![dialect(Rust)]\nfn main() {{ let _: [fn(i32) -> bool; 130] = [{}]; }}\n",
            vec!["|x: i32| x < 0"; 130].join(", ")
        );
        let flat_res = migrate_json(
            &["main.rt".into(), flat_closures],
            false,
            "flat_closures",
            None,
            "strict",
        )
        .unwrap();
        assert!(flat_res.contains("\"write\":true"), "{flat_res}");

        let utf8_shebang = migrate_json(
            &[
                "src/main.rt".into(),
                "#!/usr/bin/env 编程工具\n#![dialect(Rust)]\nmod 数学;\nfn main() { let _ = 数学::v(); }\n".into(),
                "src/数学.rt".into(),
                "pub fn v() -> u8 { 1 }\n".into(),
            ],
            true,
            "shebang_utf8",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            utf8_shebang.contains("\"write\":true")
                && utf8_shebang.contains("#[path = \\\"数学.rs\\\"]\\nmod 数学;"),
            "{utf8_shebang}"
        );

        let outer_doc = migrate_json(
            &[
                "main.rt".into(),
                "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires { x ≡ 7 } {\n    //! inner\n    /// outer\n    fn helper(v: u8) -> u8 { v }\n    helper(x)\n}\n".into(),
            ],
            false,
            "outer_doc",
            None,
            "checked",
        )
        .unwrap();
        let assert_pos = outer_doc.find("UnRattle requires failed").unwrap();
        let doc_pos = outer_doc.find("/// outer").unwrap();
        assert!(
            outer_doc.contains("\"write\":true") && assert_pos < doc_pos,
            "{outer_doc}"
        );

        let expr_async = migrate_json(
            &[
                "src/main.rs".into(),
                "use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn hold<F>(_: F) {}\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    hold(async || ready().await);\n    x = Rc::new(2u8);\n    let _ = x;\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n".into(),
            ],
            true,
            "expr_async",
            None,
            "strict",
        )
        .unwrap();
        assert!(expr_async.contains("\"write\":true"), "{expr_async}");

        let let_await = migrate_json(
            &[
                "src/main.rs".into(),
                "use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() -> u8 { 1 }\nasync fn outer() {\n    let mut x = Rc::new(1u8);\n    drop(x);\n    let _v = ready().await;\n    x = Rc::new(2u8);\n    let _ = x;\n}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() { need_send(outer()); }\n".into(),
            ],
            true,
            "let_await",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            let_await.contains("\"write\":false") && let_await.contains("\"line\":7"),
            "{let_await}"
        );

        let pipe_chain = format!(
            "#![dialect(Rust)]\nfn main() {{ let always = 1u32; let _ = {}always; }}\n",
            "1 | ".repeat(2000)
        );
        let pipe_res = migrate_json(
            &["main.rt".into(), pipe_chain],
            false,
            "pipe_chain",
            None,
            "strict",
        )
        .unwrap();
        assert!(pipe_res.contains("\"write\":true"), "{pipe_res}");

        let else_if_5k = format!(
            "#![dialect(Rust)]\nfn main() {{ if true {{}}{} }}\n",
            " else if true {}".repeat(5000)
        );
        let else_if_res = migrate_json(
            &["main.rt".into(), else_if_5k],
            false,
            "else_if_5k",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            else_if_res.contains("\"write\":false") && else_if_res.contains("stack-safety limit"),
            "{else_if_res}"
        );

        for (label, src) in [
            (
                "match_range_or_150",
                format!(
                    "#![dialect(Rust)]\nfn f(x: u32) -> u8 {{ match x {{ {} => 1, _ => 0 }} }}\n",
                    (0..150)
                        .map(|i| format!("{}..={}", i * 2, i * 2 + 1))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ),
            ),
            (
                "if_let_chain_140",
                format!(
                    "#![dialect(Rust)]\nfn f(x: Option<u8>) -> bool {{ if {} {{ v == 1 }} else {{ false }} }}\n",
                    vec!["let Some(v) = x"; 140].join(" && ")
                ),
            ),
            (
                "qself_const_lt_130",
                format!(
                    "#![dialect(Rust)]\ntrait Val {{ const N: u32 = 1; }}\nimpl Val for u32 {{}}\nfn f() -> [bool; 130] {{ [{}] }}\n",
                    (0..130)
                        .map(|i| format!("<u32 as Val>::N < {i}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
        ] {
            let res = migrate_json(&["main.rt".into(), src], false, label, None, "strict").unwrap();
            assert!(res.contains("\"write\":true"), "{label}: {res}");
        }
    }

    #[test]
    fn wasm_emits_severity_per_file_readiness_and_deterministic_order() {
        let items = [
            ("specs/spec.antt", "theorem t : True\n"),
            ("src/clean.rs", "pub fn val() -> u8 { 7 }\n"),
            (
                "src/bad.rt",
                "#[total]\npub fn run() { let _ = unsafe { 1u8 }; }\n",
            ),
            (
                "src/main.rt",
                "#![dialect(Rust)]\nmod clean;\nmod bad;\nfn main() { let _ = clean::val(); bad::run(); }\n",
            ),
        ];
        let pairs_fwd: Vec<String> = items
            .iter()
            .flat_map(|&(p, t)| [p.to_owned(), t.to_owned()])
            .collect();
        let pairs_rev: Vec<String> = items
            .iter()
            .rev()
            .flat_map(|&(p, t)| [p.to_owned(), t.to_owned()])
            .collect();
        let bazel = Some("program_test(name = \"multi\", debug_assertions = False)\n".to_owned());
        let fwd = migrate_json(&pairs_fwd, true, "multi", bazel.clone(), "audit").unwrap();
        let rev = migrate_json(&pairs_rev, true, "multi", bazel, "audit").unwrap();
        assert_eq!(
            fwd, rev,
            "WASM JSON must be byte-identical regardless of input file order"
        );
        assert!(
            fwd.contains("\"severity\":\"blocker\"")
                && fwd.contains("\"severity\":\"review\"")
                && fwd.contains("\"compatible_files\":1")
                && fwd.contains("\"review_files\":1")
                && fwd.contains("{\"file\":\"src/clean.rs\",\"status\":\"compatible\",\"blockers\":0,\"reviews\":0}")
                && fwd.contains("\"file\":\"BUILD.bazel\",\"line\":1,\"col\":30"),
            "{fwd}"
        );

        // M1 + M3 + L1 regression in WASM: non-source BUILD.bazel with quoted `#` & attribute text
        // must not inflate source file counts, and backtick snippets stay CommonMark-escaped.
        let bazel_edge = migrate_json(
            &[
                "src/main.rs".into(),
                "fn main() { below::here(); }\n".into(),
                "below/src/lib.rs".into(),
                "pub fn here() {}\n".into(),
                "below/BUILD.bazel".into(),
                "rattle_library(name = \"foo#bar\", debug_assertions = False)\n".into(),
            ],
            true,
            "bazel_edge",
            Some("program_test(name = \"debug_assertions = False\", crate_edition = \"2021\", deps = [\"//library/std\"])\n".into()),
            "audit",
        )
        .unwrap();
        assert!(
            bazel_edge.contains("\"total_source_files\":1")
                && bazel_edge.contains("\"convertible_files\":1")
                && bazel_edge.contains("\"compatible_files\":1")
                && bazel_edge.contains("\"review_files\":0")
                && bazel_edge.contains("\"file\":\"below/BUILD.bazel\",\"line\":1,\"col\":34")
                && !bazel_edge.contains("\"file\":\"below/src/lib.rs\",\"status\":\"compatible\""),
            "{bazel_edge}"
        );
    }

    #[test]
    fn wasm_readiness_markdown_escapes_backticks_in_path_attribute_suggestions() {
        let out = migrate_json(
            &[
                "src/main.rs".into(),
                "#[path = \"missing`mod.rs\"]\nmod a;\n#[path = \"`triple```edge.rs`\"]\nmod b;\nfn main() {}\n".into(),
            ],
            true,
            "path_bt",
            None,
            "audit",
        )
        .unwrap();
        assert!(
            out.contains(
                "  - Fix: Place ``missing`mod.rs`` under the crate source root or update ``#[path = \\\"missing`mod.rs\\\"]`` to point to an existing local module."
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "  - Fix: Place ```` `triple```edge.rs` ```` under the crate source root or update ````#[path = \\\"`triple```edge.rs`\\\"]```` to point to an existing local module."
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "- `src/main.rs:1:1` — ``#[path = \\\"missing`mod.rs\\\"]`` target ``missing`mod.rs`` was not found"
            ),
            "{out}"
        );
        assert!(
            !out.contains("Place `missing`mod.rs`"),
            "unescaped backtick span leaked into WASM readiness markdown: {out}"
        );
    }

    #[test]
    fn wasm_handles_raw_lifetimes_c_strings_as_ops_async_closures_and_multiline_bazel() {
        let adv = migrate_json(
            &[
                "src/main.rt".into(),
                concat!(
                    "#![dialect(Rust)]\n",
                    "fn keep<'r#unsafe, 'r#ghost>(a: &'r#unsafe str, b: &'r#ghost str) -> usize { a.len() + b.len() }\n",
                    "fn chk(x: u8) -> u8 requires { x ≡ 7 } {\n",
                    "    #![doc = cr#\"a\" [ b\"#]\n",
                    "    x\n",
                    "}\n",
                    "#[cfg(unix)]\n",
                    "fn main() -> u8 {\n",
                    "    let _ = (c\"unsafe ghost\", cr#\"&pin mut\"#, ['{', '}', '\\'']);\n",
                    "    let _ = keep(\"a\", \"b\") + usize::from(chk(7));\n",
                    "    0\n",
                    "}\n",
                    "#[cfg(not(unix))]\n",
                    "fn main() -> u8 { 0 }\n",
                )
                .into(),
            ],
            true,
            "adv_wasm",
            Some(
                "program_test(\n    name = \"adv_wasm\",\n    deps = [\n        \"//library/std\", # std\n    ])\nerrors_test(name = \"neg\", deps = [\":bad\"], debug_assertions = False)\n"
                    .into(),
            ),
            "checked",
        )
        .unwrap();
        assert!(
            adv.contains("\"write\":true")
                && adv.matches("ExitCode::from").count() == 2
                && adv.contains("UnRattle requires failed"),
            "{adv}"
        );

        // Rust 2024 async closure Send check rejects identically in WASM.
        let ac_bad = migrate_json(
            &[
                "src/main.rs".into(),
                "use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() {\n    let f = async || {\n        let mut x = Rc::new(1u8);\n        drop(x);\n        ready().await;\n        x = Rc::new(2u8);\n        let _ = x;\n    };\n    need_send(f());\n}\n"
                    .into(),
            ],
            true,
            "ac_bad",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            ac_bad.contains("\"write\":false") && ac_bad.contains("\"line\":9"),
            "{ac_bad}"
        );

        // Worker B regressions in WASM: 9-level cfg_attr escape, 2000x @ chain, flat as<T> ops,
        // trailing attribute and list concatenation on BUILD.bazel `deps`, and expression-bodied async closure.
        let deep_cfg = format!(
            "#[{}path = \"../../outside.rs\"{}]\nmod escaped {{}}\n",
            "cfg_attr(all(), ".repeat(9),
            ")".repeat(9)
        );
        let deep_cfg_res = migrate_json(
            &["src/main.rs".into(), deep_cfg],
            true,
            "deep_cfg",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            deep_cfg_res.contains("\"write\":false")
                && deep_cfg_res.contains(
                    "Conditional #[cfg_attr(..., path = ...)] requires a string literal path."
                ),
            "{deep_cfg_res}"
        );

        let bazel_concat = migrate_json(
            &["src/lib.rs".into(), "pub fn ok() {}\n".into()],
            true,
            "bazel_concat",
            Some("rattle_library(\n    name = \"c\",\n    deps = [\n        \"//library/std\",\n    ] + [\":external_dep\"],\n)\n".into()),
            "strict",
        )
        .unwrap();
        assert!(
            bazel_concat.contains("\"write\":false")
                && bazel_concat.contains("Bazel deps require manual"),
            "{bazel_concat}"
        );

        let at_2k = format!(
            "#![dialect(Rust)]\nfn main() {{ let {}b = 1; let _ = b; }}\n",
            "a @ ".repeat(2000)
        );
        let at_2k_res =
            migrate_json(&["main.rt".into(), at_2k], false, "at_2k", None, "strict").unwrap();
        assert!(
            at_2k_res.contains("\"write\":false") && at_2k_res.contains("stack-safety limit"),
            "{at_2k_res}"
        );

        let expr_ac = migrate_json(
            &[
                "src/main.rs".into(),
                "use std::future::Future;\nuse std::rc::Rc;\nasync fn ready() {}\nfn need_send(_: impl Future<Output = ()> + Send) {}\nfn main() {\n    let f = async || if true {\n        let mut x = Rc::new(1u8);\n        drop(x);\n        ready().await;\n        x = Rc::new(2u8);\n        let _ = x;\n    };\n    need_send(f());\n}\n"
                    .into(),
            ],
            true,
            "expr_ac",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            expr_ac.contains("\"write\":false") && expr_ac.contains("\"line\":9"),
            "{expr_ac}"
        );

        let bazel_trail = migrate_json(
            &["src/lib.rs".into(), "pub fn ok() {}\n".into()],
            true,
            "bazel_trail",
            Some("rattle_library(\n    name = \"f2\",\n    deps = [\n        \"//library/std\",\n    ], debug_assertions = False,\n)\n".into()),
            "audit",
        )
        .unwrap();
        assert!(
            bazel_trail.contains("\"file\":\"BUILD.bazel\",\"line\":5,\"col\":8")
                && bazel_trail.contains("debug_assertions")
                && !bazel_trail.contains("Bazel deps require manual"),
            "{bazel_trail}"
        );

        let case_collision = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\nfn main() {}\n".into(),
                "src/Main.rt".into(),
                "#![dialect(Rust)]\npub fn other() {}\n".into(),
            ],
            true,
            "case_collision",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            case_collision.contains("\"write\":false")
                && case_collision.contains("case-colliding sources")
                && case_collision.contains("Rename or remove"),
            "{case_collision}"
        );

        let digit_sep = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\nfn exact(r#match: u32) -> u32\n    requires { r#match ≡ 1_000 }\n    ensures { result ≡ 1_000 }\n{ r#match }\nfn main() -> u8 { assert_eq!(exact(1_000), 1000); 0 }\n".into(),
            ],
            true,
            "digit_sep",
            None,
            "checked",
        )
        .unwrap();
        assert!(
            digit_sep.contains("\"write\":true")
                && digit_sep.contains("== 1000u128")
                && digit_sep.contains("ExitCode::from"),
            "{digit_sep}"
        );

        // Attributed `use` / `extern crate` items must still be visited for `main` references
        // and `dyn AsyncT` trait objects inside attribute expressions.
        for item in ["use core::fmt;", "extern crate core;"] {
            let main_ref = migrate_json(
                &[
                    "src/main.rt".into(),
                    format!("#![dialect(Rust)]\n#[doc = main]\n{item}\nfn main() -> u8 {{ 0 }}\n"),
                ],
                true,
                "attr_main_ref",
                None,
                "strict",
            )
            .unwrap();
            assert!(
                main_ref.contains("\"write\":false")
                    && main_ref.contains("numeric main exit status"),
                "{item}: {main_ref}"
            );

            let dyn_async = migrate_json(
                &[
                    "src/main.rt".into(),
                    format!(
                        "#![dialect(Rust)]\ntrait AsyncT {{ async fn go(&self); }}\n#[doc = |x: &dyn AsyncT| x]\n{item}\nfn main() {{}}\n"
                    ),
                ],
                true,
                "attr_dyn_async",
                None,
                "strict",
            )
            .unwrap();
            assert!(
                dyn_async.contains("\"write\":false")
                    && dyn_async.contains("dyn AsyncT is not dyn-compatible"),
                "{item}: {dyn_async}"
            );
        }

        // Leading FF (`\x0c`) / VT (`\x0b`) whitespace preserves exact `output_targets` line mapping.
        for ws in ['\x0c', '\x0b'] {
            let ws_checked = migrate_json(
                &[
                    "src/main.rt".into(),
                    format!(
                        "#![dialect(Rust)]\nfn f(x: u8) -> u8 requires {{ x ≡ 7 }} {{\n    //! inner\n{ws}#[allow(dead_code)]\n    fn h() {{}}\n    x\n}}\nfn main() {{ let _ = f(7); }}\n"
                    ),
                ],
                true,
                "ws_targets",
                None,
                "checked",
            )
            .unwrap();
            assert!(
                ws_checked.contains("\"write\":true") && ws_checked.contains("[\"main.rs\",6]"),
                "{ws:?}: {ws_checked}"
            );
        }
    }

    #[test]
    fn wasm_emits_rule_codes_categories_degraded_contracts_and_bare_unsafe_attr_guards() {
        let checked = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\n#[inline]\nfn exact(x: u8) -> u8\n    requires { x ≡ 7 }\n    ensures { result ≡ 7 }\n{ x }\nfn main() -> u8 { u8::from(exact(7) != 7) }\n".into(),
            ],
            true,
            "checked_codes",
            None,
            "checked",
        )
        .unwrap();
        assert!(
            checked.contains("\"write\":true")
                && checked.contains("\"degraded_items\":2")
                && checked.contains("\"code\":\"UR2102\"")
                && checked.contains("\"category\":\"contract\"")
                && checked.contains("\"code\":\"UR3204\"")
                && checked.contains("\"categories\":[")
                && checked.contains(
                    "## Degraded proof/contract checks (runtime-only — formal proofs NOT preserved)"
                ),
            "{checked}"
        );

        let bare_unsafe = migrate_json(
            &[
                "src/main.rt".into(),
                "#![dialect(Rust)]\n#[no_mangle]\npub fn entry() {}\n".into(),
            ],
            true,
            "bare_unsafe",
            None,
            "audit",
        )
        .unwrap();
        assert!(
            bare_unsafe.contains("\"code\":\"UR3002\"")
                && bare_unsafe.contains("\"category\":\"unsafe\"")
                && bare_unsafe.contains("#[unsafe(...)]"),
            "{bare_unsafe}"
        );

        let dup_mod = migrate_json(
            &[
                "src/main.rs".into(),
                "mod a;\nmod b;\nfn main() { let _ = a::s::X + b::s::X; }\n".into(),
                "src/a.rs".into(),
                "#[path = \"s.rs\"]\npub mod s;\n".into(),
                "src/b.rs".into(),
                "#[path = \"s.rs\"]\npub mod s;\n".into(),
                "src/s.rs".into(),
                "pub const X: u8 = 1;\n".into(),
            ],
            true,
            "dup_mod",
            None,
            "strict",
        )
        .unwrap();
        assert!(
            dup_mod.contains("\"write\":true")
                && dup_mod.contains("\"code\":\"UR4011\"")
                && dup_mod.contains("clippy::duplicate_mod"),
            "{dup_mod}"
        );
    }
}

#[cfg(test)]
mod fixture_parity {
    use super::*;

    #[test]
    fn checked_binding_preserves_core_files_and_diagnostics() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures");
        for (dir, paths) in [
            ("samples/structs_traits", &["src/main.rt"][..]),
            (
                "official/first_programs/word_frequency",
                &["src/main.rt"][..],
            ),
            (
                "samples/modules",
                &[
                    "src/main.rt",
                    "src/report.rt",
                    "src/geometry/mod.rt",
                    "src/geometry/shapes.rs",
                ][..],
            ),
            ("", &["contracts.rt"][..]),
        ] {
            let mut pairs = Vec::new();
            let files = paths
                .iter()
                .map(|path| {
                    let text = std::fs::read_to_string(root.join(dir).join(path)).unwrap();
                    pairs.extend([path.to_string(), text.clone()]);
                    SourceFile {
                        path: PathBuf::from(path),
                        text: Ok(text),
                    }
                })
                .collect();
            let directory = !dir.is_empty();
            let migration = project::migrate(
                Input {
                    directory,
                    files,
                    build_bazel: None,
                    package: "fixture".into(),
                },
                Mode::Checked,
            );
            assert!(migration.write, "{}", migration.report);
            let json = migrate_json(&pairs, directory, "fixture", None, "checked").unwrap();
            let mut expected = String::from("\"manifest\":");
            push_json_quoted(&mut expected, &migration.manifest);
            expected.push_str(",\"files\":[");
            for (i, (path, rust)) in migration.files.iter().enumerate() {
                if i > 0 {
                    expected.push(',');
                }
                expected.push('[');
                push_json_quoted(&mut expected, &slash_cow(path));
                expected.push(',');
                push_json_quoted(&mut expected, rust);
                expected.push(']');
            }
            expected.push_str("],");
            assert!(json.contains(&expected), "{dir}");
            let mut entries = String::from("\"entries\":");
            push_entries_json(&mut entries, &migration.entries);
            assert!(json.contains(&entries), "{dir}");
            let mut readiness = String::from("\"readiness\":");
            push_migration_readiness_json(&mut readiness, &migration);
            assert!(json.contains(&readiness), "{dir}");
        }
    }
}
