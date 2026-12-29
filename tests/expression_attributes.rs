use std::io::Write;
use std::process::{Command, Stdio};
use unrattle::convert::{Mode, convert};

#[test]
fn block_positions_follow_rustc_expression_gate() {
    // "try" has its own feature gate. Only attribute-specific E0658 counts.
    for body in [
        "let x = @;",
        "let x = { let _ = @; };",
        "let _ = async { let _ = @; };",
        "let _ = || { let _ = @; };",
        "let _ = || -> () @;",
        "let _ = (|| -> () @)();",
        "let _ = (async move @,);",
        "let _ = (unsafe @,);",
        "let _ = (const @,);",
        "let _ = match 1 { _ => @ };",
        "let _ = for _ in 0..1 @;",
        "let _ = loop @;",
        "let _ = match 0 { _ => 1 }; drop(@);",
        "let _ = { fn ok() @ };",
        "let _ = { mod ok @ };",
        "let _ = async move { fn ok() @ };",
        "struct Foo<const N: usize>; fn f() -> Foo<{1}> { let _ = @; Foo }",
        "const X: () = @;",
        "static X: () = @;",
        "let _ = [@; 1];",
        "let _ = 0..@;",
        "let _ = @ as ();",
        "let _ = while false @;",
        "let _ = (@);",
        "let _ = || @;",
        "let _ = async @;",
        "let _ = async move @;",
        "let _ = unsafe @;",
        "let _ = const @;",
        "let _ = try @;",
        "if true @",
        "if false {} else @",
        "while false @",
        "for _ in 0..1 @",
        "loop @",
        "match 1 { _ => @ }",
        "match 1 @;",
        "drop(@);",
        "let _ = [@];",
        "let _ = (@,);",
        "let _ = &@;",
        "return @;",
        "mod m @",
        "fn nested<T>() where T: Copy @",
        "struct S; impl S @",
        "trait T @",
        "unsafe extern \"C\" @",
        "fn nested<T>() where T: Copy { let _ = @; }",
        "macro_rules! tokens_with_closure { () => { || @ } }",
        "macro_rules! tokens { () => { @ } }",
        "macro_rules! opaque { ($($t:tt)*) => {} } opaque!(let _ = @);",
    ] {
        let src = format!(
            "fn main() {{ {} }}",
            body.replace(
                '@',
                if body == "match 1 @;" {
                    "{\n  # /* gap */ ![allow(unused)] _ => () }"
                } else {
                    "{\n  # /* gap */ ![allow(unused)]\n}"
                }
            )
        );
        compare(&src, body, None);
    }
}

#[test]
fn expression_operands_match_rustc() {
    for line in include_str!("expression_positions.txt").lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (kind, body) = line.split_once(' ').unwrap();
        let src = format!(
            "fn main() {{ {} }}",
            body.replace('@', "{\n  # /* gap */ ![allow(unused)] ")
        );
        compare(&src, body, Some(kind == "G"));
    }
}

fn compare(src: &str, body: &str, expected: Option<bool>) {
    let mut child = Command::new("rustc")
        .args([
            "--edition=2024",
            "--emit=metadata",
            "--error-format=json",
            "-o",
            "-",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(src.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let gate = stderr
        .lines()
        .find(|line| line.contains("E0658") && line.contains("attributes on expressions"));
    let gated = gate.is_some();
    if let Some(diagnostic) = gate {
        assert!(
            diagnostic.contains(r#""line_start":2,"line_end":2,"column_start":3,"#),
            "{body}: {diagnostic}"
        );
    }
    assert!(
        output.status.success()
            || gated
            || stderr.contains("inner attribute is not permitted")
            || stderr.contains("try_blocks"),
        "{body}: {stderr}"
    );
    if let Some(expected) = expected {
        assert!(output.status.success() || gated, "{body}: {stderr}");
        assert_eq!(gated, expected, "{body}: {stderr}");
    }
    let result = convert(src, false, true, Mode::Strict);
    if stderr.contains("inner attribute is not permitted") {
        assert!(result.findings.iter().any(|f| f.code == "UR3208"), "{body}");
    }
    let positions: Vec<_> = result
        .findings
        .iter()
        .filter(|f| f.code == "UR5102")
        .map(|f| (f.line, f.col))
        .collect();
    assert_eq!(
        positions,
        if gated { vec![(2, Some(3))] } else { vec![] },
        "{body}"
    );
}
