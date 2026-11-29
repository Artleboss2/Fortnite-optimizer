#!/usr/bin/env bash
# Construit l'AppImage de FORT_CORE sans linuxdeploy.
#
# linuxdeploy 1-alpha échoue en CI comme en local (« subprocess failed (exit
# code 127) ») avant même de traiter l'AppDir. On assemble donc l'AppDir
# nous-mêmes puis on appelle directement appimagetool, qui n'a besoin que de
# mksquashfs (paquet squashfs-tools).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/packager.toml" | head -n1)"
BIN="$ROOT/target/release/fort_core"
ICON="$ROOT/assets/icons/256x256.png"
APPDIR="$ROOT/dist/FORT_CORE.AppDir"
OUT="$ROOT/dist/FORT_CORE-${VERSION}-x86_64.AppImage"
TOOL="${TMPDIR:-/tmp}/appimagetool-x86_64.AppImage"

[ -x "$BIN" ] || { echo "binaire absent : $BIN" >&2; exit 1; }
[ -f "$ICON" ] || { echo "icône absente : $ICON" >&2; exit 1; }
command -v mksquashfs >/dev/null || { echo "mksquashfs requis (squashfs-tools)" >&2; exit 1; }

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps"

install -m 0755 "$BIN" "$APPDIR/usr/bin/fort_core"
install -m 0644 "$ICON" "$APPDIR/fort_core.png"
install -m 0644 "$ICON" "$APPDIR/.DirIcon"
install -m 0644 "$ICON" "$APPDIR/usr/share/icons/hicolor/256x256/apps/fort_core.png"

cat > "$APPDIR/fort_core.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=FORT_CORE
Comment=Poste de commandement Fortnite
Exec=fort_core
Icon=fort_core
Categories=Utility;Game;
Terminal=false
DESKTOP
install -m 0644 "$APPDIR/fort_core.desktop" "$APPDIR/usr/share/applications/fort_core.desktop"

# AppRun : lien vers le binaire, aucun script intermédiaire à maintenir.
ln -sf usr/bin/fort_core "$APPDIR/AppRun"

if [ ! -x "$TOOL" ]; then
  curl -fsSL -o "$TOOL" \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$TOOL"
fi

ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUT"

rm -rf "$APPDIR"
ls -lh "$OUT"
