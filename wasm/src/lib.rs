//! Browser entry point for the Playground. It calls the same
//! `unrattle::project::migrate` as the CLI; this file only adapts JSON.

use std::path::PathBuf;
use unrattle::convert::Mode;
use unrattle::project::{self, Input, SourceFile, slash};
use wasm_bindgen::prelude::*;

fn mode(name: &str) -> Result<Mode, String> {
    match name {
        "strict" => Ok(Mode::Strict),
        "checked" => Ok(Mode::Checked),
        "audit" => Ok(Mode::Audit),
        other => Err(format!("unknown mode {other:?}")),
    }
}

fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Converts files given as `[path, text, path, text, ...]` and returns JSON:
/// `{write, summary, counts, report, manifest, files: [[path, rust]], entries: [...]}`.
/// `directory` selects crate-directory semantics, as `unrattle convert <dir>`.
pub fn migrate_json(
    files: &[String],
    directory: bool,
    package: &str,
    build_bazel: Option<String>,
    mode_name: &str,
) -> Result<String, String> {
    if files.len() % 2 != 0 {
        return Err("files must be path/text pairs".into());
    }
    let files = files
        .chunks(2)
        .map(|pair| SourceFile {
            path: PathBuf::from(&pair[0]),
            text: Ok(pair[1].clone()),
        })
        .collect();
    let migration = project::migrate(
        Input {
            directory,
            files,
            build_bazel,
            package: project::package_name(Some(package)),
        },
        mode(mode_name)?,
    );
    let generated: Vec<String> = migration
        .files
        .iter()
        .map(|(path, rust)| format!("[{},{}]", quote(&slash(path)), quote(rust)))
        .collect();
    let entries: Vec<String> = migration
        .entries
        .iter()
        .map(|entry| {
            format!(
                "{{\"file\":{},\"line\":{},\"label\":{},\"message\":{}}}",
                quote(&entry.file),
                entry.line.map_or("null".into(), |line| line.to_string()),
                quote(entry.label),
                quote(&entry.message)
            )
        })
        .collect();
    Ok(format!(
        "{{\"write\":{},\"summary\":{},\"counts\":{:?},\"report\":{},\"manifest\":{},\"files\":[{}],\"entries\":[{}]}}",
        migration.write,
        quote(&migration.summary),
        migration.counts,
        quote(&migration.report),
        quote(&migration.manifest),
        generated.join(","),
        entries.join(",")
    ))
}

#[wasm_bindgen]
pub fn migrate(
    files: Vec<String>,
    directory: bool,
    package: &str,
    build_bazel: Option<String>,
    mode: &str,
) -> Result<String, JsError> {
    migrate_json(&files, directory, package, build_bazel, mode)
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
}
