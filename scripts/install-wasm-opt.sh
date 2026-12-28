#!/bin/sh
# Install a pinned, SHA-256-verified Binaryen wasm-opt release for deterministic WASM builds.
#   sh scripts/install-wasm-opt.sh [dest-dir]
# Prints the path to the installed bin directory (containing wasm-opt) on stdout.
set -eu

BINARYEN_VERSION="version_134.a"
BINARYEN_MAJOR="134"
DEST=${1:-"${HOME}/.local/share/unrattle/binaryen-${BINARYEN_VERSION}"}

matches_binaryen_major() {
    case "$1" in
        "wasm-opt version ${BINARYEN_MAJOR}"|"wasm-opt version ${BINARYEN_MAJOR} "*|"wasm-opt version ${BINARYEN_MAJOR}("*)
            return 0
            ;;
        *)
            return 1
            ;;
    esac
}

os=$(uname -s)
arch=$(uname -m)
case "$os/$arch" in
    Linux/x86_64|Linux/amd64)
        platform="x86_64-linux"
        expected_sha="1d36402f83ccef82f7d53ed5cc4a1f55b73b4e9e141e469397cdcdc33d46f6dd"
        ;;
    Darwin/arm64|Darwin/aarch64)
        platform="arm64-macos"
        expected_sha="59b85a599916ea2956cf2cd83d7daf26911b3aa695c2102bb1daf39b818d732c"
        ;;
    Darwin/x86_64)
        platform="x86_64-macos"
        expected_sha="d79456af91d338282f04bce729445c84da569442b91fb1f0eab2c94175ed99ac"
        ;;
    *)
        printf 'Unsupported platform for pinned Binaryen %s: %s/%s\n' "$BINARYEN_VERSION" "$os" "$arch" >&2
        exit 1
        ;;
esac

bin_dir="$DEST/bin"
marker_file="$DEST/.binaryen-version"
if [ -f "$marker_file" ] \
    && [ "$(cat "$marker_file" 2>/dev/null || true)" = "$BINARYEN_VERSION" ] \
    && [ -x "$bin_dir/wasm-opt" ] \
    && cached_ver=$("$bin_dir/wasm-opt" --version 2>/dev/null) \
    && matches_binaryen_major "$cached_ver"; then
    printf '%s\n' "$bin_dir"
    exit 0
fi

tarball="binaryen-${BINARYEN_VERSION}-${platform}.tar.gz"
url="https://github.com/WebAssembly/binaryen/releases/download/${BINARYEN_VERSION}/${tarball}"

mkdir -p "$(dirname "$DEST")"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/unrattle-binaryen.XXXXXX")
stage="${DEST}.stage.$$"
trap 'rm -rf "$tmp" "$stage"' EXIT INT TERM

curl -fsSL --retry 3 --proto '=https' --tlsv1.2 "$url" -o "$tmp/$tarball"

if command -v sha256sum >/dev/null 2>&1; then
    actual_sha=$(sha256sum "$tmp/$tarball" | awk '{print $1}')
elif command -v shasum >/dev/null 2>&1; then
    actual_sha=$(shasum -a 256 "$tmp/$tarball" | awk '{print $1}')
else
    printf 'Neither sha256sum nor shasum is available to verify %s\n' "$tarball" >&2
    exit 1
fi

if [ "$actual_sha" != "$expected_sha" ]; then
    printf 'SHA-256 mismatch for %s:\n  expected: %s\n  actual:   %s\n' "$tarball" "$expected_sha" "$actual_sha" >&2
    exit 1
fi

tar -xzf "$tmp/$tarball" -C "$tmp"
extracted="$tmp/binaryen-${BINARYEN_VERSION}"
if [ ! -x "$extracted/bin/wasm-opt" ]; then
    printf 'Expected %s/bin/wasm-opt inside %s\n' "$extracted" "$tarball" >&2
    exit 1
fi

rm -rf "$stage"
mkdir -p "$stage/bin" "$stage/lib"
cp -R "$extracted/bin/wasm-opt" "$stage/bin/wasm-opt"
cp -R "$extracted/lib/." "$stage/lib/"
chmod +x "$stage/bin/wasm-opt"

if ! version_out=$("$stage/bin/wasm-opt" --version 2>&1) || ! matches_binaryen_major "$version_out"; then
    printf 'Staged wasm-opt verification failed: %s\n' "${version_out:-no output}" >&2
    exit 1
fi
printf '%s\n' "$BINARYEN_VERSION" > "$stage/.binaryen-version"
printf '%s\n' "$version_out" >&2

rm -rf "$DEST"
mv "$stage" "$DEST"
printf '%s\n' "$bin_dir"
