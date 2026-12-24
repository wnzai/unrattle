"""Stamp the staged Playground worker with the revision of its complete offline shell."""
import hashlib
import json
import pathlib
import re
import sys


def stamp(playground):
    worker = playground / "sw.js"
    source = worker.read_text(encoding="utf-8")
    shell = re.search(r"const shell = (\[.*?\]);", source, re.DOTALL)
    paths = json.loads(shell[1])
    if not paths:
        raise ValueError("Empty Service Worker shell")

    # Include worker logic but ignore the previous stamp so rebuilds are reproducible.
    revision = re.compile(r"const cacheName = 'unrattle-playground-[^']+';")
    template, count = revision.subn("const cacheName = 'unrattle-playground-REVISION';", source)
    if count != 1:
        raise ValueError("Expected exactly one Playground cache name")
    digest = hashlib.sha256(template.encode())
    for entry in paths:
        asset = playground / ("index.html" if entry == "./" else entry)
        digest.update(hashlib.sha256(asset.read_bytes()).digest())
    name = f"unrattle-playground-{digest.hexdigest()}"
    worker.write_text(template.replace("unrattle-playground-REVISION", name), encoding="utf-8")
    return name


if __name__ == "__main__":
    print(stamp(pathlib.Path(sys.argv[1])))
