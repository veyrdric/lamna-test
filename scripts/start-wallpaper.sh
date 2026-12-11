#!/usr/bin/env bash
set -euo pipefail
ROOT="$HOME/.config/lamna"
LIVE_STATE="$ROOT/state/live-wallpaper"

# If user had an ASCII Live Wallpaper active and didn't explicitly switch static bg, resume it on boot
if [ "${1:-}" = "--boot" ] && [ -f "$LIVE_STATE" ]; then
  VID="$(sed -n '1p' "$LIVE_STATE")"
  MODE="$(sed -n '2p' "$LIVE_STATE")"
  FPS="$(sed -n '3p' "$LIVE_STATE")"
  if [ -f "$VID" ]; then
    exec "$ROOT/bin/lamna" live set "$VID" "${MODE:-truecolor}" "${FPS:-20}"
  fi
fi

rm -f "$LIVE_STATE"
pkill -f "lamna live-daemon" 2>/dev/null || true

STATE="$ROOT/.current-bg"
DEFAULT="$ROOT/themes/pieta/backgrounds/00-pieta.jpg"
IMG="$(cat "$STATE" 2>/dev/null || echo "$DEFAULT")"
[ -f "$IMG" ] || IMG="$DEFAULT"

if command -v awww >/dev/null 2>&1; then
  pkill -x swaybg 2>/dev/null || true
  if ! pgrep -x awww-daemon >/dev/null 2>&1; then
    niri msg action spawn -- awww-daemon >/dev/null 2>&1 || { nohup awww-daemon </dev/null >/dev/null 2>&1 & disown; }
    for _ in 1 2 3 4 5 6 7 8; do
      awww query >/dev/null 2>&1 && break
      sleep 0.1
    done
  fi
  awww img "$IMG" \
    --transition-type wave \
    --transition-angle 30 \
    --transition-wave 28,14 \
    --transition-fps 60 \
    --transition-duration 1.1
elif command -v swaybg >/dev/null 2>&1; then
  pkill -x swaybg 2>/dev/null || true
  niri msg action spawn -- swaybg -i "$IMG" -m fill >/dev/null 2>&1 || true
fi
