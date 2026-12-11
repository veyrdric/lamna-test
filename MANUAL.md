# 󱢺 LAMNA OS — Manual del Sistema

> **Silent. Pelagic. Zero fat.**
> Una distribución/capa de escritorio construida sobre **CachyOS + Niri (Rust)**, diseñada desde cero para equipos de **8 GB de RAM e Intel Core i3-N**, con flujo 100% orientado a terminal e identidad abisal/tiburón.

---

## 1. Filosofía y Personalidad (Por qué un tiburón pelágico)
Los tiburones de la familia *Lamnidae* (tiburón blanco, mako) evolucionaron durante 400 millones de años eliminando todo peso muerto: no tienen huesos pesados ni vejiga natatoria, navegan en aguas oscuras por electrorrecepción y nunca dejan de moverse.

**Lamna** aplica exactamente esa ingeniería al escritorio Linux:
- **Cero grasa (~150–265 MB de RAM todo el escritorio)**: sin Electron residente, sin Quickshell/Qt6 de 550 MB, `foot` en modo servidor (~15–30 MB), `fuzzel` (0 MB en reposo), `swaybg` con fondos optimizados a 1920×1200 (~16 MB).
- **Estética de aguas profundas**: blur reservado únicamente a las terminales (0% sobrecarga Vulkan en editores como Zed o juegos), tipografía limpia, prompt cuadrado con degradado y tiburón monocromo (`󱢺`), y tarjeta de sistema con el tiburón de *Jaws* en Braille.
- **Vocabulario propio**:
  - **`lamna sonar`** → Telemetría en vivo de RAM/CPU frente al presupuesto de 8 GB.
  - **`lamna frenzy`** → Modo Caza / Gaming (`Super + G`): apaga blur, sombras y animaciones al instante para exprimir cada FPS de la GPU integrada Intel UHD.
  - **`lamna theme`** → Motor de temas compatible con cualquier `colors.toml` del ecosistema.
  - **`lamna depth`** → Gestor y optimizador de fondos.
  - **`lamna hunt`** → Centro de control jerárquico (`Super + Alt + Space`).

---

## 2. El Comando Central (`lamna`)

Todo lo que hacés con atajos o menús se puede ejecutar desde la terminal (ideal para scripts o agentes de IA):

```bash
lamna                     # Muestra el banner y todos los comandos
lamna sonar               # Radar de RAM de cada proceso de Lamna vs presupuesto 8 GB
lamna frenzy toggle       # Activa/desactiva Modo Caza (Gaming: 0 blur, 0 sombras, 0 anim)
lamna theme list           # Lista temas instalados (pieta, lamna-abyss, abstract-black, inkypinky)
lamna theme set lamna-abyss # Cambia TODO el escritorio de tema en <1 segundo
lamna theme install <URL>  # Clona cualquier tema de GitHub, optimiza fondos y lo aplica
lamna depth               # Abre el selector de fondos (wallpapers)
lamna webapp add <N> <U>  # Crea una WebApp liviana sin bordes (0 MB Electron en reposo)
lamna about               # Abre la tarjeta Jaws / Fastfetch flotante
lamna hunt                # Abre el menú central de Lamna
```

Aliases rápidos en Fish dentro de Lamna: `sonar`, `frenzy`, `temas`.

---

## 3. Gramática de Atajos (4 Planos Lamna)

| Plano | Combinación | Propósito |
|---|---|---|
| **1. Sistema y Ventanas** | `Super + Tecla` | `Return` Terminal (`foot`) · `Space` Apps · `G` **Modo Frenzy (Gaming)** · `W` Cerrar · `F` Fullscreen · `M` Maximizar · `T` Flotante · `C` Centrar · `R` Ciclar ancho · `O` Overview · `,` / `.` Apilar/sacar · `H/J/K/L` Foco · `1..9` Workspaces · `F1` Guía de atajos · `Esc` Energía |
| **2. Aplicaciones (TUI-first)** | `Super + Shift + Tecla` | `B` Navegador · `F` Archivos TUI (`yazi`) · `G` Archivos GUI (`nautilus`) · `T` Monitor (`btop`) · `N` Neovim · `A` **Acerca de Lamna (Jaws)** · `S` Captura región · `H/J/K/L` Mover ventana · `Q` Salir a SDDM |
| **3. Paneles y Control** | `Super + Ctrl + Tecla` | `T` **Cambiar Tema** · `Space` **Cambiar Fondo (Depth)** · `G` Git TUI (`lazygit`) · `N` Redes (`nmtui`) · `A` Audio (`pavucontrol`) · `L` Bloquear (`hyprlock`) · `Flechas` Redimensionar ±10% · `S` Captura pantalla |
| **4. Menú Central y Monitores** | `Super + Alt + Tecla` | `Space` **Lamna Control Hub (`lamna hunt`)** · `H/L` Cambiar monitor · `S` Captura ventana |

---

## 4. Temas Incluidas (`~/.config/lamna/themes/`)

1. **`pieta`** *(por defecto)* — Mármol de Carrara + sombra obsidiana `#18191f` + herida carmesí `#c82d40` (esquinas `0px`).
2. **`lamna-abyss`** *(tema insignia de Lamna)* — Fosa abisal `#0a0e14` + acero pelágico `#131b24` + bioluminiscencia cian `#5ccfe6` (esquinas `2px`).
3. **`abstract-black`** — Negro neutro real `#0b0b0b` + luz de luna `#8fb4de` (esquinas `12px`).
4. **`inkypinky`** — Tinta índigo `#13131d` + rosa ceniza `#ea90a8` / `#7c7ca8` (esquinas `2px`).

Cada cambio de tema actualiza de una sola vez: **Niri**, **Waybar** (incluyendo el tintado del logo superior izquierdo), **`foot`**, **`kitty`**, **`fuzzel`**, **`mako`**, **`btop`**, **`starship`** (degradado cuadrado automático), **`hyprlock`** y **`fastfetch`**.

---

## 5. Instalación Portable en la PC Nueva (8 GB RAM + Core i3-N)

1. Copiá o cloná la carpeta `~/.config/lamna` a la PC nueva con CachyOS.
2. Ejecutá:
   ```bash
   ~/.config/lamna/bootstrap-i3n.sh
   ```
3. Cerrá sesión y elegí **`Lamna (Niri - Pieta)`** en SDDM.
