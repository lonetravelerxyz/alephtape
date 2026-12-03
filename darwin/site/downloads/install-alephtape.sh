#!/bin/sh
set -eu

fail() {
    printf 'AlephTape CLI: %s\n' "$*" >&2
    exit 1
}

system=$(uname -s)
machine=$(uname -m)
case "$system/$machine" in
    Darwin/arm64) platform=macos-arm64 ;;
    Darwin/x86_64) platform=macos-x64 ;;
    Linux/aarch64|Linux/arm64) platform=linux-arm64 ;;
    Linux/x86_64|Linux/amd64) platform=linux-amd64 ;;
    *) fail "unsupported platform: $system/$machine" ;;
esac

origin=${ALEPHTAPE_DOWNLOAD_ORIGIN:-https://alephtape.xyz}
case "$origin" in
    https://alephtape.xyz) protocol=https ;;
    http://127.0.0.1:*)
        port=${origin#http://127.0.0.1:}
        case "$port" in
            ''|*[!0-9]*) fail "invalid preview port: $port" ;;
        esac
        protocol=http
        ;;
    *) fail 'download origin must be https://alephtape.xyz or a loopback preview' ;;
esac

command -v curl >/dev/null 2>&1 || fail 'curl is required'
command -v gzip >/dev/null 2>&1 || fail 'gzip is required'
if command -v sha256sum >/dev/null 2>&1; then
    checksum() { sha256sum; }
elif command -v shasum >/dev/null 2>&1; then
    checksum() { shasum -a 256; }
else
    fail 'sha256sum or shasum is required'
fi

install_dir=${ALEPHTAPE_INSTALL_DIR:-"$HOME/.local/bin"}
case "$install_dir" in
    /*) ;;
    *) install_dir="$PWD/$install_dir" ;;
esac
mkdir -p "$install_dir"
[ ! -d "$install_dir/alephtape" ] || fail "a directory already exists at $install_dir/alephtape"
work=$(mktemp -d "$install_dir/.alephtape.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

file="alephtape-cli-$platform.gz"
download() {
    curl -q --fail --silent --show-error --retry 2 --proto "=$protocol" \
        --output "$work/$1" "$origin/downloads/cli/$1"
}
download "$file.sha256"
download "$file"
expected=$(cat "$work/$file.sha256")
actual=$(checksum < "$work/$file")
[ "${actual%% *}" = "$expected" ] || fail 'download checksum mismatch'
gzip -dc "$work/$file" > "$work/alephtape"
chmod 755 "$work/alephtape"
mv -f "$work/alephtape" "$install_dir/alephtape"

printf 'Installed AlephTape CLI at %s\n' "$install_dir/alephtape"
case ":$PATH:" in
    *":$install_dir:"*) printf '%s\n' 'Run alephtape --help to get started.' ;;
    *) printf '%s\n' 'Add the installation directory to your PATH or run alephtape by its full path.' ;;
esac
