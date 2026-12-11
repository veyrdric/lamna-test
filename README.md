# 󱢺 Lamna

Capa de escritorio liviana, terminal-first y con identidad de tiburón, sobre **CachyOS + Niri** (Wayland).
Pensada para equipos modestos (8 GB de RAM, Intel Core i3-N). Hecha a medida, con un CLI propio en Rust sin dependencias externas.

- Temas completos (Niri, Waybar, foot, fuzzel, mako, btop, starship) compatibles con `colors.toml`
- TUIs propias: `lamna audio`, `lamna wifi`, `lamna bluetooth`
- OSD de volumen/brillo, modo juego (`lamna frenzy`), monitor de RAM (`lamna sonar`)
- Estudios de fondos y temas con vista previa Sixel

## Instalación (CachyOS)

```bash
git clone git@github.com:veyrdric/lamna-test.git ~/.config/lamna
cd ~/.config/lamna && ./bootstrap-i3n.sh
```

Luego elegí la sesión **Lamna** en SDDM. Manual completo en [MANUAL.md](MANUAL.md).
