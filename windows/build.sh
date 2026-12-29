#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[[ "${MSYSTEM:-}" == MINGW64 ]] || { echo "Use an MSYS2 MINGW64 shell."; exit 1; }
mkdir -p "$ROOT/.wine-build/cargo-home" "$ROOT/.wine-build/temp" "$ROOT/target/windows"
export CARGO_HOME="$(cygpath -w "$ROOT/.wine-build/cargo-home")"
export CARGO_TARGET_DIR="$(cygpath -w "$ROOT/target/windows")"
export TEMP="$(cygpath -w "$ROOT/.wine-build/temp")"
export TMP="$TEMP"
export TMPDIR="$ROOT/.wine-build/temp"
cargo build --locked --release --target x86_64-pc-windows-gnu --manifest-path "$ROOT/Cargo.toml"

STAGE="$ROOT/dist/mini-teto-windows"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp "$ROOT/target/windows/x86_64-pc-windows-gnu/release/mini-teto.exe" "$STAGE/mini-teto.exe"
mkdir -p "$ROOT/dist"
cp "$STAGE/mini-teto.exe" "$ROOT/dist/mini-teto.exe"
echo "Built $STAGE/mini-teto.exe"
