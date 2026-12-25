#!/bin/sh
# Build the converter to WebAssembly for the Playground, offline.
#   rustup target add wasm32-unknown-unknown
#   cargo install --locked wasm-bindgen-cli --version 0.2.130
#   sh scripts/build-wasm.sh [out-dir]          # default: site/playground/pkg
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/site/playground/pkg"}
# Keep absolute checkout paths out of panic locations in the published module.
(
    cd "$root/wasm"
    # Cargo's encoded flags preserve spaces in the checkout path.
    separator=$(printf '\037')
    flags=${CARGO_ENCODED_RUSTFLAGS:-$(printf '%s' "${RUSTFLAGS:-}" | tr ' ' '\037')}
    export CARGO_ENCODED_RUSTFLAGS="${flags:+$flags$separator}--remap-path-prefix=$root=."
    cargo build --offline --locked --release --target wasm32-unknown-unknown
)
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" \
    "$root/wasm/target/wasm32-unknown-unknown/release/unrattle_wasm.wasm"
for file in "$out"/unrattle_wasm.js "$out"/unrattle_wasm_bg.wasm; do
    printf '%s: %s bytes, %s gzip -9\n' "$(basename "$file")" "$(wc -c < "$file" | tr -d ' ')" "$(gzip -9c "$file" | wc -c | tr -d ' ')"
done
