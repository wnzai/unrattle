#!/usr/bin/env python3
"""Check or synchronize published release package sizes (decimal KB) across
all 8 READMEs, site/index.html, and all 7 translations in site/home.js.

Convention: decimal KB = round(bytes / 1000), matching WASM gzip (225,268 B -> 225 KB).
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

READMES = (
    "README.md",
    "README.zh-CN.md",
    "README.zh-TW.md",
    "README.ja.md",
    "README.ko.md",
    "README.es.md",
    "README.de.md",
    "README.fr.md",
)

# Matches the download footprint row in every README (including French "Ko").
README_ROW_RE = re.compile(
    r"(\*\*\d+\s+(?:KB|Ko)\*\*\s+(?:gzip WASM|WASM gzip)\s+·\s+)"
    r"\*\*(\d+)\s+(KB|Ko)\*\*(\s+(?:macOS[- ]CLI|CLI macOS)\s+·\s+)"
    r"\*\*(\d+)\s+(KB|Ko)\*\*(\s+(?:Linux[- ]CLI|CLI Linux)\s+·\s+)"
    r"\*\*(\d+)\s+(KB|Ko)\*\*(\s+APK)"
)

# Matches cmpOfflineU in site/index.html and site/home.js (all 8 languages).
CMP_OFFLINE_RE = re.compile(
    r"(\d+\s+KB\s+WASM\s+·\s+)(\d+)–(\d+)(\s+KB\s+CLI\s+·\s+)(\d+)(\s+KB\s+APK)"
)

# Matches the Android release APK size link in site/index.html.
INDEX_APK_RE = re.compile(
    r"(Android 8\+ · release APK · )(\d+)( KB ↗)"
)

# Matches the release archive paragraph in site/index.html and all 7 languages in site/home.js.
RELEASE_LINE_RE = re.compile(
    r"(Linux x86_64\s*[（(])(\d+)( KB[）)][^<\n]*?macOS arm64\s*[（(])(\d+)"
    r"( KB[）)][^<\n]*?Windows x86_64\s*[（(])(\d+)( KB[）)])"
)


def bytes_to_kb(size_bytes: int) -> int:
    return (size_bytes + 500) // 1000


def read_sizes_from_dist(dist_dir: Path) -> dict[str, int]:
    found: dict[str, int] = {}
    for path in sorted(dist_dir.iterdir()):
        if not path.is_file() or path.name.endswith(".sha256"):
            continue
        name = path.name
        if name.endswith("-x86_64-unknown-linux-gnu.tar.gz"):
            found["linux"] = bytes_to_kb(path.stat().st_size)
        elif name.endswith("-aarch64-apple-darwin.tar.gz"):
            found["macos"] = bytes_to_kb(path.stat().st_size)
        elif name.endswith("-x86_64-pc-windows-msvc.zip"):
            found["windows"] = bytes_to_kb(path.stat().st_size)
        elif name.endswith("-release.apk"):
            found["apk"] = bytes_to_kb(path.stat().st_size)
    return found


def read_sizes_from_release(tag: str, repo: str | None) -> dict[str, int]:
    cmd = ["gh", "release", "view", tag, "--json", "assets"]
    if repo:
        cmd.extend(["--repo", repo])
    raw = subprocess.check_output(cmd, text=True)
    assets = json.loads(raw)["assets"]
    found: dict[str, int] = {}
    for asset in assets:
        name = asset["name"]
        size = int(asset["size"])
        if name.endswith("-x86_64-unknown-linux-gnu.tar.gz"):
            found["linux"] = bytes_to_kb(size)
        elif name.endswith("-aarch64-apple-darwin.tar.gz"):
            found["macos"] = bytes_to_kb(size)
        elif name.endswith("-x86_64-pc-windows-msvc.zip"):
            found["windows"] = bytes_to_kb(size)
        elif name.endswith("-release.apk"):
            found["apk"] = bytes_to_kb(size)
    return found


def inspect_repo(root: Path) -> tuple[dict[str, int], list[str]]:
    errors: list[str] = []
    observed: list[tuple[str, dict[str, int]]] = []

    for rel in READMES:
        text = (root / rel).read_text(encoding="utf-8")
        matches = list(README_ROW_RE.finditer(text))
        if len(matches) != 1:
            errors.append(f"{rel}: expected 1 download footprint row, found {len(matches)}")
            continue
        m = matches[0]
        observed.append(
            (rel, {"macos": int(m.group(2)), "linux": int(m.group(5)), "apk": int(m.group(8))})
        )

    index_text = (root / "site/index.html").read_text(encoding="utf-8")
    cmp_matches = list(CMP_OFFLINE_RE.finditer(index_text))
    apk_matches = list(INDEX_APK_RE.finditer(index_text))
    rel_matches = list(RELEASE_LINE_RE.finditer(index_text))
    if len(cmp_matches) != 1:
        errors.append(f"site/index.html: expected 1 cmpOfflineU match, found {len(cmp_matches)}")
    else:
        m = cmp_matches[0]
        observed.append(
            ("site/index.html#cmpOfflineU", {"cli_min": int(m.group(2)), "cli_max": int(m.group(3)), "apk": int(m.group(5))})
        )
    if len(apk_matches) != 1:
        errors.append(f"site/index.html: expected 1 Android APK link match, found {len(apk_matches)}")
    else:
        observed.append(("site/index.html#install-apk", {"apk": int(apk_matches[0].group(2))}))
    if len(rel_matches) != 1:
        errors.append(f"site/index.html: expected 1 release archive size line, found {len(rel_matches)}")
    else:
        m = rel_matches[0]
        observed.append(
            ("site/index.html#release", {"linux": int(m.group(2)), "macos": int(m.group(4)), "windows": int(m.group(6))})
        )

    home_text = (root / "site/home.js").read_text(encoding="utf-8")
    home_cmp = list(CMP_OFFLINE_RE.finditer(home_text))
    home_rel = list(RELEASE_LINE_RE.finditer(home_text))
    if len(home_cmp) != 7:
        errors.append(f"site/home.js: expected 7 cmpOfflineU translations, found {len(home_cmp)}")
    for idx, m in enumerate(home_cmp, 1):
        observed.append(
            (f"site/home.js#cmpOfflineU[{idx}]", {"cli_min": int(m.group(2)), "cli_max": int(m.group(3)), "apk": int(m.group(5))})
        )
    if len(home_rel) != 7:
        errors.append(f"site/home.js: expected 7 release translations, found {len(home_rel)}")
    for idx, m in enumerate(home_rel, 1):
        observed.append(
            (f"site/home.js#release[{idx}]", {"linux": int(m.group(2)), "macos": int(m.group(4)), "windows": int(m.group(6))})
        )

    canonical: dict[str, int] = {}
    for _, entry in observed:
        for key in ("linux", "macos", "windows", "apk"):
            if key in entry and key not in canonical:
                canonical[key] = entry[key]

    if len(canonical) == 4:
        cli_min = min(canonical["linux"], canonical["macos"], canonical["windows"])
        cli_max = max(canonical["linux"], canonical["macos"], canonical["windows"])
        expected_map = {**canonical, "cli_min": cli_min, "cli_max": cli_max}
        for loc, entry in observed:
            for key, val in entry.items():
                if val != expected_map[key]:
                    errors.append(f"{loc}: {key}={val} KB does not match canonical {expected_map[key]} KB")
    return canonical, errors


def apply_sizes(root: Path, sizes: dict[str, int]) -> list[str]:
    missing = [k for k in ("linux", "macos", "windows", "apk") if k not in sizes]
    if missing:
        raise SystemExit(f"FAIL: --apply requires all four sizes; missing: {', '.join(missing)}")
    linux = sizes["linux"]
    macos = sizes["macos"]
    windows = sizes["windows"]
    apk = sizes["apk"]
    cli_min = min(linux, macos, windows)
    cli_max = max(linux, macos, windows)
    changed: list[str] = []

    def rewrite(rel: str, transform) -> None:
        path = root / rel
        old = path.read_text(encoding="utf-8")
        new = transform(old)
        if new != old:
            path.write_text(new, encoding="utf-8")
            changed.append(rel)

    for rel in READMES:
        rewrite(
            rel,
            lambda s: README_ROW_RE.sub(
                lambda m: (
                    f"{m.group(1)}**{macos} {m.group(3)}**{m.group(4)}"
                    f"**{linux} {m.group(6)}**{m.group(7)}"
                    f"**{apk} {m.group(9)}**{m.group(10)}"
                ),
                s,
            ),
        )

    def update_index(s: str) -> str:
        s = CMP_OFFLINE_RE.sub(
            lambda m: f"{m.group(1)}{cli_min}–{cli_max}{m.group(4)}{apk}{m.group(6)}",
            s,
        )
        s = INDEX_APK_RE.sub(lambda m: f"{m.group(1)}{apk}{m.group(3)}", s)
        s = RELEASE_LINE_RE.sub(
            lambda m: f"{m.group(1)}{linux}{m.group(3)}{macos}{m.group(5)}{windows}{m.group(7)}",
            s,
        )
        return s

    rewrite("site/index.html", update_index)

    def update_home(s: str) -> str:
        s = CMP_OFFLINE_RE.sub(
            lambda m: f"{m.group(1)}{cli_min}–{cli_max}{m.group(4)}{apk}{m.group(6)}",
            s,
        )
        s = RELEASE_LINE_RE.sub(
            lambda m: f"{m.group(1)}{linux}{m.group(3)}{macos}{m.group(5)}{windows}{m.group(7)}",
            s,
        )
        return s

    rewrite("site/home.js", update_home)
    return changed


def self_test(root: Path) -> None:
    assert bytes_to_kb(811_688) == 812
    assert bytes_to_kb(691_931) == 692
    assert bytes_to_kb(736_299) == 736
    assert bytes_to_kb(403_175) == 403
    with tempfile.TemporaryDirectory(prefix="unrattle-size-test-") as tmp_str:
        tmp = Path(tmp_str)
        (tmp / "site").mkdir()
        for rel in (*READMES, "site/index.html", "site/home.js"):
            shutil.copy2(root / rel, tmp / rel)

        # Apply synthetic sizes and confirm all 10 files (including French Ko) agree.
        apply_sizes(tmp, {"linux": 815, "macos": 695, "windows": 740, "apk": 405})
        canonical, errs = inspect_repo(tmp)
        assert not errs, f"expected zero errors after apply, got: {errs}"
        assert canonical == {"linux": 815, "macos": 695, "windows": 740, "apk": 405}
        assert "**695 Ko** CLI macOS · **815 Ko** CLI Linux · **405 Ko** APK" in (
            tmp / "README.fr.md"
        ).read_text(encoding="utf-8")

        # Introduce drift in README.fr.md and confirm --check detects it.
        fr = tmp / "README.fr.md"
        fr.write_text(fr.read_text(encoding="utf-8").replace("695 Ko", "596 Ko"), encoding="utf-8")
        _, drift_errs = inspect_repo(tmp)
        assert any("README.fr.md" in e for e in drift_errs), f"expected French drift error, got: {drift_errs}"

        # Confirm read_sizes_from_dist rounds exact byte lengths.
        dist = tmp / "dist"
        dist.mkdir()
        (dist / "unrattle-v0.6.11-x86_64-unknown-linux-gnu.tar.gz").write_bytes(b"a" * 811_688)
        (dist / "unrattle-v0.6.11-aarch64-apple-darwin.tar.gz").write_bytes(b"b" * 691_931)
        (dist / "unrattle-v0.6.11-x86_64-pc-windows-msvc.zip").write_bytes(b"c" * 736_299)
        (dist / "unrattle-android-v0.6.11-vc611-release.apk").write_bytes(b"d" * 403_175)
        assert read_sizes_from_dist(dist) == {"linux": 812, "macos": 692, "windows": 736, "apk": 403}

        # A missed post-release update leaves every translation in agreement.
        # Restore the original consistent set, then compare it to the archives.
        apply_sizes(tmp, canonical)
        check = [sys.executable, "-I", __file__, "--root", str(tmp), "--check", "--from-dist", str(dist)]
        stale = subprocess.run(check, capture_output=True, text=True)
        assert stale.returncode == 1, stale
        for platform in ("linux", "macos", "windows", "apk"):
            assert f"documented {platform} size" in stale.stderr, stale.stderr
        apply_sizes(tmp, read_sizes_from_dist(dist))
        subprocess.run(check, check=True, capture_output=True)

        # A missing APK must not turn a four-platform check into a partial one.
        next(dist.glob("*.apk")).unlink()
        incomplete = subprocess.run(check, capture_output=True, text=True)
        assert incomplete.returncode == 1 and "missing: apk" in incomplete.stderr, incomplete
    print("ok - sync-release-sizes.py self-test passed")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--check", action="store_true", help="Verify cross-file consistency (and optional target sizes)")
    parser.add_argument("--apply", action="store_true", help="Rewrite all 8 READMEs, site/index.html, and site/home.js")
    parser.add_argument("--self-test", action="store_true", help="Run built-in regression tests")
    parser.add_argument("--from-dist", type=Path, help="Read release archive sizes from a local dist directory")
    parser.add_argument("--from-release", help="Read release asset sizes via gh release view <tag>")
    parser.add_argument("--repo", help="Optional GitHub repo (owner/name) for --from-release")
    parser.add_argument("--linux-bytes", type=int)
    parser.add_argument("--macos-bytes", type=int)
    parser.add_argument("--windows-bytes", type=int)
    parser.add_argument("--apk-bytes", type=int)
    parser.add_argument("--linux-kb", type=int)
    parser.add_argument("--macos-kb", type=int)
    parser.add_argument("--windows-kb", type=int)
    parser.add_argument("--apk-kb", type=int)
    parser.add_argument("--tolerance", type=int, default=0, help="Allowed KB delta when checking against measured sizes")
    args = parser.parse_args()

    if args.self_test:
        self_test(args.root)
        return

    target: dict[str, int] = {}
    if args.from_dist:
        target.update(read_sizes_from_dist(args.from_dist))
    if args.from_release:
        target.update(read_sizes_from_release(args.from_release, args.repo))
    if args.from_dist or args.from_release:
        missing = sorted({"linux", "macos", "windows", "apk"} - target.keys())
        if missing:
            raise SystemExit(f"FAIL: incomplete release assets; missing: {', '.join(missing)}")
    for key in ("linux", "macos", "windows", "apk"):
        bval = getattr(args, f"{key}_bytes")
        kval = getattr(args, f"{key}_kb")
        if bval is not None:
            target[key] = bytes_to_kb(bval)
        if kval is not None:
            target[key] = kval

    if args.apply:
        changed = apply_sizes(args.root, target)
        canonical, errs = inspect_repo(args.root)
        if errs:
            raise SystemExit("FAIL after --apply:\n  " + "\n  ".join(errs))
        print(
            f"updated {len(changed)} file(s): linux={canonical['linux']} KB, "
            f"macos={canonical['macos']} KB, windows={canonical['windows']} KB, apk={canonical['apk']} KB"
        )
        return

    canonical, errs = inspect_repo(args.root)
    if target:
        for key, actual_kb in sorted(target.items()):
            doc_kb = canonical.get(key)
            if doc_kb is None:
                errs.append(f"missing documented size for {key}")
            elif abs(doc_kb - actual_kb) > args.tolerance:
                errs.append(
                    f"documented {key} size ({doc_kb} KB) differs from measured ({actual_kb} KB; tolerance {args.tolerance} KB)"
                )
    if errs:
        for err in errs:
            print(f"FAIL: {err}", file=sys.stderr)
        raise SystemExit(1)

    print(
        f"ok - package sizes consistent across 8 READMEs, site/index.html, and site/home.js "
        f"(linux={canonical['linux']} KB, macos={canonical['macos']} KB, "
        f"windows={canonical['windows']} KB, apk={canonical['apk']} KB)"
    )


if __name__ == "__main__":
    main()
