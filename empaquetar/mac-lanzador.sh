#!/bin/bash
# Ejecutable de "Weddell Studio.app". La primera vez instala la app en Terminal; después la abre.
DEST="$HOME/Library/Application Support/WeddellStudio"
PY="$DEST/.venv/bin/python"
APP="$(cd "$(dirname "$0")/../.." && pwd)"
if [ -x "$PY" ] && [ -f "$DEST/WeddellStudio.pyw" ]; then
  cd "$DEST" || exit 1
  exec "$PY" "$DEST/WeddellStudio.pyw"
fi
SCRIPT="$(mktemp -t weddell-instalar).command"
cat > "$SCRIPT" <<EOF
#!/bin/bash
clear
echo "  Weddell Studio: primera instalación"
echo
export WEDDELL_SIN_ACCESO=1
if curl -fsSL https://raw.githubusercontent.com/MateoMG-cmd/weddell-studio/main/instalar.sh | bash; then
  echo "  Abriendo Weddell Studio..."
  open "$APP"
else
  echo "  Algo falló. Toma una captura de esta ventana y ábrela en github.com/MateoMG-cmd/weddell-studio/issues"
fi
echo
read -r -p "  Presiona Enter para cerrar esta ventana."
EOF
chmod +x "$SCRIPT"
open -a Terminal "$SCRIPT"
