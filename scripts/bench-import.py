"""Median process-inclusive audit time for the vendored first_programs corpus."""
from pathlib import Path
from shutil import copytree
from statistics import median
from subprocess import run
from sys import argv
from tempfile import TemporaryDirectory
from time import perf_counter

with TemporaryDirectory() as tmp:
    sources = Path(tmp) / "fixtures"
    for crate in sorted(Path("tests/fixtures/official/first_programs").glob("*/src")):
        copytree(crate, sources / crate.parent.name)
    lines = sum(len(f.read_bytes().splitlines()) for f in sources.rglob("*.rt"))
    samples = []
    exe = Path(argv[1]).resolve()
    for i in range(7):
        start = perf_counter()
        run([exe, sources, "--audit", "--out", Path(tmp) / str(i)], check=True, capture_output=True)
        samples.append((perf_counter() - start) * 1e6 / lines)
    print(f"{lines} lines, {median(samples):.2f} ms/1k, {exe.stat().st_size} bytes")
