#!/usr/bin/env bash
# Instala Weddell Studio 1.x, la versión anterior. Los instaladores 1.x de Mac
# y Linux descargan este archivo: no lo borres. Weddell Rustudio no lo usa.
set -euo pipefail

principal() {
  local aqui destino tmp
  aqui="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"
  if [ -n "$aqui" ] && [ -f "$aqui/app.py" ]; then
    destino="$aqui" # se está actualizando una instalación 1.x
  elif [ -n "${WEDDELL_DESTINO:-}" ]; then
    destino="$WEDDELL_DESTINO"
  elif [ "$(uname -s)" = "Darwin" ]; then
    destino="$HOME/Library/Application Support/WeddellStudio"
  else
    destino="${XDG_DATA_HOME:-$HOME/.local/share}/weddell-studio"
  fi
  echo "  Descargando Weddell Studio 1.x en: $destino"
  tmp="$(mktemp -d)"
  curl -fsSL "https://github.com/MateoMG-cmd/weddell-rustudio/archive/refs/heads/v1.tar.gz" | tar xz --strip-components=1 -C "$tmp"
  [ -f "$tmp/app.py" ] || { echo "  La descarga llegó incompleta." >&2; exit 1; }
  mkdir -p "$destino"
  cp -R "$tmp"/. "$destino"/
  rm -rf "$tmp"
  exec bash "$destino/instalar.sh"
}
principal
