#!/bin/sh
# Run the reproducible multi-file conversion benchmark with the supported toolchain.
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
toolchain=${RUSTUP_TOOLCHAIN:-1.101.0}
exec cargo +"$toolchain" test --release --locked --test project_perf_bench -- --ignored --nocapture
