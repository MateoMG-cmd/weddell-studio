#!/usr/bin/env bash
# Arma los instaladores en dist/:
#   WeddellStudio-Setup-VERSION.exe        Windows (necesita makensis)
#   WeddellStudio-VERSION-Mac.zip          Mac con chip Apple: "Weddell Studio.app"
#   weddell-studio_VERSION_amd64.deb       Ubuntu, Debian, Mint y derivadas
#   WeddellStudio-VERSION-Linux.sh         cualquier otra distribución
set -euo pipefail
cd "$(dirname "$0")/.."
V="$(sed -n 's/^!define VERSION "\(.*\)"/\1/p' instalador/weddell-studio.nsi)"
mkdir -p dist
T="$(mktemp -d)"

# Windows
command -v makensis >/dev/null && makensis -V2 instalador/weddell-studio.nsi

# Mac
APP="$T/mac/Weddell Studio.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m 755 empaquetar/mac-lanzador.sh "$APP/Contents/MacOS/WeddellStudio"
cp weddell-studio.icns "$APP/Contents/Resources/"
sed "s/1\.1\.0/$V/g" empaquetar/Info.plist > "$APP/Contents/Info.plist"
rm -f "dist/WeddellStudio-$V-Mac.zip"
(cd "$T/mac" && zip -qry -X "$OLDPWD/dist/WeddellStudio-$V-Mac.zip" "Weddell Studio.app")

# Debian / Ubuntu
D="$T/deb"
mkdir -p "$D/DEBIAN" "$D/usr/bin" "$D/usr/share/applications" "$D/usr/share/icons/hicolor/256x256/apps"
install -m 755 empaquetar/linux-lanzador.sh "$D/usr/bin/weddell-studio"
install -m 644 weddell-studio.png "$D/usr/share/icons/hicolor/256x256/apps/weddell-studio.png"
cat > "$D/usr/share/applications/weddell-studio.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Weddell Studio
Comment=Voz, imagen y video con IA en tu computadora
Exec=weddell-studio
Icon=weddell-studio
Terminal=false
Categories=AudioVideo;Audio;Video;
StartupWMClass=Weddell Studio
EOF
cat > "$D/DEBIAN/control" <<EOF
Package: weddell-studio
Version: $V
Section: sound
Priority: optional
Architecture: amd64
Depends: curl, bash
Maintainer: Weddell Technologies <https://weddell.lat>
Homepage: https://github.com/MateoMG-cmd/weddell-studio
Description: Voz, imagen y video con IA en tu computadora
 Texto a voz, clonación de voz, transcripción, doblaje, imágenes con FLUX
 y video con Wan 2.2. La primera vez que se abre instala Python y los
 modelos en la carpeta del usuario (unos 3 GB).
EOF
dpkg-deb --root-owner-group --build "$D" "dist/weddell-studio_${V}_amd64.deb" >/dev/null

# Cualquier Linux
cp instalar.sh "dist/WeddellStudio-$V-Linux.sh"

rm -rf "$T"
ls -la dist
