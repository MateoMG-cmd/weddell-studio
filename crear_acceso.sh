#!/usr/bin/env bash
# Crea el acceso a Weddell Studio: una app en ~/Applications (Mac) o una entrada en el menú (Linux).
set -euo pipefail
BASE="$(cd "$(dirname "$0")" && pwd)"
PY="$BASE/.venv/bin/python"

if [ "$(uname -s)" = "Darwin" ]; then
  APP="$HOME/Applications/Weddell Studio.app"
  rm -rf "$APP"
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
  cp "$BASE/weddell-studio.icns" "$APP/Contents/Resources/weddell-studio.icns"
  cat > "$APP/Contents/MacOS/WeddellStudio" <<EOF
#!/bin/bash
cd "$BASE"
exec "$PY" "$BASE/WeddellStudio.pyw"
EOF
  chmod +x "$APP/Contents/MacOS/WeddellStudio"
  cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Weddell Studio</string>
  <key>CFBundleDisplayName</key><string>Weddell Studio</string>
  <key>CFBundleIdentifier</key><string>lat.weddell.studio</string>
  <key>CFBundleVersion</key><string>1.3.0</string>
  <key>CFBundleShortVersionString</key><string>1.3.0</string>
  <key>CFBundleExecutable</key><string>WeddellStudio</string>
  <key>CFBundleIconFile</key><string>weddell-studio</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Para grabar una voz y clonarla.</string>
</dict></plist>
EOF
  echo "  Acceso creado: $APP"
  exit 0
fi

# Linux: entrada .desktop en el menú y, si existe, en el escritorio
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$APPS"
ESCRITORIO_ARCHIVO="$APPS/weddell-studio.desktop"
cat > "$ESCRITORIO_ARCHIVO" <<EOF
[Desktop Entry]
Type=Application
Name=Weddell Studio
Comment=Voz, imagen y video con IA en tu computadora
Exec="$PY" "$BASE/WeddellStudio.pyw"
Path=$BASE
Icon=$BASE/weddell-studio.png
Terminal=false
Categories=AudioVideo;Audio;Video;
StartupWMClass=Weddell Studio
EOF
chmod +x "$ESCRITORIO_ARCHIVO"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" >/dev/null 2>&1 || true

DESK="$(command -v xdg-user-dir >/dev/null && xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
if [ -d "$DESK" ] && [ "$DESK" != "$HOME" ]; then
  cp "$ESCRITORIO_ARCHIVO" "$DESK/weddell-studio.desktop"
  chmod +x "$DESK/weddell-studio.desktop"
  command -v gio >/dev/null && gio set "$DESK/weddell-studio.desktop" metadata::trusted true 2>/dev/null || true
fi
echo "  Acceso creado en el menú de aplicaciones."
