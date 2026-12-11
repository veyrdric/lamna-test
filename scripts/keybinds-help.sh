#!/usr/bin/env bash
set -euo pipefail
CONF="$HOME/.config/lamna/fuzzel/fuzzel.ini"
printf '%s\n' \
  'Super + Return           Terminal (foot)' \
  'Super + Space            Launcher de aplicaciones' \
  'Super + Alt + Space      Lamna Control Hub (lamna hunt)' \
  'Super + G                Modo Frenzy / Gaming (0 blur/anim)' \
  'Super + Ctrl + T         Cambiar Tema' \
  'Super + Ctrl + Space     Cambiar Fondo Estático (Depth)' \
  'Super + Ctrl + V         Live Wallpaper en ASCII a color' \
  'Super + F1               Esta guía de atajos' \
  'Super + Shift + A        Acerca de Lamna (Jaws Fetch)' \
  'Super + Shift + B        Navegador (Zen)' \
  'Super + Shift + F / G    Archivos TUI (yazi) / GUI (Nautilus)' \
  'Super + Shift + T        Monitor de actividad (btop)' \
  'Super + Shift + N        Editor (Neovim)' \
  'Super + Ctrl + G         Git TUI (lazygit)' \
  'Super + Ctrl + N / A     Wi-Fi (nmtui) / Audio (pavucontrol)' \
  'Super + W                Cerrar ventana' \
  'Super + T / F / M        Flotante / Fullscreen / Maximizar' \
  'Super + C / R            Centrar / Ciclar ancho columna' \
  'Super + Ctrl + Flechas   Redimensionar fino (±10%)' \
  'Super + , / .            Apilar / sacar ventana en columna' \
  'Super + O                Vista panorámica (Overview)' \
  'Super + H/J/K/L          Mover foco (+Shift mueve ventana)' \
  'Super + Alt + H/L        Cambiar foco de monitor (+Shift mueve)' \
  'Super + 1..9             Ir al workspace (+Shift mueve)' \
  'Super + Shift + S / Prt  Captura región (+Ctrl pantalla, +Alt ventana)' \
  'Super + Ctrl + L         Bloquear pantalla' \
  'Super + Escape           Menú de energía' \
  'Super + Shift + Q        Salir a SDDM' \
  | fuzzel --dmenu --config "$CONF" --no-icons --width 58 --lines 14 --prompt "  󰌌   " --placeholder "Buscar atajo Lamna..." >/dev/null || true
