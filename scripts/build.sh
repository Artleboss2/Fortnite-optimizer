#!/usr/bin/env bash
# Construction des paquets Linux (.deb + .AppImage) de FORT_CORE.
#
#   bash scripts/build.sh
#
# Séquence volontairement linéaire : un seul processus lourd à la fois,
# pour ne jamais saturer les 8 Go du ThinkPad X250.

set -euo pipefail
cd "$(dirname "$0")/.."

echo "[1/4] vérification de cargo-packager"
if ! command -v cargo-packager >/dev/null 2>&1; then
    cargo install cargo-packager --locked
fi

echo "[2/4] compilation release (LTO fat, opt-level z)"
cargo build --release --locked

echo "[3/4] paquet Debian"
cargo packager --release --formats deb

echo "[4/4] AppImage"
cargo packager --release --formats appimage

echo "Artefacts dans dist/"
ls -lh dist/ 2>/dev/null || true
