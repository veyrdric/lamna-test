#!/usr/bin/env bash
set -euo pipefail
if [ "$EUID" -ne 0 ]; then
  echo "Corré con sudo: sudo $0"
  exit 1
fi
rm -f /usr/local/bin/lamna-session /usr/share/wayland-sessions/lamna.desktop
echo "Sesión Lamna removida de SDDM."
