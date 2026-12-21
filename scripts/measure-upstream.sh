#!/bin/sh
# Measure UnRattle against an upstream Rattle checkout.
#
#   git clone https://github.com/anthropics/rattle.git /tmp/rattle
#   cargo build --release --offline --locked
#   sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
#
# 1. Programs: every upstream directory with expected.txt and src/ is converted,
#    built with Cargo, run, and its stdout compared with expected.txt.
# 2. Crates: every directory under rattle/tests and rattle/examples with
#    src/main.{rt,rs} or src/lib.{rt,rs} is converted (strict) without building.
# 3. Speed: wall time of the crate conversions divided by their source lines.
set -eu
[ "$#" -eq 2 ] || { echo 'usage: sh scripts/measure-upstream.sh <rattle-checkout> <unrattle-binary>' >&2; exit 2; }
root=$(cd "$1" && pwd)
bin=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
has_root() { for f in main.rt main.rs lib.rt lib.rs; do [ -f "$1/$f" ] && return 0; done; return 1; }
now() { perl -MTime::HiRes=time -e 'printf "%.6f\n", time'; }
printf 'Rattle commit: %s\n' "$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)"

match=0 mismatch=0 build=0 blocked=0 nosrc=0
for expected in $(find "$root/rattle/tests" "$root/rattle/examples" -name expected.txt | sort); do
    dir=$(dirname "$expected")
    rel=${dir#"$root"/}
    if [ ! -d "$dir/src" ]; then nosrc=$((nosrc + 1)); continue; fi
    out="$work/p/$(printf '%s' "$rel" | tr / _)"
    mkdir -p "$work/p"
    if ! "$bin" convert "$dir" --out "$out" > "$out.log" 2>&1; then
        blocked=$((blocked + 1)); printf 'blocked     %s: %s\n' "$rel" "$(grep -m1 '\[rejected\]' "$out.log" | sed 's/^ *//')"; continue
    fi
    if ! (cd "$out" && CARGO_TARGET_DIR="$work/target" cargo build --quiet --offline > /dev/null 2>&1); then
        build=$((build + 1)); printf 'build-fail  %s\n' "$rel"; continue
    fi
    # Some first programs end in a deliberate panic; only stdout is compared.
    (cd "$out" && CARGO_TARGET_DIR="$work/target" perl -e 'alarm 30; exec @ARGV' cargo run --quiet --offline > run.out 2> /dev/null) 2> /dev/null || true
    if cmp -s "$out/run.out" "$expected"; then match=$((match + 1)); else mismatch=$((mismatch + 1)); printf 'mismatch    %s\n' "$rel"; fi
done
total=$((match + mismatch + build + blocked))
printf 'Programs with expected.txt and src/: %s (%s more have no src/)\n' "$total" "$nosrc"
printf '  output matches upstream: %s (%s%%)\n' "$match" "$((match * 100 / total))"
printf '  output differs: %s, Cargo build fails: %s, blocked with a report: %s\n' "$mismatch" "$build" "$blocked"

crates=0 converted=0 lines=0
find "$root/rattle/tests" "$root/rattle/examples" -type d -name src | sort > "$work/srcs"
start=$(now)
while read -r src; do
    has_root "$src" || continue
    dir=$(dirname "$src")
    crates=$((crates + 1))
    if "$bin" convert "$dir" --out "$work/c/$crates" > /dev/null 2>&1; then converted=$((converted + 1)); fi
done < "$work/srcs"
end=$(now)
while read -r src; do
    has_root "$src" || continue
    n=$(find -L "$(dirname "$src")" \( -name '*.rt' -o -name '*.rs' \) -type f -exec cat {} + | wc -l)
    lines=$((lines + n))
done < "$work/srcs"
printf 'Crate directories under rattle/tests and rattle/examples: %s\n' "$crates"
printf '  strict conversion succeeds: %s (%s%%)\n' "$converted" "$((converted * 100 / crates))"
perl -e 'printf "Speed: %d source lines in %.2f s, %.1f ms per 1000 lines (including process start-up)\n", $ARGV[0], $ARGV[2]-$ARGV[1], ($ARGV[2]-$ARGV[1])*1e6/$ARGV[0]' "$lines" "$start" "$end"
