#!/usr/bin/env bash
# Regenerates every app icon from the masters in src-tauri/icons/source/. Run via `make icons`.
#
#   app-icon.svg           the Mac app (824 px tile with a transparent margin)
#   app-icon-sandbox.svg   the Sandbox, light with an ochre band so it cannot be mistaken
#   tray.svg               menu bar template image
#   android/*.xml          adaptive icons, copied into the committed Android project
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT_DIR/src-tauri/icons/source"
ICONS="$ROOT_DIR/src-tauri/icons"
RES="$ROOT_DIR/src-tauri/gen/android/app/src/main/res"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cd "$ROOT_DIR"

render() { # svg, destination folder
  cargo tauri icon "$1" -o "$TMP/out" >/dev/null 2>&1
  mkdir -p "$2"
  for f in icon.icns icon.png 32x32.png 128x128.png 128x128@2x.png; do
    cp "$TMP/out/$f" "$2/$f"
  done
  rm -rf "$TMP/out"
}

render "$SRC/app-icon.svg" "$ICONS"
render "$SRC/app-icon-sandbox.svg" "$ICONS/sandbox"
cargo tauri icon "$SRC/tray.svg" -o "$TMP/tray" -p 44 >/dev/null 2>&1
cp "$TMP/tray/44x44.png" "$ICONS/tray.png"

if [ -d "$RES" ]; then
  # Drop the generated project's default artwork.
  rm -f "$RES"/mipmap-*dpi/ic_launcher*.png "$RES/drawable-v24/ic_launcher_foreground.xml"
  rmdir "$RES/drawable-v24" "$RES"/mipmap-*dpi 2>/dev/null || true
  mkdir -p "$RES/drawable" "$RES/mipmap-anydpi-v26"
  for f in "$SRC"/android/*_background.xml "$SRC"/android/*_foreground.xml "$SRC"/android/*_monochrome.xml; do
    cp "$f" "$RES/drawable/"
  done
  cp "$SRC/android/ic_launcher.xml" "$RES/mipmap-anydpi-v26/ic_launcher.xml"
  cp "$SRC/android/ic_launcher.xml" "$RES/mipmap-anydpi-v26/ic_launcher_round.xml"
  cp "$SRC/android/ic_launcher_sandbox.xml" "$RES/mipmap-anydpi-v26/ic_launcher_sandbox.xml"
else
  echo "Android project not found, skipping its icons."
fi
echo "Icons written."
