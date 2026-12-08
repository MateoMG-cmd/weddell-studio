#!/usr/bin/env bash
# Instala Weddell Studio en macOS (chip Apple) o Linux.
# Desde la carpeta del proyecto:  ./instalar.sh
# Sin descargar nada antes:       curl -fsSL https://raw.githubusercontent.com/MateoMG-cmd/weddell-studio/main/instalar.sh | bash
set -euo pipefail

REPO="MateoMG-cmd/weddell-studio"
SO="$(uname -s)"
ARQ="$(uname -m)"

fallo() { printf '\n  %s\n\n' "$1" >&2; exit 1; }

case "$SO" in
  Darwin)
    [ "$ARQ" = "arm64" ] || fallo "Weddell Studio necesita una Mac con chip Apple (M1 o más nuevo). PyTorch ya no publica versiones para Mac con Intel."
    DESTINO_DEF="$HOME/Library/Application Support/WeddellStudio" ;;
  Linux)
    [ "$ARQ" = "x86_64" ] || fallo "En Linux, Weddell Studio necesita un procesador de 64 bits x86 (x86_64)."
    DESTINO_DEF="${XDG_DATA_HOME:-$HOME/.local/share}/weddell-studio" ;;
  *) fallo "Este instalador es para macOS y Linux. En Windows usa el instalador .exe o instalar.bat." ;;
esac

# Si se corre suelto (con curl | bash), baja el proyecto y sigue desde ahí.
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"
if [ -z "$AQUI" ] || [ ! -f "$AQUI/app.py" ]; then
  command -v curl >/dev/null || fallo "Falta curl. Instálalo y vuelve a intentar."
  DESTINO="${WEDDELL_DESTINO:-$DESTINO_DEF}"
  echo "  Descargando Weddell Studio en: $DESTINO"
  TMP="$(mktemp -d)"
  curl -fsSL "https://github.com/$REPO/archive/refs/heads/main.tar.gz" | tar xz -C "$TMP"
  mkdir -p "$DESTINO"
  cp -R "$TMP"/weddell-studio-main/. "$DESTINO"/
  rm -rf "$TMP"
  exec bash "$DESTINO/instalar.sh"
fi
cd "$AQUI"

echo
echo "  Instalando Weddell Studio. Tarda varios minutos y descarga unos 3 GB."
echo

if command -v uv >/dev/null; then
  UV="uv"
elif [ -x "$HOME/.local/bin/uv" ]; then
  UV="$HOME/.local/bin/uv"
else
  echo "  Instalando uv, el instalador de Python..."
  curl -LsSf https://astral.sh/uv/install.sh | sh
  UV="$HOME/.local/bin/uv"
fi
export UV

"$UV" venv --allow-existing --python 3.11 .venv
"$UV" pip install -p .venv/bin/python -r requirements.txt
if [ "$SO" = "Linux" ]; then
  # En Linux la ventana usa Qt
  "$UV" pip install -p .venv/bin/python "pywebview[qt]"
fi

bash ./instalar_gpu.sh
# Los paquetes .deb y la app de Mac ya traen su propio acceso
[ -n "${WEDDELL_SIN_ACCESO:-}" ] || bash ./crear_acceso.sh

echo
if [ "$SO" = "Darwin" ]; then
  echo "  Listo. Abre Weddell Studio desde Aplicaciones (en tu carpeta personal) o con ./iniciar.sh"
else
  echo "  Listo. Abre Weddell Studio desde el menú de aplicaciones o con ./iniciar.sh"
fi
echo
