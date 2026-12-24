#!/usr/bin/env python3
"""Validate .github/workflows/release.yml against unquoted heredoc shell expansion."""

from pathlib import Path
import re
import subprocess
import sys
import tempfile


def extract_publish_run_script(workflow_text: str) -> str:
    lines = workflow_text.splitlines()
    start = None
    for idx, line in enumerate(lines):
        if line.strip() == "run: |" and idx > 0 and "Verify and publish the release" in "\n".join(lines[max(0, idx - 6):idx]):
            start = idx + 1
            break
    if start is None:
        raise SystemExit("FAIL: could not locate publish step run block in release.yml")
    body = []
    indent = None
    for line in lines[start:]:
        if not line.strip():
            body.append("")
            continue
        leading = len(line) - len(line.lstrip(" "))
        if indent is None:
            indent = leading
        if leading < indent:
            break
        body.append(line[indent:])
    return "\n".join(body) + "\n"


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    workflow = root / ".github/workflows/release.yml"
    text = workflow.read_text(encoding="utf-8")

    # 1. Forbid unquoted heredocs anywhere in release.yml (must be <<'TAG' or <<-'TAG').
    for lineno, line in enumerate(text.splitlines(), 1):
        for match in re.finditer(r"<<-?\s*([^\s]+)", line):
            delim = match.group(1)
            if not (delim.startswith("'") and delim.endswith("'") and len(delim) > 2):
                raise SystemExit(
                    f"FAIL: unquoted heredoc delimiter {delim!r} at release.yml:{lineno}; "
                    "use a single-quoted delimiter (e.g. <<'NOTES') to prevent shell command substitution"
                )

    publish_script = extract_publish_run_script(text)

    # 2. Verify bash syntax of the publish script.
    syntax = subprocess.run(["bash", "-n"], input=publish_script, text=True, capture_output=True)
    if syntax.returncode != 0:
        raise SystemExit(f"FAIL: bash -n failed on publish script:\n{syntax.stderr}")

    # 3. Execute the exact release-notes rendering portion in an isolated temp dir with bash
    #    (no gh calls) and verify zero stderr, zero command substitution, and intact backticks.
    marker = 'gh release create "$GITHUB_REF_NAME"'
    idx = publish_script.find(marker)
    if idx == -1:
        raise SystemExit("FAIL: could not find gh release create in publish script")
    notes_start = publish_script.find("cat > release-notes.tmpl <<'NOTES'")
    if notes_start == -1:
        raise SystemExit("FAIL: release.yml must render notes via single-quoted <<'NOTES'")
    render_script = "set -euo pipefail\n" + publish_script[notes_start:idx]

    with tempfile.TemporaryDirectory(prefix="unrattle-release-notes-check-") as tmp:
        env = {
            "PATH": "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin",
            "GITHUB_REPOSITORY": "wnzai/unrattle",
            "GITHUB_REF_NAME": "v0.6.4",
        }
        proc = subprocess.run(
            ["bash", "-c", render_script],
            cwd=tmp,
            env=env,
            text=True,
            capture_output=True,
        )
        if proc.returncode != 0:
            raise SystemExit(f"FAIL: rendering release notes exited {proc.returncode}:\n{proc.stderr}")
        if proc.stderr.strip():
            raise SystemExit(f"FAIL: unexpected stderr while rendering release notes:\n{proc.stderr}")

        rendered = (Path(tmp) / "release-notes.md").read_text(encoding="utf-8")

    # 4. Assert rendered Markdown has intact commands, no escaped backticks, no unreplaced
    #    placeholders, balanced backticks, and no mangled empty-substitution artifacts.
    if re.search(r"__[A-Z0-9_]+__", rendered):
        raise SystemExit("FAIL: unreplaced placeholder left in rendered release-notes.md")
    if "\\`" in rendered:
        raise SystemExit("FAIL: literal backslash-escaped backtick in rendered release-notes.md")
    for bad in ("( / )", "supports , ,", "existing – users", "command not found"):
        if bad in rendered:
            raise SystemExit(f"FAIL: mangled text {bad!r} found in rendered release-notes.md")
    for required in (
        "https://github.com/wnzai/unrattle/blob/v0.6.4/CHANGELOG.md",
        "https://github.com/wnzai/unrattle/blob/v0.6.4/docs/installation.md",
        'git clone --branch "v0.6.4"',
        "cd unrattle",
        "unrattle --version",
    ):
        if required not in rendered:
            raise SystemExit(f"FAIL: expected {required!r} in rendered release-notes.md")
    if rendered.count("`") % 2 != 0:
        raise SystemExit("FAIL: unbalanced backticks in rendered release-notes.md")

    print("ok - release.yml heredoc safety and release-notes rendering verified")


if __name__ == "__main__":
    main()
