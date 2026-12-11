#!/usr/bin/env bash
set -euo pipefail

if [ "$EUID" -ne 0 ]; then
  echo "Corré con sudo: sudo $0"
  exit 1
fi

echo "==> 1/3 Instalando swaybg (wallpaper ultra-liviano ~12 MB)..."
pacman -S --needed --noconfirm swaybg foot || echo "Aviso: no se pudo instalar swaybg por mirror; Lamna usará awww automáticamente."

echo "==> 2/3 Creando /usr/local/bin/lamna-session..."
cat <<'WRAP' > /usr/local/bin/lamna-session
#!/usr/bin/env bash
export XDG_CURRENT_DESKTOP=niri
export XDG_SESSION_DESKTOP=niri
export XDG_SESSION_TYPE=wayland
systemctl --user stop inir.service 2>/dev/null || true
exec niri -c "$HOME/.config/lamna/niri/config.kdl"
WRAP
chmod +x /usr/local/bin/lamna-session

echo "==> 3/3 Registrando sesión en SDDM (/usr/share/wayland-sessions/lamna.desktop)..."
cat <<'DESK' > /usr/share/wayland-sessions/lamna.desktop
[Desktop Entry]
Name=Lamna (Niri - Pieta)
Comment=Lightweight aesthetic Niri session — Project Lamna (isolated from iNiR)
Exec=/usr/local/bin/lamna-session
Type=Application
DesktopNames=niri
DESK

echo ""
echo "Listo! En SDDM ahora vas a ver 'Lamna (Niri - Pieta)'."
echo "Tu sesión normal de Niri + iNiR y tu sesión de prueba Hyprland siguen 100% intactas."
