#!/usr/bin/env bash
# Contrôle des artefacts Linux avant toute création de release.
#
# Aucune release ne doit partir avec une version fausse, ni avec un paquet qui
# ne contient pas le binaire réellement compilé. Le script échoue bruyamment :
#
#   scripts/verify-artifacts.sh [version]
#
# - binaire autonome : ELF 64 bits et `--version` identique à Cargo.toml ;
# - .deb : champ Version identique et binaire extrait identique (sha256) ;
# - AppImage : entête AppImage type 2, contenu extrait (AppRun, .desktop,
#   icône, binaire) et binaire identique au binaire autonome (sha256).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="${DIST:-$ROOT/dist}"
VERSION="${1:-$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
BIN="$DIST/fort_core-linux-x86_64"

fail() { echo "ECHEC: $*" >&2; exit 1; }
ok() { echo "  ok  $*"; }

[ -n "$VERSION" ] || fail "version introuvable dans Cargo.toml"
echo "verification des artefacts Linux (version $VERSION)"

# --- binaire autonome -------------------------------------------------------
[ -f "$BIN" ] || fail "binaire autonome absent: $BIN"
file "$BIN" | grep -q 'ELF 64-bit' || fail "le binaire autonome n'est pas un ELF 64 bits"
binary_version="$("$BIN" --version 2>/dev/null || true)"
[ "$binary_version" = "fort_core $VERSION" ] \
    || fail "version du binaire autonome: '$binary_version' (attendu 'fort_core $VERSION')"
binary_sum="$(sha256sum "$BIN" | cut -d' ' -f1)"
ok "binaire autonome: ELF 64 bits, version $VERSION"

shopt -s nullglob
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# --- paquet Debian ----------------------------------------------------------
debs=("$DIST"/*.deb)
[ "${#debs[@]}" -eq 1 ] || fail "attendu 1 .deb dans $DIST, trouve ${#debs[@]}"
deb="${debs[0]}"
deb_version="$(dpkg-deb -f "$deb" Version)"
[ "$deb_version" = "$VERSION" ] \
    || fail "version du .deb: '$deb_version' (attendu '$VERSION')"
dpkg-deb -x "$deb" "$work/deb"
deb_bin="$(find "$work/deb" -type f -name fort_core -print -quit)"
[ -n "$deb_bin" ] || fail "binaire absent du .deb"
deb_sum="$(sha256sum "$deb_bin" | cut -d' ' -f1)"
[ "$deb_sum" = "$binary_sum" ] \
    || fail "le binaire du .deb ($deb_sum) differe du binaire autonome ($binary_sum)"
ok "$(basename "$deb"): version $deb_version, binaire identique au binaire autonome"

# --- AppImage ---------------------------------------------------------------
appimages=("$DIST"/*.AppImage)
[ "${#appimages[@]}" -eq 1 ] || fail "attendu 1 .AppImage dans $DIST, trouve ${#appimages[@]}"
appimage="${appimages[0]}"
[ -x "$appimage" ] || fail "l'AppImage n'est pas executable (chmod +x)"
case "$(basename "$appimage")" in
    *"$VERSION"*) ;;
    *) fail "le nom de l'AppImage ne porte pas la version $VERSION" ;;
esac
# Entête AppImage : magic 0x41 0x49 0x02 (type 2) à l'offset 8.
header="$(dd if="$appimage" bs=1 skip=8 count=3 2>/dev/null | od -An -tx1 | tr -d ' \n')"
[ "$header" = "414902" ] || fail "entete AppImage type 2 absent (lu: '$header')"
(cd "$work" && "$appimage" --appimage-extract >/dev/null 2>&1) \
    || fail "extraction de l'AppImage impossible"
payload="$work/squashfs-root"
[ -d "$payload" ] || fail "contenu de l'AppImage vide"
[ -x "$payload/AppRun" ] || fail "AppRun absent ou non executable dans l'AppImage"
[ -f "$payload/fort_core.desktop" ] || fail "fichier .desktop absent de l'AppImage"
grep -q '^Exec=fort_core$' "$payload/fort_core.desktop" \
    || fail "Exec du .desktop incorrect dans l'AppImage"
[ -f "$payload/fort_core.png" ] || fail "icone absente de l'AppImage"
app_bin="$payload/usr/bin/fort_core"
[ -f "$app_bin" ] || fail "binaire absent de l'AppImage"
app_sum="$(sha256sum "$app_bin" | cut -d' ' -f1)"
[ "$app_sum" = "$binary_sum" ] \
    || fail "le binaire de l'AppImage ($app_sum) differe du binaire autonome ($binary_sum)"
ok "$(basename "$appimage"): AppImage type 2, contenu complet, binaire identique au binaire autonome"

echo "artefacts Linux conformes a la version $VERSION"
