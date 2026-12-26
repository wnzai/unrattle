#!/usr/bin/env python3
"""Validate .github/workflows/release.yml against unquoted heredocs and stale version pins."""

from pathlib import Path
import re
import subprocess
import tempfile

TEST_TAGS = ("v0.6.4", "v0.6.5", "v0.7.0", "v1.2.3")


def extract_publish_run_script(workflow_text: str) -> str:
    lines = workflow_text.splitlines()
    start = None
    for idx, line in enumerate(lines):
        if (
            line.strip() == "run: |"
            and idx > 0
            and "Verify and stage the release" in "\n".join(lines[max(0, idx - 6):idx])
        ):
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


def render_for_tag(render_script: str, tag: str) -> str:
    with tempfile.TemporaryDirectory(prefix="unrattle-release-notes-check-") as tmp:
        env = {
            "PATH": "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin",
            "GITHUB_REPOSITORY": "wnzai/unrattle",
            "GITHUB_REF_NAME": tag,
        }
        proc = subprocess.run(
            ["bash", "-c", render_script],
            cwd=tmp,
            env=env,
            text=True,
            capture_output=True,
        )
        if proc.returncode != 0:
            raise SystemExit(
                f"FAIL: rendering release notes for {tag} exited {proc.returncode}:\n{proc.stderr}"
            )
        if proc.stderr.strip():
            raise SystemExit(
                f"FAIL: unexpected stderr while rendering release notes for {tag}:\n{proc.stderr}"
            )
        return (Path(tmp) / "release-notes.md").read_text(encoding="utf-8")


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

    # 2. Forbid concatenating dynamic __GITHUB_REF_NAME__ with a hardcoded Android vcNNN
    #    or hardcoding a versioned Playground Service Worker cache name in the template.
    if re.search(r"__GITHUB_REF_NAME__-vc\d+", text):
        raise SystemExit(
            "FAIL: release.yml combines __GITHUB_REF_NAME__ with a hardcoded vcNNN versionCode"
        )
    if re.search(r"unrattle-playground-\d+\.\d+\.\d+", text):
        raise SystemExit(
            "FAIL: release.yml hardcodes a versioned Playground Service Worker cache name"
        )

    # 2b. Verify every `"$binary" --help ... grep -Fx '...'` line still exists in src/main.rs.
    main_rs_lines = set((root / "src/main.rs").read_text(encoding="utf-8").splitlines())
    help_checks = re.findall(r'"\$binary"\s+--help[^\n]*grep\s+-Fx\s+\'([^\']+)\'', text)
    if not help_checks:
        raise SystemExit("FAIL: expected at least one --help grep -Fx check in release.yml")
    for expected_line in help_checks:
        if expected_line not in main_rs_lines:
            raise SystemExit(
                f"FAIL: release.yml checks --help line {expected_line!r} which is not in src/main.rs"
            )

    publish_script = extract_publish_run_script(text)

    # 3. Verify bash syntax of the publish script and attach-android-release.sh.
    syntax = subprocess.run(
        ["bash", "-n"], input=publish_script, text=True, capture_output=True
    )
    if syntax.returncode != 0:
        raise SystemExit(f"FAIL: bash -n failed on publish script:\n{syntax.stderr}")
    attach_script = root / "scripts/attach-android-release.sh"
    attach_syntax = subprocess.run(
        ["bash", "-n", str(attach_script)], text=True, capture_output=True
    )
    if attach_syntax.returncode != 0:
        raise SystemExit(
            f"FAIL: bash -n failed on {attach_script.name}:\n{attach_syntax.stderr}"
        )

    marker = 'gh release create "$GITHUB_REF_NAME"'
    idx = publish_script.find(marker)
    if idx == -1:
        raise SystemExit("FAIL: could not find gh release create in publish script")
    if "--draft" not in publish_script[idx:] or "gh release edit" in publish_script:
        raise SystemExit("FAIL: the workflow must leave a draft for offline APK signing")
    notes_start = publish_script.find("cat > release-notes.tmpl <<'NOTES'")
    if notes_start == -1:
        raise SystemExit("FAIL: release.yml must render notes via single-quoted <<'NOTES'")
    render_script = "set -euo pipefail\n" + publish_script[notes_start:idx]

    # 4. Render against current and multiple future tags and verify invariants for every tag.
    for tag in TEST_TAGS:
        rendered = render_for_tag(render_script, tag)

        if re.search(r"__[A-Z0-9_]+__", rendered):
            raise SystemExit(f"FAIL ({tag}): unreplaced placeholder left in release-notes.md")
        if "\\`" in rendered:
            raise SystemExit(f"FAIL ({tag}): literal backslash-escaped backtick in release-notes.md")
        if rendered.count("`") % 2 != 0:
            raise SystemExit(f"FAIL ({tag}): unbalanced backticks in release-notes.md")

        for bad in ("( / )", "supports , ,", "existing – users", "command not found"):
            if bad in rendered:
                raise SystemExit(f"FAIL ({tag}): mangled text {bad!r} found in release-notes.md")

        if re.search(rf"{re.escape(tag)}-vc\d+", rendered):
            raise SystemExit(
                f"FAIL ({tag}): rendered notes bind {tag} to a hardcoded Android versionCode"
            )
        if re.search(r"unrattle-playground-\d+\.\d+\.\d+", rendered):
            raise SystemExit(
                f"FAIL ({tag}): rendered notes contain a hardcoded Service Worker cache name"
            )

        for required in (
            f"https://raw.githubusercontent.com/wnzai/unrattle/{tag}/scripts/install.sh | sh -s -- {tag}",
            f"unrattle-{tag}-x86_64-pc-windows-msvc.zip",
            f"unrattle-android-{tag}-vc*-release.apk",
            f"https://github.com/wnzai/unrattle/blob/{tag}/CHANGELOG.md",
            f"https://github.com/wnzai/unrattle/blob/{tag}/docs/installation.md",
            f'git clone --branch "{tag}"',
            "cd unrattle",
            "unrattle --version",
            "SHA256SUMS.txt covers all three CLI archives and the official signed Android release APK.",
            # Historical boundary preserved across future tags:
            "`v0.1.0`–`v0.6.3`",
            "pre-`v0.6.4`",
            # Safe PWA upgrade guidance preserved:
            "export or save any open edits",
            "close **all** old Playground tabs",
            f"footer version shows `{tag}`",
        ):
            if required not in rendered:
                raise SystemExit(
                    f"FAIL ({tag}): expected {required!r} in rendered release-notes.md"
                )

    print(
        f"ok - release.yml heredoc safety and multi-tag rendering verified ({', '.join(TEST_TAGS)})"
    )


if __name__ == "__main__":
    main()
