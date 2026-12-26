#!/usr/bin/env python3
"""Merge individual release .sha256 files and/or an existing SHA256SUMS.txt into
a deterministically sorted, validated SHA256SUMS.txt covering CLI archives and Android APK."""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import tempfile

LINE_RE = re.compile(r"^([0-9a-f]{64})  ([^\s/\\]+)$")


def parse_sums(text: str, source: str) -> dict[str, str]:
    entries: dict[str, str] = {}
    for lineno, raw in enumerate(text.splitlines(), 1):
        if not raw.strip():
            continue
        m = LINE_RE.match(raw)
        if not m:
            raise SystemExit(f"FAIL: invalid sha256 line at {source}:{lineno}: {raw!r}")
        digest, filename = m.group(1), m.group(2)
        if filename in entries and entries[filename] != digest:
            raise SystemExit(
                f"FAIL: conflicting digests for {filename} in {source}: {entries[filename]} vs {digest}"
            )
        entries[filename] = digest
    return entries


def merge_files(base_paths: list[Path], override_paths: list[Path]) -> dict[str, str]:
    merged: dict[str, str] = {}
    for p in base_paths:
        for name, digest in parse_sums(p.read_text(encoding="utf-8"), str(p)).items():
            if name in merged and merged[name] != digest:
                raise SystemExit(f"FAIL: conflicting base digest for {name}")
            merged[name] = digest
    for p in override_paths:
        for name, digest in parse_sums(p.read_text(encoding="utf-8"), str(p)).items():
            merged[name] = digest
    return dict(sorted(merged.items(), key=lambda kv: kv[0]))


def validate_release_set(entries: dict[str, str], tag: str) -> None:
    expected_cli = {
        f"unrattle-{tag}-x86_64-unknown-linux-gnu.tar.gz",
        f"unrattle-{tag}-aarch64-apple-darwin.tar.gz",
        f"unrattle-{tag}-x86_64-pc-windows-msvc.zip",
    }
    apk_re = re.compile(rf"^unrattle-android-{re.escape(tag)}-vc[0-9]+-release\.apk$")
    missing = sorted(expected_cli - entries.keys())
    if missing:
        raise SystemExit(f"FAIL: SHA256SUMS.txt missing CLI archive(s): {', '.join(missing)}")
    apks = [name for name in entries if apk_re.match(name)]
    if len(apks) != 1:
        raise SystemExit(
            f"FAIL: SHA256SUMS.txt must contain exactly 1 signed APK for {tag}, found {len(apks)}: {apks}"
        )
    if len(entries) != 4:
        raise SystemExit(
            f"FAIL: SHA256SUMS.txt must contain exactly 4 release entries (3 CLI + 1 APK), found {len(entries)}: {sorted(entries)}"
        )


def format_sums(entries: dict[str, str]) -> str:
    return "".join(f"{digest}  {name}\n" for name, digest in sorted(entries.items()))


def self_test() -> None:
    with tempfile.TemporaryDirectory(prefix="unrattle-sums-test-") as tmp_str:
        tmp = Path(tmp_str)
        base = tmp / "SHA256SUMS.txt"
        apk = tmp / "unrattle-android-v0.6.11-vc611-release.apk.sha256"
        base.write_text(
            f"{'1' * 64}  unrattle-v0.6.11-aarch64-apple-darwin.tar.gz\n"
            f"{'2' * 64}  unrattle-v0.6.11-x86_64-pc-windows-msvc.zip\n"
            f"{'3' * 64}  unrattle-v0.6.11-x86_64-unknown-linux-gnu.tar.gz\n",
            encoding="utf-8",
        )
        apk.write_text(
            f"{'4' * 64}  unrattle-android-v0.6.11-vc611-release.apk\n",
            encoding="utf-8",
        )
        merged = merge_files([base], [apk])
        validate_release_set(merged, "v0.6.11")
        out_text = format_sums(merged)
        lines = out_text.splitlines()
        assert len(lines) == 4
        assert lines[0].endswith("  unrattle-android-v0.6.11-vc611-release.apk")
        assert lines[-1].endswith("  unrattle-v0.6.11-x86_64-unknown-linux-gnu.tar.gz")

        # Re-merging with an updated APK digest replaces the APK line idempotently.
        out_path = tmp / "merged.txt"
        out_path.write_text(out_text, encoding="utf-8")
        apk.write_text(f"{'5' * 64}  unrattle-android-v0.6.11-vc611-release.apk\n", encoding="utf-8")
        merged2 = merge_files([out_path], [apk])
        validate_release_set(merged2, "v0.6.11")
        assert merged2["unrattle-android-v0.6.11-vc611-release.apk"] == "5" * 64

        # Reject missing APK when --require-release-set is enabled.
        try:
            validate_release_set(parse_sums(base.read_text(encoding="utf-8"), "base"), "v0.6.11")
            raise AssertionError("expected failure when APK is missing")
        except SystemExit:
            pass
    print("ok - merge-sha256sums.py self-test passed")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, action="append", default=[], help="Existing SHA256SUMS.txt or .sha256 files")
    parser.add_argument("--add", type=Path, action="append", default=[], help="New/override .sha256 files (e.g. APK .sha256)")
    parser.add_argument("--output", type=Path, help="Destination SHA256SUMS.txt path")
    parser.add_argument("--require-release-set", metavar="TAG", help="Validate exact 3 CLI + 1 Android APK entries for TAG")
    parser.add_argument("--self-test", action="store_true", help="Run built-in regression tests")
    args = parser.parse_args()

    if args.self_test:
        self_test()
        return

    if not args.output:
        raise SystemExit("FAIL: --output is required")

    merged = merge_files(args.base, args.add)
    if args.require_release_set:
        validate_release_set(merged, args.require_release_set)
    args.output.write_text(format_sums(merged), encoding="utf-8")
    print(f"ok - wrote {args.output} ({len(merged)} entries)")


if __name__ == "__main__":
    main()
