#!/bin/sh
# Export raster assets from the hand-written SVGs with headless Chrome.
#   sh scripts/brand/export.sh [path-to-chrome]
# Writes docs/assets/logo-mark-{16,32,48,180,512}.png, logo.png, logo-dark.png,
# favicon.ico, social-preview.png, and copies the icons into site/.
set -eu
chrome=${1:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
root=$(cd "$(dirname "$0")/../.." && pwd)
assets="$root/docs/assets"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

shot() { # svg width height out [background]
    printf '<!doctype html><html><body style="margin:0;background:%s"><img src="file://%s" width="%s" height="%s" style="display:block"></body></html>' \
        "${5:-transparent}" "$1" "$2" "$3" > "$work/page.html"
    "$chrome" --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files \
        --default-background-color=00000000 --force-device-scale-factor=1 \
        --window-size="$2,$3" --screenshot="$4" "file://$work/page.html" 2> /dev/null
}

for size in 16 32 48 180 512; do
    shot "$assets/logo-mark.svg" "$size" "$size" "$assets/logo-mark-$size.png"
done
shot "$assets/logo.svg" 640 160 "$assets/logo.png"
shot "$assets/logo-dark.svg" 640 160 "$assets/logo-dark.png"
python3 -I "$root/scripts/brand/ico.py" "$assets/favicon.ico" \
    "$assets/logo-mark-16.png" "$assets/logo-mark-32.png" "$assets/logo-mark-48.png"
shot "$assets/social-preview.svg" 1280 640 "$assets/social-preview.png" '#0f1115'

cp "$assets/logo-mark.svg" "$root/site/favicon.svg"
cp "$assets/favicon.ico" "$root/site/favicon.ico"
cp "$assets/logo-mark-180.png" "$root/site/apple-touch-icon.png"
ls -l "$assets"
