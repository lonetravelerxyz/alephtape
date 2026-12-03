#!/bin/sh
set -eu

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    printf 'Usage: %s <download-directory> [all|macos|linux]\n' "$0" >&2
    exit 1
fi
case "${2:-all}" in
    all) platforms='macos-arm64 macos-x64 linux-amd64 linux-arm64' ;;
    macos) platforms='macos-arm64 macos-x64' ;;
    linux) platforms='linux-amd64 linux-arm64' ;;
    *) printf 'Unknown platform group: %s\n' "$2" >&2; exit 1 ;;
esac

compiler=$(rustc --version)
case "$compiler" in
    'rustc 1.100.0 '*) ;;
    *) printf 'CLI downloads require Rust 1.100.0; found %s. Install it and set RUSTUP_TOOLCHAIN=1.100.0.\n' "$compiler" >&2; exit 1 ;;
esac

output=$1
mkdir -p "$output/cli"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target"}
case "$CARGO_TARGET_DIR" in
    /*) ;;
    *) CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR" ;;
esac
export CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export MACOSX_DEPLOYMENT_TARGET=11.0

for platform in $platforms; do
    case "$platform" in
        macos-arm64) target=aarch64-apple-darwin ;;
        macos-x64) target=x86_64-apple-darwin ;;
        linux-amd64) target=x86_64-unknown-linux-musl ;;
        linux-arm64) target=aarch64-unknown-linux-musl ;;
    esac
    cargo build --manifest-path "$repo/Cargo.toml" --release --locked --target "$target" --bin alephtape
    file="$work/alephtape-cli-$platform.gz"
    gzip -n -c "$CARGO_TARGET_DIR/$target/release/alephtape" > "$file"
    if command -v sha256sum >/dev/null 2>&1; then
        digest=$(sha256sum < "$file")
    else
        digest=$(shasum -a 256 < "$file")
    fi
    printf '%s\n' "${digest%% *}" > "$file.sha256"
done

installer="$repo/site/downloads/install-alephtape.sh"
install -m 755 "$installer" "$output/install-alephtape.sh"
install -m 755 "$installer" "$output/install-darwin.sh"
install -m 644 "$work/"*.gz "$work/"*.sha256 "$output/cli/"
