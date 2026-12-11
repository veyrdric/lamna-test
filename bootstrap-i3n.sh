#!/usr/bin/env bash
# ═══════════════════════════════════════════════════════════════════════════
#  LAMNA OS — Fresh Machine Bootstrapper (Target: CachyOS · 8GB RAM · i3-N)
# ═══════════════════════════════════════════════════════════════════════════
set -euo pipefail

SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="$HOME/.config/lamna"

echo "󱢺  LAMNA OS Bootstrapper — Target: 8 GB RAM / Intel Core i3-N"
echo "──────────────────────────────────────────────────────────────"

echo "==> 1/5 Instalando stack minimalista de Lamna..."
sudo pacman -S --needed --noconfirm \
  niri waybar foot fuzzel mako swaybg hyprlock hypridle \
  yazi lazygit btop neovim fastfetch starship cava \
  bat eza fd ripgrep fzf jq imagemagick \
  wl-clipboard grim slurp brightnessctl playerctl \
  networkmanager ttf-jetbrains-mono-nerd \
  rust base-devel wayland wayland-protocols
sudo pacman -S --needed --noconfirm awww 2>/dev/null || echo "   (instalá 'awww' a mano: paru -S awww)"

echo "==> 2/5 Copiando ~/.config/lamna y adaptando rutas a $HOME..."
if [ "$SRC_DIR" != "$DEST" ]; then
  mkdir -p "$DEST"
  cp -a "$SRC_DIR/." "$DEST/"
fi
find "$DEST" -type f \( -name '*.kdl' -o -name '*.jsonc' -o -name '*.css' -o -name '*.conf' -o -name '*.sh' \) \
  -exec sed -i "s|/home/[^/\"']*|$HOME|g" {} +

echo "==> 3/5 Enlazando CLI 'lamna' e integración Fish..."
mkdir -p "$HOME/.local/bin" "$HOME/.config/fish/conf.d"
echo "    Compilando lamna (Rust)..."
mkdir -p "$DEST/bin"
(cd "$DEST/rust" && cargo build --release)
install -m 755 "$DEST/rust/target/release/lamna" "$DEST/bin/lamna"
chmod +x "$DEST/scripts/"*.sh
touch "$DEST/niri/gamemode.kdl"
ln -sfn "$DEST/bin/lamna" "$HOME/.local/bin/lamna"

cat <<'FISH' > "$HOME/.config/fish/conf.d/lamna.fish"
if string match -q "*lamna*" "$STARSHIP_CONFIG"
    function fastfetch --wraps=fastfetch
        command fastfetch -c "$HOME/.config/lamna/fastfetch/config.jsonc" $argv
    end
    alias sonar="lamna sonar"
    alias frenzy="lamna frenzy toggle"
    alias temas="lamna theme list"
end
FISH

echo "==> 4/5 Registrando sesión Lamna en SDDM..."
sudo "$DEST/install-session.sh"

echo "==> 5/5 Generando tema inicial (pieta)..."
"$DEST/bin/lamna" theme set pieta

echo ""
echo "󱢺  LAMNA OS instalado. Elegí 'Lamna (Niri - Pieta)' en SDDM."
