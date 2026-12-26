#!/bin/sh
# Opt-in network smoke test. Review the pinned examples before running Cargo.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
check_example() {
  dir="$tmp/$1"
  mkdir "$dir"
  node site/playground/pack.mjs "https://github.com/$2" "$dir/project.zip"
  (
    cd "$dir"
    unzip -q project.zip
    proj=$(find . -mindepth 1 -maxdepth 1 -type d -name '*-rs' | head -n 1)
    test -n "$proj"
    cd "$proj"
    cargo run --offline --quiet -- test MIGRATION.md > "$dir/stdout.txt"
  )
}
check_example words anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency
cmp "$tmp/words/stdout.txt" tests/fixtures/official/first_programs/word_frequency/expected.txt
check_example book rust-lang/book/tree/c976903459e37407cfa6964530ea3469957b3549/listings/ch12-an-io-project/listing-12-13
test -s "$tmp/book/listing-12-13-rs/src/lib.rs"
grep -F 'Searching for test' "$tmp/book/stdout.txt"
