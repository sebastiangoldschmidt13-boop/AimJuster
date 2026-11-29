#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Installs AimJuster for your user only (no sudo): ~/.local/bin/aimjuster, the app menu entry and
# its icon. Remove it again with: bash install.sh --uninstall
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bin="$HOME/.local/bin/aimjuster"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$bin" "$apps/aimjuster.desktop"
  for s in 16 32 64 128 256 512; do rm -f "$icons/${s}x${s}/apps/aimjuster.png"; done
  echo "AimJuster removed. Your presets and sessions stay in ~/.config/AimJuster."
  exit 0
fi

install -Dm755 "$here/aimjuster" "$bin"
for s in 16 32 64 128 256 512; do
  install -Dm644 "$here/icons/icon-$s.png" "$icons/${s}x${s}/apps/aimjuster.png"
done
install -Dm644 "$here/aimjuster.desktop" "$apps/aimjuster.desktop"
sed -i "s|^Exec=.*|Exec=$bin|" "$apps/aimjuster.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" || true
echo "AimJuster installed. Start it from your app menu, or run: $bin"

if ! id -nG | tr ' ' '\n' | grep -qx input; then
  echo
  echo "Optional, for exact mouse counts: AimJuster reads your mouse from /dev/input, which needs"
  echo "the 'input' group:  sudo usermod -aG input \$USER   (then log out and in)."
  echo "That lets programs you run read keyboards and mice directly. Without it AimJuster uses"
  echo "the window's own unaccelerated movement, which also works."
fi
