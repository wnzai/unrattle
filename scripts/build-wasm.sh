#!/bin/sh
# Build the converter to WebAssembly for the Playground, offline.
#   rustup target add wasm32-unknown-unknown
#   cargo install --locked wasm-bindgen-cli --version 0.2.130
#   sh scripts/build-wasm.sh [out-dir]          # default: site/playground/pkg
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/site/playground/pkg"}
(cd "$root/wasm" && cargo build --offline --locked --release --target wasm32-unknown-unknown)
wasm-bindgen --target web --no-typescript --out-dir "$out" \
    "$root/wasm/target/wasm32-unknown-unknown/release/unrattle_wasm.wasm"
for file in "$out"/unrattle_wasm.js "$out"/unrattle_wasm_bg.wasm; do
    printf '%s: %s bytes, %s gzip -9\n' "$(basename "$file")" "$(wc -c < "$file" | tr -d ' ')" "$(gzip -9c "$file" | wc -c | tr -d ' ')"
done
