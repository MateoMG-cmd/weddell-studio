#!/usr/bin/env bash
# Baja la versión más nueva del código y actualiza las librerías. Tus voces, archivos y modelos se quedan.
set -euo pipefail
cd "$(dirname "$0")"
echo "  Actualizando Weddell Studio..."
if [ -d .git ]; then
  git pull --ff-only
else
  TMP="$(mktemp -d)"
  curl -fsSL "https://github.com/MateoMG-cmd/weddell-studio/archive/refs/heads/main.tar.gz" | tar xz -C "$TMP"
  cp -R "$TMP"/weddell-studio-main/. ./
  rm -rf "$TMP"
fi
exec bash ./instalar.sh
