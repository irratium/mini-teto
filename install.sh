#!/usr/bin/env bash
set -euo pipefail

APP=mini-teto
SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/$APP"
BIN="$HOME/.local/bin/$APP"
AUTOSTART="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$APP.desktop"
MENU="${XDG_DATA_HOME:-$HOME/.local/share}/applications/$APP.desktop"

if [[ "${1:-}" == "--uninstall" ]]; then
    "$BIN" quit 2>/dev/null || true
    rm -rf "$DATA" "$BIN" "$AUTOSTART" "$MENU" "$(dirname "$BIN")/sprites"
    echo "mini Teto removed."
    echo "Settings/state kept in ~/.config/$APP and ~/.local/state/$APP."
    exit 0
fi

command -v cargo >/dev/null || { echo "Missing Rust/Cargo. Install Rust and run this again."; exit 1; }

cargo build --release --manifest-path "$SRC/Cargo.toml"
mkdir -p "$DATA" "$(dirname "$BIN")" "$(dirname "$AUTOSTART")" "$(dirname "$MENU")"
rm -rf "$DATA/sprites" "$DATA/mini_teto" "$DATA"/mini_teto-*.dist-info "$(dirname "$BIN")/sprites"
install -m 0755 "$SRC/target/release/$APP" "$BIN"
install -m 0644 "$SRC/sprites/idle.png" "$DATA/icon.png"

ENTRY="[Desktop Entry]
Type=Application
Name=mini Teto
Comment=A desktop pet
Exec=$BIN
Icon=$DATA/icon.png
Terminal=false
Categories=Utility;"
printf '%s\n' "$ENTRY" > "$MENU"
if [[ " $* " != *" --no-autostart "* ]]; then
    printf '%s\nX-GNOME-Autostart-enabled=true\n' "$ENTRY" > "$AUTOSTART"
fi

echo "Installed. Start her with: $APP"
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "note: add ~/.local/bin to PATH." ;; esac
