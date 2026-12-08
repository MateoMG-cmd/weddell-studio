#!/usr/bin/env bash
# Quita Weddell Studio y su acceso. Antes te pregunta si quieres conservar tus voces y archivos.
set -euo pipefail
BASE="$(cd "$(dirname "$0")" && pwd)"
printf '  Esto borra Weddell Studio de:\n  %s\n' "$BASE"
read -r -p "  ¿Guardar antes tus voces y archivos en tu carpeta personal? [S/n] " r </dev/tty || r=""
if [ "${r:-s}" != "n" ] && [ "${r:-s}" != "N" ]; then
  COPIA="$HOME/WeddellStudio-respaldo"
  mkdir -p "$COPIA"
  [ -d "$BASE/voces" ] && cp -R "$BASE/voces" "$COPIA/"
  [ -d "$BASE/salidas" ] && cp -R "$BASE/salidas" "$COPIA/"
  echo "  Respaldo en: $COPIA"
fi
read -r -p "  ¿Borrar Weddell Studio? [s/N] " r </dev/tty || r=""
[ "$r" = "s" ] || [ "$r" = "S" ] || { echo "  No se borró nada."; exit 0; }
rm -rf "$HOME/Applications/Weddell Studio.app"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/applications/weddell-studio.desktop"
DESK="$(command -v xdg-user-dir >/dev/null && xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
rm -f "$DESK/weddell-studio.desktop"
rm -rf "$BASE"
echo "  Weddell Studio se borró."
