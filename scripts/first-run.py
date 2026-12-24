"""Exercise the installed CLI in a temporary directory. No account required."""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


binary = shutil.which(sys.argv[1] if len(sys.argv) > 1 else "unrattle")
if not binary:
    sys.exit("Install unrattle or pass the executable path.")
binary = str(Path(binary).resolve())
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    env = dict(os.environ, CI="1", UNRATTLE_OFFLINE="1")

    def run(*args):
        subprocess.run([binary, *args], cwd=root, env=env, check=True, timeout=90)

    run("--version")
    run("new", "hello")
    source = root / "hello" / "src" / "main.rt"
    original = source.read_bytes()
    run("hello", "--out", "converted")
    for name in ("Cargo.toml", "src/main.rs", "MIGRATION.md"):
        if not (root / "converted" / name).stat().st_size:
            sys.exit(f"Missing output: {name}")
    if source.read_bytes() != original:
        sys.exit("Input changed")
    print("Conversion passed. The original source is unchanged.", flush=True)
    if not shutil.which("cargo") or subprocess.run(
        ["cargo", "--version"], cwd=root, env=env, timeout=20
    ).returncode != 0:
        sys.exit("Build not tested. Configure Rust 1.88+ with Cargo (https://rustup.rs), "
                 "then rerun this test. Conversion alone needs no Rust installation.")
    result = subprocess.check_output(["cargo", "run", "--offline", "--quiet"],
                                     cwd=root / "converted", env=env, timeout=90)
    if b"total area 19" not in result:
        sys.exit("Unexpected output")
    print("PASS - source preserved and generated Cargo project printed total area 19")
