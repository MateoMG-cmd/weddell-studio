#!/bin/bash
# /usr/bin/weddell-studio del paquete .deb. La primera vez instala la app en tu usuario; después la abre.
DEST="${XDG_DATA_HOME:-$HOME/.local/share}/weddell-studio"
PY="$DEST/.venv/bin/python"
if [ -x "$PY" ] && [ -f "$DEST/WeddellStudio.pyw" ]; then
  cd "$DEST" || exit 1
  exec "$PY" "$DEST/WeddellStudio.pyw"
fi
SCRIPT="$(mktemp --suffix=.sh)"
cat > "$SCRIPT" <<'EOF'
#!/bin/bash
clear
echo "  Weddell Studio: primera instalación"
echo
export WEDDELL_SIN_ACCESO=1
if curl -fsSL https://raw.githubusercontent.com/MateoMG-cmd/weddell-studio/main/instalar.sh | bash; then
  echo "  Abriendo Weddell Studio..."
  setsid weddell-studio >/dev/null 2>&1 &
  sleep 2
else
  echo "  Algo falló. Toma una captura de esta ventana y ábrela en github.com/MateoMG-cmd/weddell-studio/issues"
  read -r -p "  Presiona Enter para cerrar esta ventana."
fi
EOF
chmod +x "$SCRIPT"
for t in x-terminal-emulator gnome-terminal konsole xfce4-terminal mate-terminal tilix kitty alacritty xterm; do
  command -v "$t" >/dev/null || continue
  case "$t" in
    gnome-terminal|mate-terminal|tilix) exec "$t" -- bash "$SCRIPT" ;;
    xfce4-terminal) exec "$t" -x bash "$SCRIPT" ;;
    kitty) exec "$t" bash "$SCRIPT" ;;
    *) exec "$t" -e bash "$SCRIPT" ;;
  esac
done
# Sin terminal gráfica: se instala sin ventana y se avisa al terminar
command -v notify-send >/dev/null && notify-send "Weddell Studio" "Instalando, tarda varios minutos..."
bash "$SCRIPT" > "$HOME/weddell-studio-instalacion.log" 2>&1
