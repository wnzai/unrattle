#!/bin/sh
# Render docs/assets/terminal.gif from the real command output, headless.
#   cargo install --locked --root /tmp/agg --git https://github.com/asciinema/agg
#   sh scripts/brand/gif.sh target/release/unrattle /tmp/agg/bin/agg
set -eu
[ "$#" -eq 2 ] || { echo 'usage: sh scripts/brand/gif.sh <unrattle-binary> <agg-binary>' >&2; exit 2; }
root=$(cd "$(dirname "$0")/../.." && pwd)
assets="$root/docs/assets"
python3 -I "$root/scripts/brand/terminal.py" "$1" "$assets/terminal.svg" "$assets/terminal.cast"
"$2" --font-family 'Menlo,DejaVu Sans Mono' --font-size 15 --line-height 1.35 \
    --theme 0b0b0e,c9d1dc,0b0b0e,ff9a9a,9be0b6,febc2e,9ab6ff,60a5fa,7fd3c7,c9d1dc,8f98a8,ff9a9a,34d399,febc2e,9ab6ff,60a5fa,7fd3c7,e6e6ec \
    --fps-cap 15 --last-frame-duration 4 "$assets/terminal.cast" "$assets/terminal.gif" > /dev/null 2>&1
ls -l "$assets/terminal.gif"
