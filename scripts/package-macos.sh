#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Packs the macOS build: a universal AimJuster.app (Apple Silicon + Intel) with its icon, ad-hoc
# signed, zipped into out/AimJuster-v<version>-macos-universal.zip
# Usage: bash scripts/package-macos.sh <version>   (after building both macOS targets)
set -euo pipefail
v="$1"
name="AimJuster-v$v-macos-universal"
d="out/$name"
app="$d/AimJuster.app"
rm -rf "$d" out/icons out/AimJuster.iconset
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" out/AimJuster.iconset
lipo -create -output "$app/Contents/MacOS/AimJuster" \
  target/aarch64-apple-darwin/release/aimjuster \
  target/x86_64-apple-darwin/release/aimjuster
sed "s/@VERSION@/$v/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"

# Icon: every size of the icon set, drawn by AimJuster itself.
"$app/Contents/MacOS/AimJuster" --write-icon out/icons --all-sizes
is=out/AimJuster.iconset
cp out/icons/icon-16.png   "$is/icon_16x16.png"
cp out/icons/icon-32.png   "$is/icon_16x16@2x.png"
cp out/icons/icon-32.png   "$is/icon_32x32.png"
cp out/icons/icon-64.png   "$is/icon_32x32@2x.png"
cp out/icons/icon-128.png  "$is/icon_128x128.png"
cp out/icons/icon-256.png  "$is/icon_128x128@2x.png"
cp out/icons/icon-256.png  "$is/icon_256x256.png"
cp out/icons/icon-512.png  "$is/icon_256x256@2x.png"
cp out/icons/icon-512.png  "$is/icon_512x512.png"
cp out/icons/icon-1024.png "$is/icon_512x512@2x.png"
iconutil -c icns "$is" -o "$app/Contents/Resources/AimJuster.icns"

# Ad-hoc signature (Apple Silicon needs at least this). Not notarized: see "How to open.txt".
codesign --force --deep --sign - "$app"
codesign --verify --verbose "$app"

cp LICENSE "$d/LICENSE.txt"
cp README.md CHANGELOG.md THIRD_PARTY_NOTICES.md "$d/"
cp packaging/macos/HOW_TO_OPEN.txt "$d/How to open.txt"
(cd out && ditto -c -k --keepParent "$name" "$name.zip")
ls -l "out/$name.zip"

# The one-click download: a disk image with AimJuster and an Applications shortcut to drag it on.
stage="out/dmg"
rm -rf "$stage"
mkdir -p "$stage"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
cp packaging/macos/HOW_TO_OPEN.txt "$stage/How to open.txt"
hdiutil create -volname "AimJuster $v" -srcfolder "$stage" -ov -format UDZO "out/$name.dmg"
ls -l "out/$name.dmg"
lipo -info "$app/Contents/MacOS/AimJuster"
