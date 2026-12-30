#!/usr/bin/env bash
# Installs the release GOP binary, icons, and a .desktop entry for the current
# user so launchers (rofi, fuzzel, GNOME Activities, KDE, etc.) can find "GOP".
# No system directories are touched and no service/autostart is created.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_SRC="${1:-$ROOT/target/release/gop-desktop}"
BIN_DIR="${GOP_INSTALL_BIN:-$HOME/.local/bin}"
APP_DIR="$HOME/.local/share/applications"
ICON_ROOT="$HOME/.local/share/icons/hicolor"
ICONS="$ROOT/apps/desktop/src-tauri/icons"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "error: release binary not found at $BIN_SRC" >&2
  echo "build it first: (cd apps/desktop && bun run tauri build --no-bundle)" >&2
  exit 1
fi

install -d "$BIN_DIR" "$APP_DIR" \
  "$ICON_ROOT/32x32/apps" "$ICON_ROOT/128x128/apps" \
  "$ICON_ROOT/256x256/apps" "$ICON_ROOT/512x512/apps"
install -m 0755 "$BIN_SRC" "$BIN_DIR/gop"
install -m 0644 "$ICONS/32x32.png" "$ICON_ROOT/32x32/apps/gop.png"
install -m 0644 "$ICONS/128x128.png" "$ICON_ROOT/128x128/apps/gop.png"
install -m 0644 "$ICONS/128x128@2x.png" "$ICON_ROOT/256x256/apps/gop.png"
install -m 0644 "$ICONS/icon.png" "$ICON_ROOT/512x512/apps/gop.png"

DESKTOP="$APP_DIR/gop.desktop"
cat >"$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Version=1.5
Name=GOP
GenericName=PC Intelligence & Diagnostics
Comment=Hardware, storage, drivers, and safe hardware tests in one app
Exec=$BIN_DIR/gop
Icon=gop
Terminal=false
Categories=System;Monitor;
Keywords=pc;hardware;diagnostics;system;monitor;storage;keyboard;screen;test;performance;
StartupNotify=true
StartupWMClass=gop-desktop
EOF
chmod 0644 "$DESKTOP"

if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$DESKTOP"
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi

echo "Installed binary: $BIN_DIR/gop"
echo "Desktop entry:    $DESKTOP"
echo "Search launchers for 'GOP' or run: gop"
