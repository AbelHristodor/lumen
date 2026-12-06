#!/bin/sh
# Builds dist/lumen-<version>-macos-universal.dmg and the self update
# archive dist/lumen-<version>-macos-universal.tar.gz from the two release
# binaries. Usage: packaging/macos/package.sh 2.0.1
set -eu
version="$1"
root="$(cd "$(dirname "$0")/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

app="$work/dmg/Lumen.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources" "$root/dist"
lipo -create -output "$app/MacOS/lumen" \
  "$root/target/aarch64-apple-darwin/release/lumen" \
  "$root/target/x86_64-apple-darwin/release/lumen"
cp "$root/assets/icon.icns" "$app/Resources/"
# The app must start on a Mac with nothing installed. Fail when either
# slice links a library outside the OS, such as one from Homebrew.
for arch in arm64 x86_64; do
  foreign="$(otool -arch "$arch" -L "$app/MacOS/lumen" | tail -n +2 |
    awk '{print $1}' | grep -v -e '^/usr/lib/' -e '^/System/Library/' || true)"
  if [ -n "$foreign" ]; then
    echo "error: the $arch slice links libraries outside the OS:" >&2
    echo "$foreign" >&2
    exit 1
  fi
done
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Lumen</string>
  <key>CFBundleDisplayName</key><string>Lumen</string>
  <key>CFBundleIdentifier</key><string>com.abelhristodor.lumen</string>
  <key>CFBundleExecutable</key><string>lumen</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
# Ad hoc signature so the bundle is consistent. Not a Developer ID, so
# Gatekeeper still asks on first open.
codesign --force --deep --sign - "$work/dmg/Lumen.app"
# Without these flags tar adds ._ files and the updated app fails its signature check.
COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata -czf \
  "$root/dist/lumen-$version-macos-universal.tar.gz" -C "$work/dmg" Lumen.app
ln -s /Applications "$work/dmg/Applications"
hdiutil create -quiet -volname Lumen -srcfolder "$work/dmg" -ov -format ULMO \
  "$root/dist/lumen-$version-macos-universal.dmg"
