#!/usr/bin/env bash
set -euo pipefail
version="$1"
arch="$2"
mkdir -p dist "package-work/macos/KvantX.app/Contents/MacOS" "package-work/macos/KvantX.app/Contents/Resources"
app="package-work/macos/KvantX.app"
cp target/release/kvantx "$app/Contents/MacOS/kvantx"
cp LICENSE THIRD_PARTY_NOTICES.md "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>KvantX</string>
<key>CFBundleDisplayName</key><string>KvantX</string>
<key>CFBundleIdentifier</key><string>org.kvantx.app</string>
<key>CFBundleExecutable</key><string>kvantx</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
<key>CFBundleVersion</key><string>${version%%-*}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/KvantX-${version}-macos-${arch}-portable.zip"
pkgbuild --component "$app" --install-location /Applications --version "${version%%-*}" \
  "dist/KvantX-${version}-macos-${arch}.pkg"
