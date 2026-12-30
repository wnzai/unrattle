#!/usr/bin/env python3
"""Move staged JS/CSS/WASM into content-hashed `v/` directories and rewrite references.

    python3 scripts/hash-site-assets.py _site

Layout after hashing (every file in these directories is content-addressed):

    /<name>.js                    -> /v/<name>.<sha256[:12]>.js
    /playground/**/<name>.<ext>   -> /playground/v/<name>.<sha256[:12]>.<ext>

`sw.js` keeps its stable URL (browsers revalidate workers by path) and only has
its precache list rewritten; scripts/sw-cache.py stamps it afterwards.

References are rewritten only where they are parsed as URLs: HTML `src`/`href`
attributes, JS `import`/`export ... from`, dynamic `import()`,
`new URL(..., import.meta.url)`, CSS `url()`/`@import`, and the Service Worker
`shell` JSON list. Each reference is resolved against the referencing file's
original location and rewritten as a relative URL from its final location, so
the same artifact works under GitHub Pages (`/unrattle/`) and Cloudflare (`/`).
A relative reference to a .js/.css/.wasm file that is not staged is an error.

`_headers` gets one exact `Cache-Control: immutable` rule per hashed file in
place of its `# @hashed-assets` line. Cloudflare Pages applies matching
`_headers` rules to 404 responses as well, so a splat such as `/v/*` would make
a missing hashed URL look immutable; exact rules only ever match real files.
"""
import hashlib
import json
import os
import pathlib
import posixpath
import re
import sys

HASHED_SUFFIXES = {'.js', '.css', '.wasm'}
DIGEST_LEN = 12

HTML_REF = re.compile(r'(?P<pre>\s(?:src|href)=)(?P<q>["\'])(?P<url>[^"\'<>]+)(?P=q)')
JS_REFS = [
    # Static import/export: `import x from '...'`, `export * from '...'`, `import '...'`.
    re.compile(r'(?P<pre>(?:^|[;\n}])\s*(?:import|export)\b[^;\'"()]*?\bfrom\s*)(?P<q>[\'"])(?P<url>[^\'"\n]+)(?P=q)'),
    re.compile(r'(?P<pre>(?:^|[;\n}])\s*import\s*)(?P<q>[\'"])(?P<url>[^\'"\n]+)(?P=q)'),
    # Dynamic import('...') with a literal specifier.
    re.compile(r'(?P<pre>\bimport\s*\(\s*)(?P<q>[\'"])(?P<url>[^\'"\n]+)(?P=q)(?=\s*\))'),
    # new URL('...', import.meta.url)
    re.compile(r'(?P<pre>\bnew\s+URL\s*\(\s*)(?P<q>[\'"])(?P<url>[^\'"\n]+)(?P=q)(?=\s*,\s*import\.meta\.url\s*\))'),
]
CSS_REFS = [
    re.compile(r'(?P<pre>\burl\(\s*)(?P<q>["\']?)(?P<url>[^"\')\s]+)(?P=q)(?=\s*\))'),
    re.compile(r'(?P<pre>@import\s+)(?P<q>["\'])(?P<url>[^"\']+)(?P=q)'),
]
IMMUTABLE = 'Cache-Control: public, max-age=31536000, immutable'
HEADERS_MARKER = '# @hashed-assets'
# Cloudflare Pages limits: https://developers.cloudflare.com/pages/configuration/headers/
MAX_HEADER_RULES = 100
MAX_HEADER_LINE = 2000
SW_SHELL = re.compile(r'(const shell = )(\[.*?\]);', re.DOTALL)


def is_relative(url):
    return not re.match(r'^(?:[a-zA-Z][a-zA-Z0-9+.-]*:|/|#|\{|\$)', url)


def split_url(url):
    cut = min([i for i in (url.find('?'), url.find('#')) if i >= 0], default=len(url))
    return url[:cut], url[cut:]


def patterns_for(path):
    if path.suffix == '.html':
        return [HTML_REF]
    if path.suffix == '.js':
        return JS_REFS
    if path.suffix == '.css':
        return CSS_REFS
    return []


def resolve(root, from_file, url):
    """Return the staged file (relative to root, posix) a relative URL points to."""
    target, _ = split_url(url)
    if not target or not is_relative(url):
        return None
    base = posixpath.dirname(from_file.relative_to(root).as_posix())
    joined = posixpath.normpath(posixpath.join(base, target))
    if joined.startswith('..'):
        raise SystemExit(f'{from_file}: reference {url!r} escapes the site root')
    return joined


def references(root, path, text):
    """Yield (match, pattern, resolved_target) for every URL reference in text."""
    for pattern in patterns_for(path):
        for match in pattern.finditer(text):
            yield match, pattern, resolve(root, path, match['url'])


def destination_dir(rel):
    top = rel.split('/', 1)[0]
    return 'playground/v' if top == 'playground' and '/' in rel else 'v'


def relative_url(from_dir, target):
    rel = posixpath.relpath(target, from_dir or '.')
    return rel if rel.startswith('../') else './' + rel


