#!/bin/sh
# Stage the published Pages artifact. pages.yml deploys exactly this output and
# ci.yml tests it, so both run this one script.
#   sh scripts/build-wasm.sh
#   node site/playground/pack.mjs tests/fixtures/official/first_programs/word_frequency site/playground/pkg/word_frequency-rs.zip
#   sh scripts/stage-site.sh <empty-or-new-dir>
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:?usage: stage-site.sh <out-dir>}
if [ -e "$out" ] && [ -n "$(ls -A "$out")" ]; then
    printf 'FAIL: %s is not empty\n' "$out" >&2
    exit 1
fi
mkdir -p "$out/demo" "$out/assets" "$out/playground/pkg"
cd "$root"

# 404.html at the root makes Cloudflare Pages answer every missing path with
# HTTP 404 instead of its single-page-app fallback (200 + index.html).
cp site/home.css site/language.js site/home.js site/stage.js site/index.html site/404.html \
   site/favicon.svg site/favicon.ico site/apple-touch-icon.png site/_headers "$out/"
cp demo/index.html "$out/demo/"
cp docs/assets/hero-*.webp docs/assets/playground-demo.gif docs/assets/social-preview.svg docs/assets/social-preview.png \
   docs/assets/hero.svg docs/assets/hero-dark.svg docs/assets/terminal.svg docs/assets/terminal.gif \
   docs/assets/playground.png docs/assets/playground-dark.png "$out/assets/"
# Stage the Playground before validating links to its example.
cp site/playground/pkg/word_frequency-rs.zip "$out/playground/pkg/"
# Fail the build if the page references a file that was not staged.
for ref in $(grep -oE '(src|srcset|href)="[^"#:]+"' "$out/index.html" | sed -E 's/^[a-z]+="//; s/"$//' | sort -u); do
    case "$ref" in demo/|./|playground/|playground/\?example=word_frequency) continue ;; esac
    test -e "$out/$ref" || { echo "missing $ref"; exit 1; }
done
cp site/playground/archive.js site/playground/boot.js site/playground/sw.js site/playground/manifest.webmanifest \
   site/playground/index.html site/playground/playground.css site/playground/playground.js site/playground/update.js \
   site/playground/import.js site/playground/messages.js site/playground/examples.js site/playground/zip.js \
   site/playground/logo-mark.svg site/playground/repository.json "$out/playground/"
cp site/playground/pkg/unrattle_wasm.js site/playground/pkg/unrattle_wasm_bg.wasm "$out/playground/pkg/"
for ref in $(grep -oE '(src|href)="[^"#:]+"' "$out/playground/index.html" | sed -E 's/^[a-z]+="//; s/"$//' | sort -u); do
    test -e "$out/playground/$ref" || { echo "missing playground/$ref"; exit 1; }
done

# Move JS/CSS/WASM into content-hashed v/ dirs and write one exact immutable
# _headers rule per hashed file; then stamp the worker and validate the artifact.
python3 scripts/hash-site-assets.py "$out"
python3 scripts/sw-cache.py "$out/playground"
touch "$out/.nojekyll"
node site/playground/tests/headers.mjs "$out"
