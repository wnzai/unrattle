#!/bin/sh
# Run the reproducible multi-file conversion benchmark with the supported toolchain.
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$root"
if [ -n "${RUSTUP_TOOLCHAIN:-}" ]; then
    exec cargo +"$RUSTUP_TOOLCHAIN" test --release --locked --test project_perf_bench -- --ignored --nocapture
fi
exec cargo test --release --locked --test project_perf_bench -- --ignored --nocapture
