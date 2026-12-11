#!/usr/bin/env bash
set -euo pipefail
CONF="$HOME/.config/lamna/fuzzel/fuzzel.ini"
ACT="$(printf '%s\n' \
  '󰌾   Bloquear pantalla' \
  '󰍃   Cerrar sesión (SDDM)' \
  '󰜉   Reiniciar' \
  '󰐥   Apagar' \
  | fuzzel --dmenu --config "$CONF" --no-icons --width 26 --lines 4 --prompt "  󰐥   " --placeholder "Energía...")" || exit 0
case "$ACT" in
  *Bloquear*) hyprlock -c "$HOME/.config/lamna/hyprlock/hyprlock.conf" ;;
  *Cerrar*)   niri msg action quit --skip-confirmation ;;
  *Reiniciar*) systemctl reboot ;;
  *Apagar*)   systemctl poweroff ;;
esac
