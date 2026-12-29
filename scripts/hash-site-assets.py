#!/usr/bin/env python3
"""Rename staged JS/CSS/WASM files by content digest and rewrite references."""
import hashlib
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
mapping = {}
for path in sorted(root.rglob('*')):
    if not path.is_file() or path.name == 'sw.js' or path.suffix not in {'.js', '.css', '.wasm'} or 'immutable' in path.parts:
        continue
    digest = hashlib.sha256(path.read_bytes()).hexdigest()[:12]
    target_dir = path.parent / 'immutable'
    target_dir.mkdir(exist_ok=True)
    target = target_dir / f'{path.stem}.{digest}{path.suffix}'
    mapping[path.relative_to(root).as_posix()] = target.relative_to(root).as_posix()
    path.rename(target)

for path in root.rglob('*'):
    if not path.is_file() or path.name == '_headers' or path.suffix not in {'.html', '.js', '.css', '.webmanifest'}:
        continue
    text = path.read_text(encoding='utf-8')
    for old, new in mapping.items():
        old_name = pathlib.PurePosixPath(old).name
        new_name = pathlib.PurePosixPath(new).name
        text = re.sub(rf'(?<![A-Za-z0-9_./-]){re.escape(old)}(?![A-Za-z0-9_./-])', new, text)
        text = re.sub(rf'(?<![A-Za-z0-9_./-]){re.escape(old_name)}(?![A-Za-z0-9_.-])', new_name, text)
    path.write_text(text, encoding='utf-8')
