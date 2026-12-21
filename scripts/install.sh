#!/bin/sh
set -eu

usage() {
    printf '%s\n' 'Usage: sh scripts/install.sh [vMAJOR.MINOR.PATCH]' \
        'Install the latest GitHub release or the specified stable tag.' \
        'Set UNRATTLE_BIN_DIR to override the default $HOME/.local/bin.'
}

die() {
    printf 'unrattle installer: %s\n' "$*" >&2
    exit 1
}

case "${1:-}" in
    -h|--help) usage; exit 0 ;;
esac
[ "$#" -le 1 ] || die 'expected at most one version tag'

case "$(uname -s):$(uname -m)" in
    Linux:x86_64) target=x86_64-unknown-linux-gnu ;;
    Darwin:arm64) target=aarch64-apple-darwin ;;
    *) die 'prebuilt shell installation supports Linux x86_64 and macOS arm64; see docs/installation.md' ;;
esac

command -v curl >/dev/null 2>&1 || die 'curl is required'
command -v tar >/dev/null 2>&1 || die 'tar is required'
if command -v sha256sum >/dev/null 2>&1; then
    checksum() { sha256sum "$1"; }
elif command -v shasum >/dev/null 2>&1; then
    checksum() { shasum -a 256 "$1"; }
else
    die 'sha256sum or shasum is required'
fi

download() {
    curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' "$@"
}

repo=https://github.com/wunianze666-netizen/unrattle
if [ "$#" -eq 1 ]; then
    tag=$1
else
    release_url=$(download --head --output /dev/null --write-out '%{url_effective}' "$repo/releases/latest") ||
        die 'could not resolve the latest release'
    case "$release_url" in
        "$repo/releases/tag/"*) tag=${release_url##*/} ;;
        *) die 'no published release found' ;;
    esac
fi
printf '%s\n' "$tag" | LC_ALL=C grep -Eq '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' ||
    die 'expected a stable tag in the form vMAJOR.MINOR.PATCH'
case "$tag" in
    *[!v0-9.]*) die 'invalid version tag' ;;
esac

bin_dir=${UNRATTLE_BIN_DIR:-"${HOME:?HOME is required}/.local/bin"}
case "$bin_dir" in
    /*) ;;
    *) die 'UNRATTLE_BIN_DIR must be an absolute path' ;;
esac

temp_dir=$(mktemp -d)
staged=
cleanup() {
    if [ -n "$staged" ]; then
        rm -f -- "$staged"
    fi
    rm -rf -- "$temp_dir"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

archive="unrattle-$tag-$target.tar.gz"
url="$repo/releases/download/$tag/$archive"
download --output "$temp_dir/$archive" "$url" || die "could not download $archive"
download --output "$temp_dir/$archive.sha256" "$url.sha256" || die "could not download $archive.sha256"
actual=$(cd "$temp_dir" && checksum "$archive") || die 'could not compute SHA-256'
expected=$(cat "$temp_dir/$archive.sha256")
[ "$actual" = "$expected" ] || die "SHA-256 verification failed for $archive"

mkdir -p "$bin_dir"
[ ! -d "$bin_dir/unrattle" ] || die "destination is a directory: $bin_dir/unrattle"
staged=$(mktemp "$bin_dir/.unrattle.XXXXXXXX")
tar -xOzf "$temp_dir/$archive" unrattle > "$staged" || die 'could not extract the executable'
[ -s "$staged" ] || die 'the executable is empty'
chmod 755 "$staged"
mv -f "$staged" "$bin_dir/unrattle"
printf 'Installed UnRattle %s to %s/unrattle\n' "$tag" "$bin_dir"
case ":${PATH:-}:" in
    *":$bin_dir:"*) ;;
    *) printf 'Add %s to PATH to run unrattle by name.\n' "$bin_dir" ;;
esac
