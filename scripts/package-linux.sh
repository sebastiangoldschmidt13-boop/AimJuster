#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Packs the Linux build into out/AimJuster-v<version>-linux-x64.tar.gz
# Usage: bash scripts/package-linux.sh <version> [path/to/aimjuster]
set -euo pipefail
v="$1"
bin="${2:-target/release/aimjuster}"
name="AimJuster-v$v-linux-x64"
d="out/$name"
rm -rf "$d"
mkdir -p "$d"
install -m755 "$bin" "$d/aimjuster"
"$bin" --write-icon "$d/icons" --all-sizes
rm -f "$d/icons/aimjuster.ico"
cp packaging/linux/aimjuster.desktop "$d/"
install -m755 packaging/linux/install.sh "$d/install.sh"
cp README.md CHANGELOG.md THIRD_PARTY_NOTICES.md "$d/"
cp LICENSE "$d/LICENSE.txt"
tar -C out -czf "out/$name.tar.gz" "$name"
ls -l "out/$name.tar.gz"

# The one-click package for Ubuntu, Mint, Debian and friends: double-click opens the software
# centre's Install button (or: sudo apt install ./aimjuster_<version>_amd64.deb).
deb="out/deb"
rm -rf "$deb"
install -Dm755 "$bin" "$deb/usr/bin/aimjuster"
install -Dm644 packaging/linux/aimjuster.desktop "$deb/usr/share/applications/aimjuster.desktop"
for s in 16 32 64 128 256 512; do
  install -Dm644 "$d/icons/icon-$s.png" "$deb/usr/share/icons/hicolor/${s}x${s}/apps/aimjuster.png"
done
install -Dm644 LICENSE "$deb/usr/share/doc/aimjuster/copyright"
install -Dm644 CHANGELOG.md "$deb/usr/share/doc/aimjuster/CHANGELOG.md"
install -Dm644 THIRD_PARTY_NOTICES.md "$deb/usr/share/doc/aimjuster/THIRD_PARTY_NOTICES.md"
size_kb="$(du -sk "$deb/usr" | cut -f1)"
mkdir -p "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<EOF
Package: aimjuster
Version: $v
Section: games
Priority: optional
Architecture: amd64
Depends: libc6 (>= 2.35), libgl1, libxkbcommon0, libxkbcommon-x11-0
Recommends: curl
Installed-Size: $size_kb
Maintainer: FrDevSpeefe <255196850+sebastiangoldschmidt13-boop@users.noreply.github.com>
Homepage: https://github.com/sebastiangoldschmidt13-boop/AimJuster
Description: Measure your aim and find your best mouse settings
 AimJuster measures where your flicks land in every direction, finds your best
 sensitivity and gives you the mouse DPI and game settings to use. Includes a
 3D flick test, a coach and a blind A/B check. Free and open source (MIT).
EOF
dpkg-deb --root-owner-group --build "$deb" "out/aimjuster_${v}_amd64.deb"
ls -l "out/aimjuster_${v}_amd64.deb"
