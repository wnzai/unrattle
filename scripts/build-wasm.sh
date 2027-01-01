#!/bin/sh
# Build the converter to WebAssembly for the Playground, offline.
#   rustup target add wasm32-unknown-unknown
#   cargo install --locked wasm-bindgen-cli --version 0.2.130
#   sh scripts/install-wasm-opt.sh              # optional pinned Binaryen wasm-opt
#   sh scripts/build-wasm.sh [out-dir]          # default: site/playground/pkg
# Set UNRATTLE_REQUIRE_WASM_OPT=1 (used in CI & Pages) to fail if wasm-opt is unavailable.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/site/playground/pkg"}

# Resolve wasm-opt up front so UNRATTLE_REQUIRE_WASM_OPT=1 fails fast before
# compiling or writing an unoptimized module into $out.
wasm_opt=${WASM_OPT:-}
if [ -n "$wasm_opt" ] && [ ! -x "$wasm_opt" ]; then
    if command -v "$wasm_opt" >/dev/null 2>&1; then
        wasm_opt=$(command -v "$wasm_opt")
    else
        wasm_opt=""
    fi
fi
if [ -z "$wasm_opt" ] && command -v wasm-opt >/dev/null 2>&1; then
    wasm_opt=$(command -v wasm-opt)
fi
if [ -z "$wasm_opt" ] && [ "${UNRATTLE_REQUIRE_WASM_OPT:-0}" = "1" ]; then
    printf 'FAIL: wasm-opt is required (UNRATTLE_REQUIRE_WASM_OPT=1) but was not found on PATH or $WASM_OPT\n' >&2
    exit 1
fi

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
    "${CARGO_TARGET_DIR:-$root/wasm/target}/wasm32-unknown-unknown/release/unrattle_wasm.wasm"

wasm_file="$out/unrattle_wasm_bg.wasm"
if [ -n "$wasm_opt" ]; then
    wasm_opt_tmp="${wasm_file}.opt.$$"
    trap 'rm -f "$wasm_opt_tmp"' EXIT INT TERM
    # Keep the -O1 pass sequence for gzip locality. Use size heuristics and
    # remove dead arguments after constant propagation and code folding.
    "$wasm_opt" \
        -O1 \
        --converge \
        --duplicate-function-elimination \
        --merge-similar-functions \
        --code-folding \
        --shrink-level=2 \
        --precompute-propagate \
        --vacuum \
        --dae \
        --strip-debug \
        --strip-producers \
        --strip-dwarf \
        --strip-target-features \
        "$wasm_file" \
        -o "$wasm_opt_tmp"
    mv "$wasm_opt_tmp" "$wasm_file"
    trap - EXIT INT TERM
else
    printf 'note: wasm-opt not found; skipping Binaryen post-optimization (install via scripts/install-wasm-opt.sh)\n' >&2
fi

for file in "$out"/unrattle_wasm.js "$out"/unrattle_wasm_bg.wasm; do
    printf '%s: %s bytes, %s gzip -9\n' "$(basename "$file")" "$(wc -c < "$file" | tr -d ' ')" "$(gzip -9c "$file" | wc -c | tr -d ' ')"
done
