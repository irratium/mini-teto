#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BUILD="$ROOT/.wine-build"
MSYS="$BUILD/msys64/msys64"
PREFIX="$BUILD/prefix"
ARCHIVE="$BUILD/msys2-base-x86_64.tar.xz"
MSYS_BASH="$MSYS/usr/bin/bash.exe"

mkdir -p "$BUILD"
if [[ ! -f "$MSYS_BASH" ]]; then
    command -v curl >/dev/null || { echo "Missing curl."; exit 1; }
    command -v bsdtar >/dev/null || { echo "Missing bsdtar."; exit 1; }
    curl -L --fail --show-error -o "$ARCHIVE" \
        "https://github.com/msys2/msys2-installer/releases/download/nightly-x86_64/msys2-base-x86_64-latest.tar.xz"
    rm -rf "$BUILD/msys64"
    mkdir -p "$BUILD/msys64"
    bsdtar -xf "$ARCHIVE" -C "$BUILD/msys64"
fi

export WINEPREFIX="$PREFIX"
WINEDEBUG=-all wineboot -u >/dev/null 2>&1 || true

if [[ -f "$MSYS/etc/pacman.d/mirrorlist.mingw" ]]; then
    sed -i 's#^Server = https://mirror.msys2.org/mingw/.*#Server = https://mirror.yandex.ru/mirrors/msys2/mingw/$repo/#' \
        "$MSYS/etc/pacman.d/mirrorlist.mingw"
fi
if [[ -f "$MSYS/etc/pacman.d/mirrorlist.msys" ]]; then
    sed -i 's#^Server = https://mirror.msys2.org/msys/.*#Server = https://mirror.yandex.ru/mirrors/msys2/msys/$arch/#' \
        "$MSYS/etc/pacman.d/mirrorlist.msys"
fi
grep -q '^DisableDownloadTimeout$' "$MSYS/etc/pacman.conf" 2>/dev/null || \
    sed -i '/^ParallelDownloads/a DisableDownloadTimeout' "$MSYS/etc/pacman.conf" 2>/dev/null || true

WINEDEBUG=-all wine "$MSYS_BASH" -lc '
    set -e
    export MSYSTEM=MINGW64
    . /etc/profile
    pacman -Sy --noconfirm
    pacman -S --needed --noconfirm mingw-w64-x86_64-toolchain mingw-w64-x86_64-rust
'

export MINI_TETO_BUILD_ROOT
MINI_TETO_BUILD_ROOT="$(WINEDEBUG=-all winepath -w "$ROOT" | tr -d '\r')"
MSYSTEM=MINGW64 WINEDEBUG=-all wine "$MSYS_BASH" -lc '
    set -e
    cd "$(cygpath -u "$MINI_TETO_BUILD_ROOT")"
    bash windows/build.sh
'

echo "Windows build: $ROOT/dist/mini-teto-windows/mini-teto.exe"
