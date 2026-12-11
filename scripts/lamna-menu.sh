#!/usr/bin/env bash
set -euo pipefail
CONF="$HOME/.config/lamna/fuzzel/fuzzel.ini"
DMENU=(fuzzel --dmenu --config "$CONF" --no-icons --width 28 --lines 7 --prompt "  ›   " --placeholder "Lamna...")

CHOICE="$(printf '%s\n' \
  '   Aplicaciones' \
  '󰸉   Cambiar wallpaper' \
  '󰍛   Monitor de sistema (btop)' \
  '󰌌   Atajos de teclado (Super+F1)' \
  '󰌾   Bloquear pantalla' \
  '󰍃   Cerrar sesión (SDDM)' \
  '󰐥   Apagar / Reiniciar' | "${DMENU[@]}")" || exit 0

case "$CHOICE" in
  *Aplicaciones*) fuzzel --config "$CONF" ;;
  *wallpaper*)    "$HOME/.config/lamna/scripts/wallpaper-picker.sh" ;;
  *Monitor*)      "$HOME/.config/lamna/scripts/terminal.sh" --popup btop -c /home/veyrdric/.config/lamna/btop/btop.conf --themes-dir /home/veyrdric/.config/lamna/btop/themes ;;
  *Atajos*)       "$HOME/.config/lamna/scripts/keybinds-help.sh" ;;
  *Bloquear*)     hyprlock -c "$HOME/.config/lamna/hyprlock/hyprlock.conf" ;;
  *'Cerrar sesión'*) niri msg action quit --skip-confirmation ;;
  *Apagar*)       "$HOME/.config/lamna/scripts/power-menu.sh" ;;
esac
