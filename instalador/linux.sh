#!/usr/bin/env bash
# Hace el .deb, el .rpm y el AppImage. Uso: bash instalador/linux.sh <versión> <programa> <carpeta de salida>
# Necesita dpkg-deb, rpmbuild y, para el AppImage, appimagetool en el PATH.
set -euo pipefail
v=$1; programa=$(realpath "$2"); mkdir -p "$3"; sale=$(realpath "$3")
aqui=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
r=$t/raiz
install -Dm755 "$programa" "$r/usr/bin/tiza"
install -Dm644 "$aqui/tiza.desktop" "$r/usr/share/applications/tiza.desktop"
install -Dm644 "$aqui/tiza.xml" "$r/usr/share/mime/packages/tiza.xml"
for p in 128 256 512; do
  install -Dm644 "$aqui/../app/assets/app-icon/icono-$p.png" "$r/usr/share/icons/hicolor/${p}x$p/apps/tiza.png"
done

cp -r "$r" "$t/deb"; mkdir "$t/deb/DEBIAN"
cat > "$t/deb/DEBIAN/control" <<F
Package: tiza
Version: $v
Architecture: amd64
Maintainer: LorGIOO <105737981+LorGIOO@users.noreply.github.com>
Installed-Size: $(du -sk "$r" | cut -f1)
Depends: libc6 (>= 2.35), libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2, libvulkan1 | libgl1
Recommends: mesa-vulkan-drivers, xdg-desktop-portal
Section: math
Homepage: https://github.com/LorGIOO/Tiza
Description: Pizarra infinita que calcula, dibuja y representa
F
dpkg-deb --root-owner-group --build "$t/deb" "$sale/Tiza_${v}_amd64.deb"

cat > "$t/tiza.spec" <<F
Name: tiza
Version: $v
Release: 1
Summary: Pizarra infinita que calcula, dibuja y representa
License: (MIT OR Apache-2.0) AND Apache-2.0
URL: https://github.com/LorGIOO/Tiza
AutoReqProv: no
Requires: libxkbcommon, libxkbcommon-x11, libX11, libXcursor, libXi, libXrandr
%define __os_install_post %{nil}
%description
Pizarra infinita que calcula, dibuja y representa.
%install
cp -a $r/. %{buildroot}/
%files
/usr/bin/tiza
/usr/share/applications/tiza.desktop
/usr/share/mime/packages/tiza.xml
/usr/share/icons/hicolor/*/apps/tiza.png
F
rpmbuild -bb --quiet --target x86_64 --define "_topdir $t/rpm" --define "_build_id_links none" "$t/tiza.spec"
cp "$t"/rpm/RPMS/x86_64/*.rpm "$sale/Tiza-$v-1.x86_64.rpm"

cp "$r/usr/share/applications/tiza.desktop" "$r/tiza.desktop"
cp "$r/usr/share/icons/hicolor/256x256/apps/tiza.png" "$r/tiza.png"
ln -s usr/bin/tiza "$r/AppRun"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 appimagetool --no-appstream "$r" "$sale/Tiza_${v}_amd64.AppImage"
ls -la "$sale"
