#!/bin/sh
# Stage READMEs as GitHub renders them, plus the site as Pages stages it, for screenshots.
#   sh scripts/brand/preview.sh <out-dir>
# READMEs use the HTML GitHub renders for the file on main
# (`Accept: application/vnd.github.html`), which keeps <img> a direct child of
# <picture> as on github.com. The POST /markdown endpoint instead wraps each image
# in <a> inside <picture>; a browser then ignores the dark <source>, so it is not
# a faithful preview. Push first, or the preview shows main, not your edits.
set -eu
out=$1
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$out/github" "$out/site/demo" "$out/site/assets"
cp -R "$root/docs" "$out/github/"
for name in README README.zh-CN; do
    {
        printf '<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width">'
        printf '<style>:root{color-scheme:light dark}body{font:16px/1.5 -apple-system,"Segoe UI",sans-serif;max-width:1012px;margin:0 auto;padding:24px}img{max-width:100%%}pre{overflow:auto}</style>'
        gh api -H 'Accept: application/vnd.github.html' "repos/wunianze666-netizen/unrattle/contents/$name.md"
    } > "$out/github/$name.html"
done
cd "$root"
cp site/index.html site/favicon.svg site/favicon.ico site/apple-touch-icon.png "$out/site/"
cp demo/index.html "$out/site/demo/"
cp docs/assets/social-preview.svg docs/assets/social-preview.png docs/assets/hero.svg \
   docs/assets/hero-dark.svg docs/assets/terminal.svg docs/assets/terminal.gif "$out/site/assets/"