def rewrite(root, path, text, mapping, from_dir):
    """Rewrite every reference to a mapped asset, relative to from_dir."""
    edits = []
    for pattern in patterns_for(path):
        for match in pattern.finditer(text):
            url = match['url']
            target = resolve(root, path, url)
            if target is None:
                continue
            if target in mapping:
                _, suffix = split_url(url)
                edits.append((match.start('url'), match.end('url'), relative_url(from_dir, mapping[target]) + suffix))
            elif pathlib.PurePosixPath(split_url(url)[0]).suffix in HASHED_SUFFIXES \
                    and not (root / target).is_file():
                raise SystemExit(f'{path}: reference {url!r} does not resolve to a staged file')
    # Apply right to left so earlier offsets stay valid; overlapping matches
    # (same specifier found by two patterns) collapse to one edit.
    for start, end, new in sorted(set(edits), reverse=True):
        text = text[:start] + new + text[end:]
    return text


def main(root):
    root = pathlib.Path(root)
    assets = sorted(
        p.relative_to(root).as_posix() for p in root.rglob('*')
        if p.is_file() and p.suffix in HASHED_SUFFIXES and p.name != 'sw.js'
        and not p.relative_to(root).as_posix().startswith(('v/', 'playground/v/'))
    )
    if not assets:
        raise SystemExit(f'{root}: no static assets to hash')
    names = {}
    for rel in assets:
        key = (destination_dir(rel), pathlib.PurePosixPath(rel).name)
        if key in names:
            raise SystemExit(f'basename collision in {key[0]}/: {names[key]} and {rel}')
        names[key] = rel

    # Dependency graph between hashed assets: a file's digest must cover the
    # final (hashed) names of everything it references.
    deps = {}
    for rel in assets:
        path = root / rel
        if path.suffix == '.wasm':
            deps[rel] = set()
            continue
        text = path.read_text(encoding='utf-8')
        deps[rel] = {t for _, _, t in references(root, path, text) if t in assets and t != rel}

    mapping, visiting = {}, set()

    def visit(rel):
        if rel in mapping:
            return
        if rel in visiting:
            raise SystemExit(f'reference cycle through {rel}; cannot content-hash')
        visiting.add(rel)
        for dep in sorted(deps[rel]):
            visit(dep)
        path = root / rel
        out_dir = destination_dir(rel)
        if path.suffix == '.wasm':
            data = path.read_bytes()
        else:
            data = rewrite(root, path, path.read_text(encoding='utf-8'), mapping, out_dir).encode('utf-8')
        digest = hashlib.sha256(data).hexdigest()[:DIGEST_LEN]
        stem, suffix = os.path.splitext(path.name)
        target = f'{out_dir}/{stem}.{digest}{suffix}'
        (root / target).parent.mkdir(parents=True, exist_ok=True)
        (root / target).write_bytes(data)
        path.unlink()
        mapping[rel] = target
        visiting.discard(rel)

    for rel in assets:
        visit(rel)

    # Entry points keep stable URLs and only have their references rewritten.
    for path in sorted(root.rglob('*.html')):
        rel_dir = posixpath.dirname(path.relative_to(root).as_posix())
        path.write_text(rewrite(root, path, path.read_text(encoding='utf-8'), mapping, rel_dir), encoding='utf-8')

    for worker in sorted(root.rglob('sw.js')):
        source = worker.read_text(encoding='utf-8')
        found = SW_SHELL.search(source)
        if not found:
            continue
        rel_dir = posixpath.dirname(worker.relative_to(root).as_posix())
        shell = []
        for entry in json.loads(found[2]):
            target = resolve(root, worker, entry)
            shell.append(relative_url(rel_dir, mapping[target]) if target in mapping else entry)
        source = source[:found.start(2)] + json.dumps(shell, ensure_ascii=False) + source[found.end(2):]
        worker.write_text(source, encoding='utf-8')

    write_headers(root, sorted(mapping.values()))

    for old, new in mapping.items():
        print(f'{old} -> {new}')
    # Directories emptied by the move (e.g. playground/pkg/ keeps the ZIP).
    for directory in sorted({(root / rel).parent for rel in mapping}, reverse=True):
        if directory != root and directory.is_dir() and not any(directory.iterdir()):
            directory.rmdir()


def write_headers(root, hashed):
    """Replace the `_headers` marker with one exact immutable rule per hashed file."""
    headers = root / '_headers'
    if not headers.is_file():
        raise SystemExit(f'{headers}: missing; the Pages artifact needs its _headers file')
    lines = headers.read_text(encoding='utf-8').splitlines()
    if lines.count(HEADERS_MARKER) != 1:
        raise SystemExit(f'{headers}: expected exactly one {HEADERS_MARKER!r} line')
    for line in lines:
        rule = line.strip()
        if line and not line[0].isspace() and not rule.startswith('#') \
                and rule.startswith(('/v/', '/playground/v/')):
            raise SystemExit(f'{headers}: hashed-asset rule {rule!r} must be generated, not written by hand')
    at = lines.index(HEADERS_MARKER)
    generated = [part for rel in hashed for part in (f'/{rel}', f'  {IMMUTABLE}')]
    lines[at:at + 1] = generated
    rules = sum(1 for line in lines if line.strip() and not line[0].isspace() and not line.startswith('#'))
    if rules > MAX_HEADER_RULES:
        raise SystemExit(f'{headers}: {rules} rules exceed the Cloudflare Pages limit of {MAX_HEADER_RULES}')
    long = [line for line in lines if len(line) > MAX_HEADER_LINE]
    if long:
        raise SystemExit(f'{headers}: line longer than {MAX_HEADER_LINE} characters: {long[0][:60]}...')
    headers.write_text('\n'.join(lines) + '\n', encoding='utf-8')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: hash-site-assets.py <staged-site-dir>')
    main(sys.argv[1])
