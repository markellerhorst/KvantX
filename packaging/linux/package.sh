#!/usr/bin/env bash
set -euo pipefail
version="$1"
mkdir -p dist "package-work/linux/KvantX-${version}" package-work/deb/DEBIAN \
  package-work/deb/usr/bin package-work/deb/usr/share/applications \
  package-work/deb/usr/share/pixmaps package-work/deb/usr/share/doc/kvantx
portable="package-work/linux/KvantX-${version}"
cp target/release/kvantx LICENSE THIRD_PARTY_NOTICES.md "$portable/"
tar -C package-work/linux -czf "dist/KvantX-${version}-linux-x64-portable.tar.gz" "KvantX-${version}"
cp target/release/kvantx package-work/deb/usr/bin/
cp img/kvantx-ico.png package-work/deb/usr/share/pixmaps/kvantx.png
cp LICENSE package-work/deb/usr/share/doc/kvantx/copyright
cp THIRD_PARTY_NOTICES.md package-work/deb/usr/share/doc/kvantx/
cat > package-work/deb/usr/share/applications/kvantx.desktop <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=KvantX
Comment=Targeted LC-MS quantification
Exec=kvantx
Icon=kvantx
Terminal=false
Categories=Science;
DESKTOP
cat > package-work/deb/DEBIAN/control <<CONTROL
Package: kvantx
Version: ${version}
Architecture: amd64
Maintainer: KvantX contributors <noreply@github.com>
Depends: libc6, libgcc-s1, libgl1, libx11-6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Section: science
Priority: optional
Description: Targeted LC-MS quantification desktop application
CONTROL
dpkg-deb --build --root-owner-group package-work/deb "dist/KvantX-${version}-linux-x64.deb"
