#!/usr/bin/env python3
"""Rename staged JS/CSS/WASM files by content digest and rewrite references."""
import hashlib
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
mapping = {}
for path in sorted(root.rglob('*')):
    if not path.is_file() or path.name == 'sw.js' or path.suffix not in {'.js', '.css', '.wasm'}:
        continue
    digest = hashlib.sha256(path.read_bytes()).hexdigest()[:12]
    target = path.with_name(f'{path.stem}.{digest}{path.suffix}')
    mapping[path.relative_to(root).as_posix()] = target.relative_to(root).as_posix()
    path.rename(target)

for path in root.rglob('*'):
    if not path.is_file() or path.name == '_headers' or path.suffix not in {'.html', '.js', '.css', '.webmanifest'}:
        continue
    text = path.read_text(encoding='utf-8')
    for old, new in mapping.items():
        text = text.replace(old, new).replace(pathlib.PurePosixPath(old).name, pathlib.PurePosixPath(new).name)
    path.write_text(text, encoding='utf-8')
