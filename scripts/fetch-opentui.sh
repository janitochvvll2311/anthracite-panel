#!/bin/sh
# Fetch the OpenTUI native archive the TUI links against.
#
#   scripts/fetch-opentui.sh
#   ANTH_OPENTUI_LIBC=musl scripts/fetch-opentui.sh   # force the libc
#   ANTH_OPENTUI_FORCE=1 scripts/fetch-opentui.sh     # download again
#
# The crate version and the archive version must match. The archive is not
# committed: it carries the native renderer (and FFmpeg), so it is fetched into
# `vendor/opentui-native/` and ignored by git. Set OPENTUI_NATIVE_DIR to place
# it elsewhere.
set -eu

version=0.9.17
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
dest=${OPENTUI_NATIVE_DIR:-"$root/vendor/opentui-native"}

os=$(uname -s)
arch=$(uname -m)
case "$arch" in
    x86_64|amd64) arch=x64 ;;
    aarch64|arm64) arch=arm64 ;;
    *) echo "fetch-opentui: unsupported architecture $arch" >&2; exit 1 ;;
esac

case "$os" in
    Linux)
        libc=${ANTH_OPENTUI_LIBC:-}
        if [ -z "$libc" ]; then
            if ls /lib/ld-musl-* >/dev/null 2>&1; then
                libc=musl
            else
                libc=glibc
            fi
        fi
        case "$libc" in
            musl|glibc) ;;
            *) echo "fetch-opentui: libc must be musl or glibc, got $libc" >&2; exit 1 ;;
        esac
        target="linux-$arch"
        [ "$libc" = musl ] && target="$target-musl"
        ;;
    Darwin)
        target="darwin-$arch"
        ;;
    *)
        echo "fetch-opentui: unsupported platform $os (the TUI targets Linux and macOS)" >&2
        exit 1
        ;;
esac

case "$target" in
    linux-x64) sha=1b0b60821192abe843acba8559d453c62ddfbdf11680c2cbdf6d34290039fb19 ;;
    linux-x64-musl) sha=82db21eb5ee3acd8d0f39bcd159d6410e5b7a27fd016a2cf233f16ee2d0e4930 ;;
    linux-arm64) sha=67849b3d9486bc63e0c9713cf1df270b9f4f907c11dffe5541dc4ccd0f94811b ;;
    linux-arm64-musl) sha=60516000d133586318a06e31b87ce46f45a0d9766aed0966d445d928618a9722 ;;
    darwin-arm64) sha=aabc662a451a102f143e726516de762c59f76625b5ca0bff530b31e30c49c5d9 ;;
    darwin-x64) sha=27364fa2d8a8157d03e5e39ecf5878ccf4deb07769822431f9c2ed5178cd9e63 ;;
    *) echo "fetch-opentui: unsupported target $target" >&2; exit 1 ;;
esac

asset="opentui-native-v$version-$target.zip"
url="https://github.com/anomalyco/opentui/releases/download/v$version/$asset"
cache="/tmp/anthracite-panel/opentui/$version"
archive="$cache/$asset"

if [ -f "$dest/opentui.h" ] && [ "${ANTH_OPENTUI_FORCE:-0}" != 1 ]; then
    echo "fetch-opentui: $dest already has $version"
    exit 0
fi

mkdir -p "$cache" "$dest"
if [ ! -f "$archive" ]; then
    echo "fetch-opentui: downloading $asset"
    curl -fsSL --retry 3 -o "$archive.part" "$url"
    mv "$archive.part" "$archive"
fi

if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$archive" | cut -d' ' -f1)
else
    actual=$(shasum -a 256 "$archive" | cut -d' ' -f1)
fi
if [ "$actual" != "$sha" ]; then
    echo "fetch-opentui: sha256 mismatch for $asset" >&2
    echo "  expected $sha" >&2
    echo "  actual   $actual" >&2
    rm -f "$archive"
    exit 1
fi

unzip -oq "$archive" -d "$dest"
if [ ! -f "$dest/opentui.h" ]; then
    echo "fetch-opentui: $archive did not unpack opentui.h" >&2
    exit 1
fi
echo "fetch-opentui: $version ($target) in $dest"
echo "fetch-opentui: the native archive bundles FFmpeg (LGPL-2.1-or-later); see the LICENSE files it contains."
