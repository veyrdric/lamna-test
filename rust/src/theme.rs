use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/veyrdric".to_string()))
}

pub fn lamna_root() -> PathBuf {
    home_dir().join(".config/lamna")
}

/// Lightweight TOML key=value parser for colors.toml and lamna.toml.
pub fn parse_simple_toml(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            let mut val = v.trim();
            if let Some(stripped) = val.strip_prefix('"') {
                if let Some(end_q) = stripped.find('"') {
                    val = &stripped[..end_q];
                }
            } else if let Some(hash_idx) = val.find('#') {
                if hash_idx > 0 {
                    val = val[..hash_idx].trim();
                }
            }
            map.insert(key, val.trim_matches('"').trim().to_string());
        }
    }
    map
}

pub fn norm_hex(val: Option<&String>, fallback: &str) -> String {
    if let Some(v) = val {
        let s = v.trim();
        if s.starts_with('#') && (s.len() == 7 || s.len() == 9) {
            return s[..7].to_lowercase();
        }
    }
    fallback.to_string()
}

pub fn hex_to_rgb(h: &str) -> (u8, u8, u8) {
    let s = h.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(136);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(136);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(136);
        (r, g, b)
    } else {
        (136, 136, 136)
    }
}

pub fn mix(c1: &str, c2: &str, t: f32) -> String {
    let (r1, g1, b1) = hex_to_rgb(c1);
    let (r2, g2, b2) = hex_to_rgb(c2);
    let r = (r1 as f32 * (1.0 - t) + r2 as f32 * t).round().clamp(0.0, 255.0) as u8;
    let g = (g1 as f32 * (1.0 - t) + g2 as f32 * t).round().clamp(0.0, 255.0) as u8;
    let b = (b1 as f32 * (1.0 - t) + b2 as f32 * t).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

pub fn rgba_str(h: &str, a: f32) -> String {
    let (r, g, b) = hex_to_rgb(h);
    format!("rgba({}, {}, {}, {:.2})", r, g, b, a)
}

pub fn hex_alpha(h: &str, a: f32) -> String {
    let alpha = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("{}{:02x}", h.trim_start_matches('#'), alpha)
}

pub fn list_theme_wallpapers(tdir: &Path) -> Vec<PathBuf> {
    let bg_dir = tdir.join("backgrounds");
    let mut bgs = Vec::new();
    if let Ok(rd) = fs::read_dir(&bg_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                let e = ext.to_lowercase();
                if matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                    bgs.push(p);
                }
            }
        }
    }
    bgs.sort();
    bgs
}

pub fn apply_theme(slug: &str) -> Result<(), String> {
    let root = lamna_root();
    let tdir = root.join("themes").join(slug);
    let colors_file = tdir.join("colors.toml");
    if !colors_file.exists() {
        return Err(format!("El tema '{}' no tiene colors.toml en {:?}", slug, colors_file));
    }

    let c = parse_simple_toml(&fs::read_to_string(&colors_file).map_err(|e| e.to_string())?);
    let meta_file = tdir.join("lamna.toml");
    let meta = if meta_file.exists() {
        parse_simple_toml(&fs::read_to_string(&meta_file).unwrap_or_default())
    } else {
        HashMap::new()
    };

    let title = meta
        .get("name")
        .cloned()
        .unwrap_or_else(|| slug.replace('-', " "));
    let radius: i32 = meta.get("corner_radius").and_then(|v| v.parse().ok()).unwrap_or(2);
    let bwidth: i32 = meta.get("border_width").and_then(|v| v.parse().ok()).unwrap_or(1);
    let blur_passes: i32 = meta.get("blur_passes").and_then(|v| v.parse().ok()).unwrap_or(2);
    let foot_alpha: f32 = meta.get("foot_alpha").and_then(|v| v.parse().ok()).unwrap_or(0.90);
    let waybar_alpha: f32 = meta.get("waybar_alpha").and_then(|v| v.parse().ok()).unwrap_or(0.88);

    let bg = norm_hex(c.get("background"), "#18191f");
    let bg_dark = norm_hex(c.get("dark_background"), &mix(&bg, "#000000", 0.25));
    let bg_darker = norm_hex(c.get("darker_background"), &mix(&bg, "#000000", 0.45));
    let bg_light = norm_hex(c.get("lighter_background"), &mix(&bg, "#ffffff", 0.07));
    let fg = norm_hex(c.get("foreground"), "#cfd0d4");
    let fg_bright = norm_hex(
        c.get("bright_foreground").or_else(|| c.get("light_foreground")),
        "#eeeff1",
    );
    let muted = norm_hex(c.get("muted"), &mix(&fg, &bg, 0.55));
    let sel = norm_hex(c.get("selection"), &mix(&bg_light, &fg, 0.12));
    let accent = norm_hex(c.get("accent"), "#c82d40");

    let ansi = [
        norm_hex(c.get("color0"), &bg_dark),
        norm_hex(c.get("color1").or_else(|| c.get("red")), &accent),
        norm_hex(c.get("color2").or_else(|| c.get("green")), "#66c2a5"),
        norm_hex(c.get("color3").or_else(|| c.get("yellow")), "#e0b86c"),
        norm_hex(c.get("color4").or_else(|| c.get("blue")), "#6ca4e0"),
        norm_hex(c.get("color5").or_else(|| c.get("magenta")), "#9d86d6"),
        norm_hex(c.get("color6").or_else(|| c.get("cyan")), "#5ccfe6"),
        norm_hex(c.get("color7"), &fg),
        norm_hex(c.get("color8"), &muted),
        norm_hex(
            c.get("color9").or_else(|| c.get("bright_red")).or_else(|| c.get("red")),
            &mix(&accent, "#ffffff", 0.18),
        ),
        norm_hex(c.get("color10").or_else(|| c.get("bright_green")).or_else(|| c.get("green")), "#82d9bd"),
        norm_hex(c.get("color11").or_else(|| c.get("bright_yellow")).or_else(|| c.get("yellow")), "#f0cc84"),
        norm_hex(c.get("color12").or_else(|| c.get("bright_blue")).or_else(|| c.get("blue")), "#8cbbf0"),
        norm_hex(c.get("color13").or_else(|| c.get("bright_magenta")).or_else(|| c.get("magenta")), "#b6a3e6"),
        norm_hex(c.get("color14").or_else(|| c.get("bright_cyan")).or_else(|| c.get("cyan")), "#85e0f2"),
        norm_hex(c.get("color15"), &fg_bright),
    ];

    let bgs = list_theme_wallpapers(&tdir);
    let wp = bgs
        .first()
        .cloned()
        .unwrap_or_else(|| root.join("backgrounds/pieta_optimized.jpg"));

    let _ = fs::create_dir_all(root.join("state"));
    let _ = fs::write(root.join(".current-bg"), format!("{}\n", wp.display()));
    let _ = fs::write(root.join("state/current-theme"), format!("{}\n", slug));

    // 1. Niri theme.kdl + custom Pelagic Sonar & Abyssal Submerge GLSL shaders
    let (ar, ag, ab) = hex_to_rgb(&accent);
    let (br, bg_c, bb) = hex_to_rgb(&bg_darker);
    let (ar_f, ag_f, ab_f) = (ar as f32 / 255.0, ag as f32 / 255.0, ab as f32 / 255.0);
    let (br_f, bg_f, bb_f) = (br as f32 / 255.0, bg_c as f32 / 255.0, bb as f32 / 255.0);

    let niri_kdl = format!(
        r#"// Generated by Lamna Rust Engine — {title} ({slug})
blur {{
    on
    passes {blur_passes}
    offset 3.0
    noise 0.01
    saturation 1.0
}}

animations {{
    workspace-switch         {{ spring damping-ratio=0.96 stiffness=460 epsilon=0.0001; }}
    horizontal-view-movement {{ spring damping-ratio=0.96 stiffness=480 epsilon=0.0001; }}
    window-movement          {{ spring damping-ratio=0.96 stiffness=500 epsilon=0.0001; }}
    window-resize            {{ spring damping-ratio=0.96 stiffness=540 epsilon=0.0001; }}
    overview-open-close      {{ spring damping-ratio=0.96 stiffness=500 epsilon=0.0001; }}

    window-open {{
        duration-ms 330
        curve "linear"
        custom-shader r"
            float lamna_hash(vec2 p) {{
                p = fract(p * vec2(127.1, 311.7));
                p += dot(p, p + 34.23);
                return fract(p.x * p.y);
            }}
            float lamna_noise(vec2 p) {{
                vec2 i = floor(p);
                vec2 f = fract(p);
                f = f * f * (3.0 - 2.0 * f);
                return mix(
                    mix(lamna_hash(i), lamna_hash(i + vec2(1.0, 0.0)), f.x),
                    mix(lamna_hash(i + vec2(0.0, 1.0)), lamna_hash(i + vec2(1.0, 1.0)), f.x),
                    f.y
                );
            }}
            vec4 open_color(vec3 coords_geo, vec3 size_geo) {{
                float t = niri_clamped_progress;
                float p = 1.0 - pow(1.0 - t, 2.6);
                float s = 0.93 + 0.07 * p;
                vec2 uv = (coords_geo.xy - 0.5) / s + 0.5;
                if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return vec4(0.0);
                float m = max(size_geo.x, size_geo.y);
                vec2 q = (uv - 0.5) * size_geo.xy / m;
                float d = length(q) * 1.65;
                float r = p * 1.28;
                float n = (lamna_noise(uv * 9.0 + vec2(t * 2.5, -t * 1.8)) - 0.5) * 0.14;
                float edge = d + n;
                float ring = smoothstep(r - 0.24, r - 0.05, edge) * (1.0 - smoothstep(r - 0.05, r + 0.02, edge));
                vec2 dir = normalize(q + vec2(0.0001));
                vec2 warped = clamp(uv + dir * ring * 0.018 * (1.0 - p), 0.0, 1.0);
                vec3 coords_tex = niri_geo_to_tex * vec3(warped, 1.0);
                vec4 color = texture2D(niri_tex, coords_tex.st);
                float mask = 1.0 - smoothstep(r - 0.09, r + 0.02, edge);
                vec3 sonar = vec3({ar_f:.3}, {ag_f:.3}, {ab_f:.3});
                color.rgb = mix(color.rgb, sonar * color.a, ring * 0.72 * (1.0 - p * 0.65));
                return color * mask;
            }}
        "
    }}

    window-close {{
        duration-ms 240
        curve "linear"
        custom-shader r"
            float lamna_hash(vec2 p) {{
                p = fract(p * vec2(127.1, 311.7));
                p += dot(p, p + 34.23);
                return fract(p.x * p.y);
            }}
            float lamna_noise(vec2 p) {{
                vec2 i = floor(p);
                vec2 f = fract(p);
                f = f * f * (3.0 - 2.0 * f);
                return mix(
                    mix(lamna_hash(i), lamna_hash(i + vec2(1.0, 0.0)), f.x),
                    mix(lamna_hash(i + vec2(0.0, 1.0)), lamna_hash(i + vec2(1.0, 1.0)), f.x),
                    f.y
                );
            }}
            vec4 close_color(vec3 coords_geo, vec3 size_geo) {{
                float t = niri_clamped_progress;
                float p = pow(t, 1.5);
                float s = 1.0 - 0.04 * p;
                vec2 uv = (coords_geo.xy - 0.5) / s + 0.5;
                if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return vec4(0.0);
                float sweep = (uv.x * 0.45 + uv.y * 0.75);
                float wave = (lamna_noise(uv * 8.0 + vec2(0.0, t * 3.0)) - 0.5) * 0.16;
                float front = 1.15 - p * 1.45;
                float edge = sweep + wave;
                float mask = 1.0 - smoothstep(front - 0.12, front + 0.03, edge);
                float crest = smoothstep(front - 0.22, front - 0.04, edge) * mask;
                vec3 coords_tex = niri_geo_to_tex * vec3(uv, 1.0);
                vec4 color = texture2D(niri_tex, coords_tex.st);
                vec3 abyss = vec3({br_f:.3}, {bg_f:.3}, {bb_f:.3});
                vec3 sonar = vec3({ar_f:.3}, {ag_f:.3}, {ab_f:.3});
                color.rgb = mix(color.rgb, abyss * color.a, p * 0.55);
                color.rgb = mix(color.rgb, sonar * color.a, crest * 0.55);
                return color * mask;
            }}
        "
    }}
}}

layout {{
    border {{
        on
        width {bwidth}
        active-color "{accent}ee"
        inactive-color "{bg_light}aa"
        urgent-color "{}"
    }}
    tab-indicator {{
        active-color "{accent}"
        inactive-color "{bg_light}"
        urgent-color "{}"
    }}
    insert-hint {{
        color "{accent}55"
    }}
}}

window-rule {{
    geometry-corner-radius {radius}
    clip-to-geometry true
}}
"#,
        ansi[1], ansi[1]
    );
    fs::write(root.join("niri/theme.kdl"), niri_kdl).map_err(|e| e.to_string())?;

    let gm = root.join("niri/gamemode.kdl");
    if !gm.exists() {
        let _ = fs::write(&gm, "// Game Mode: off\n");
    }

    // 2. Waybar theme.css + tint Shark Fin SVG emblem
    let waybar_css = format!(
        "/* Generated by Lamna Rust Engine — {title} */\n\
         @define-color bg {bg};\n\
         @define-color bg_bar alpha({bg}, {waybar_alpha:.2});\n\
         @define-color bg_dark {bg_dark};\n\
         @define-color bg_light {bg_light};\n\
         @define-color fg {fg};\n\
         @define-color fg_bright {fg_bright};\n\
         @define-color muted {muted};\n\
         @define-color accent {accent};\n\
         @define-color alert {};\n",
        ansi[1]
    );
    fs::write(root.join("waybar/theme.css"), waybar_css).map_err(|e| e.to_string())?;

    let fin_svg = root.join("assets/lamna-fin.svg");
    if fin_svg.exists() {
        for (fname, col) in [("cachy-white.png", &fg_bright), ("cachy-crimson.png", &accent)] {
            let _ = Command::new("magick")
                .args([
                    "-background", "none", "-density", "256",
                    fin_svg.to_str().unwrap_or(""),
                    "-resize", "32x32", "-alpha", "extract",
                    "-background", col, "-alpha", "shape",
                    root.join("waybar").join(fname).to_str().unwrap_or(""),
                ])
                .output();
        }
    }

    // 3. Foot foot.ini
    let foot_ini = format!(
        "# Generated by Lamna Rust Engine — {title}\n\
         [main]\n\
         font=JetBrainsMono Nerd Font:size=10.5\n\
         font-bold=JetBrainsMono Nerd Font:style=Bold:size=10.5\n\
         font-italic=JetBrainsMono Nerd Font:style=Italic:size=10.5\n\
         dpi-aware=yes\n\
         pad=16x14 center\n\
         box-drawings-uses-font-glyphs=yes\n\
         bold-text-in-bright=no\n\n\
         [scrollback]\nlines=5000\n\n\
         [cursor]\nstyle=block\nblink=yes\nblink-rate=500\n\n\
         [colors-dark]\n\
         blur=yes\n\
         alpha={foot_alpha:.2}\n\
         background={}\n\
         foreground={}\n\
         cursor={} {}\n\
         selection-foreground={}\n\
         selection-background={}\n\
         regular0={}\nregular1={}\nregular2={}\nregular3={}\nregular4={}\nregular5={}\nregular6={}\nregular7={}\n\
         bright0={}\nbright1={}\nbright2={}\nbright3={}\nbright4={}\nbright5={}\nbright6={}\nbright7={}\n",
        bg.trim_start_matches('#'),
        fg.trim_start_matches('#'),
        bg.trim_start_matches('#'),
        accent.trim_start_matches('#'),
        fg_bright.trim_start_matches('#'),
        sel.trim_start_matches('#'),
        ansi[0].trim_start_matches('#'),
        ansi[1].trim_start_matches('#'),
        ansi[2].trim_start_matches('#'),
        ansi[3].trim_start_matches('#'),
        ansi[4].trim_start_matches('#'),
        ansi[5].trim_start_matches('#'),
        ansi[6].trim_start_matches('#'),
        ansi[7].trim_start_matches('#'),
        ansi[8].trim_start_matches('#'),
        ansi[9].trim_start_matches('#'),
        ansi[10].trim_start_matches('#'),
        ansi[11].trim_start_matches('#'),
        ansi[12].trim_start_matches('#'),
        ansi[13].trim_start_matches('#'),
        ansi[14].trim_start_matches('#'),
        ansi[15].trim_start_matches('#'),
    );
    fs::write(root.join("foot/foot.ini"), foot_ini).map_err(|e| e.to_string())?;

    // 4. Kitty
    let mut ansi_k = String::new();
    for (i, col) in ansi.iter().enumerate() {
        ansi_k.push_str(&format!("color{:<2} {}\n", i, col));
    }
    let kitty_conf = format!(
        "# Generated by Lamna Rust Engine — {title}\n\
         font_family             JetBrainsMono Nerd Font\n\
         bold_font               JetBrainsMono Nerd Font Bold\n\
         italic_font             JetBrainsMono Nerd Font Italic\n\
         font_size               11.0\n\
         window_padding_width    12 14\n\
         placement_strategy      center\n\
         confirm_os_window_close 0\n\
         enable_audio_bell       no\n\
         remember_window_size    no\n\
         background_opacity      {foot_alpha:.2}\n\
         background_blur         1\n\
         dynamic_background_opacity yes\n\
         foreground              {fg}\n\
         background              {bg}\n\
         selection_foreground    {fg_bright}\n\
         selection_background    {sel}\n\
         cursor                  {accent}\n\
         cursor_text_color       {bg}\n\
         active_border_color     {accent}\n\
         inactive_border_color   {bg_light}\n\
         {ansi_k}"
    );
    let _ = fs::write(root.join("kitty/kitty.conf"), kitty_conf);

    // 5. Fuzzel
    let f_rad = if radius > 0 { radius.min(6) } else { 2 };
    let fuzzel_ini = format!(
        "[main]\n\
         font=JetBrainsMono Nerd Font:size=10.5\n\
         dpi-aware=yes\n\
         use-bold=yes\n\
         prompt=\"     \"\n\
         placeholder=Buscar aplicaciones...\n\
         icons-enabled=no\n\
         fields=name,generic,comment,categories\n\
         width=38\nlines=8\nline-height=28\nhorizontal-pad=24\nvertical-pad=20\ninner-pad=12\n\
         show-actions=no\nexit-on-keyboard-focus-loss=yes\n\n\
         [colors]\n\
         background={}\ntext={}\nprompt={}\nplaceholder={}\ninput={}\nmatch={}\n\
         selection={}\nselection-text={}\nselection-match={}\ncounter={}\nborder={}\n\n\
         [border]\nwidth=1\nradius={f_rad}\nselection-radius={}\n",
        hex_alpha(&bg_dark, 0.93),
        hex_alpha(&fg, 1.0),
        hex_alpha(&accent, 1.0),
        hex_alpha(&muted, 1.0),
        hex_alpha(&fg_bright, 1.0),
        hex_alpha(&accent, 1.0),
        hex_alpha(&bg_light, 1.0),
        hex_alpha(&fg_bright, 1.0),
        hex_alpha(&ansi[9], 1.0),
        hex_alpha(&muted, 1.0),
        hex_alpha(&accent, 0.85),
        (f_rad - 1).max(0)
    );
    let _ = fs::write(root.join("fuzzel/fuzzel.ini"), fuzzel_ini);

    // 6. Mako
    let mako_cfg = format!(
        "text-color={fg}\nborder-color={accent}\nbackground-color={bg}\n\
         width=400\nheight=110\npadding=12\nborder-size={bwidth}\nborder-radius={}\n\
         font=JetBrainsMono Nerd Font 10\nanchor=top-right\nouter-margin=16\ndefault-timeout=5000\nmax-icon-size=32\n\n\
         [app-name=lamna-osd]\nanchor=bottom-center\nwidth=280\nheight=64\nouter-margin=0,0,72,0\n\
         default-timeout=1200\ntext-alignment=center\nprogress-color=over {accent}44\n",
        radius.min(8)
    );
    let _ = fs::write(root.join("mako/config"), mako_cfg);

    // 7. btop
    let btop_theme = format!(
        "# Generated by Lamna Rust Engine — {title}\n\
         theme[main_bg]=\"{bg}\"\ntheme[main_fg]=\"{fg}\"\ntheme[title]=\"{fg_bright}\"\n\
         theme[hi_fg]=\"{accent}\"\ntheme[selected_bg]=\"{sel}\"\ntheme[selected_fg]=\"{fg_bright}\"\n\
         theme[inactive_fg]=\"{muted}\"\ntheme[graph_text]=\"{fg}\"\ntheme[meter_bg]=\"{bg_light}\"\n\
         theme[proc_misc]=\"{}\"\ntheme[cpu_box]=\"{muted}\"\ntheme[mem_box]=\"{muted}\"\n\
         theme[net_box]=\"{muted}\"\ntheme[proc_box]=\"{accent}\"\ntheme[div_line]=\"{sel}\"\n\
         theme[temp_start]=\"{}\"\ntheme[temp_mid]=\"{}\"\ntheme[temp_end]=\"{}\"\n\
         theme[cpu_start]=\"{}\"\ntheme[cpu_mid]=\"{fg}\"\ntheme[cpu_end]=\"{accent}\"\n\
         theme[free_start]=\"{muted}\"\ntheme[free_mid]=\"{fg}\"\ntheme[free_end]=\"{fg_bright}\"\n\
         theme[cached_start]=\"{muted}\"\ntheme[cached_mid]=\"{}\"\ntheme[cached_end]=\"{}\"\n\
         theme[available_start]=\"{}\"\ntheme[available_mid]=\"{}\"\ntheme[available_end]=\"{fg_bright}\"\n\
         theme[used_start]=\"{}\"\ntheme[used_mid]=\"{accent}\"\ntheme[used_end]=\"{}\"\n\
         theme[download_start]=\"{}\"\ntheme[download_mid]=\"{}\"\ntheme[download_end]=\"{accent}\"\n\
         theme[upload_start]=\"{muted}\"\ntheme[upload_mid]=\"{}\"\ntheme[upload_end]=\"{}\"\n\
         theme[process_start]=\"{}\"\ntheme[process_mid]=\"{fg}\"\ntheme[process_end]=\"{accent}\"\n",
        ansi[6], ansi[2], ansi[3], ansi[1], ansi[4], ansi[4], ansi[6], ansi[2], ansi[6],
        ansi[5], ansi[1], ansi[4], ansi[6], ansi[5], ansi[1], ansi[4]
    );
    let _ = fs::write(root.join("btop/themes/lamna-current.theme"), btop_theme);
    let _ = fs::write(
        root.join("btop/btop.conf"),
        format!(
            "color_theme = \"lamna-current\"\ntheme_background = False\ntruecolor = True\n\
             rounded_corners = {}\ngraph_symbol = \"braille\"\nupdate_ms = 1500\nproc_sorting = \"cpu lazy\"\n",
            if radius >= 6 { "True" } else { "False" }
        ),
    );

    // 8. Starship square shark-gradient prompt
    let g1 = accent.clone();
    let g2 = mix(&accent, &bg_dark, 0.48);
    let g3 = sel.clone();
    let g4 = bg_light.clone();
    let lum = (0.299 * ar as f32 + 0.587 * ag as f32 + 0.114 * ab as f32) / 255.0;
    let badge_fg = if lum > 0.52 { &bg_darker } else { &fg_bright };
    let fg_slate = mix(&fg, &muted, 0.4);

    let starship = format!(
        "# Generated by Lamna Rust Engine — {title}\n\
         palette = \"lamna\"\n\
         add_newline = true\n\
         command_timeout = 300\n\n\
         format = \"\"\"\n\
         [ \u{f18ba} ](bold fg:{badge_fg} bg:g1)[▓](fg:g1 bg:g2)$directory[▓](fg:g2 bg:g3)$git_branch$git_status[▓](fg:g3 bg:g4)$time[▓▒░](fg:g4)$cmd_duration\n\n\
         $character\"\"\"\n\n\
         [palettes.lamna]\n\
         g1       = \"{g1}\"\ng2       = \"{g2}\"\ng3       = \"{g3}\"\ng4       = \"{g4}\"\n\
         fg_hi    = \"{fg_bright}\"\nfg_main  = \"{fg}\"\nfg_slate = \"{fg_slate}\"\n\
         muted    = \"{muted}\"\nalert    = \"{}\"\n\n\
         [character]\n\
         success_symbol = \"[❯](bold g1) \"\n\
         error_symbol = \"[❯](bold alert) \"\n\
         vimcmd_symbol = \"[❮](bold fg_hi) \"\n\n\
         [directory]\n\
         style = \"bold fg:fg_hi bg:g2\"\n\
         read_only = \" \"\n\
         read_only_style = \"fg:fg_hi bg:g2\"\n\
         truncation_length = 3\n\
         truncation_symbol = \"…/\"\n\
         format = \"[ $path]($style)[$read_only]($read_only_style)[ ]($style)\"\n\n\
         [git_branch]\n\
         symbol = \" \"\n\
         style = \"fg:fg_main bg:g3\"\n\
         format = \"[ $symbol$branch ]($style)\"\n\n\
         [git_status]\n\
         style = \"bold fg:alert bg:g3\"\n\
         format = \"([$all_status$ahead_behind ]($style))\"\n\n\
         [time]\n\
         disabled = false\n\
         time_format = \"%H:%M\"\n\
         style = \"fg:fg_slate bg:g4\"\n\
         format = \"[ $time ]($style)\"\n\n\
         [cmd_duration]\n\
         min_time = 2000\n\
         style = \"muted\"\n\
         format = \" [$duration]($style)\"\n",
        ansi[1]
    );
    let _ = fs::write(root.join("starship/starship.toml"), starship);

    // 9. Hyprlock
    let hyprlock = format!(
        "background {{\n    monitor =\n    path = {}\n    blur_passes = 3\n    blur_size = 6\n    brightness = 0.6\n}}\n\
         label {{\n    monitor =\n    text = \u{f18ba}  L A M N A\n    color = {}\n    font_size = 14\n    font_family = JetBrainsMono Nerd Font\n    position = 0, 195\n    halign = center\n    valign = center\n}}\n\
         label {{\n    monitor =\n    text = $TIME\n    color = {}\n    font_size = 64\n    font_family = JetBrainsMono Nerd Font\n    position = 0, 120\n    halign = center\n    valign = center\n}}\n\
         input-field {{\n    monitor =\n    size = 260, 46\n    outline_thickness = {bwidth}\n    dots_size = 0.25\n    dots_spacing = 0.25\n\
             outer_color = {}\n    inner_color = {}\n    font_color = {}\n    check_color = {}\n    fail_color = {}\n\
             placeholder_text = <i>Lamna...</i>\n    fade_on_empty = false\n    rounding = {}\n    position = 0, -20\n    halign = center\n    valign = center\n}}\n",
        wp.display(),
        rgba_str(&accent, 0.90),
        rgba_str(&fg_bright, 0.95),
        rgba_str(&accent, 0.95),
        rgba_str(&bg, 0.80),
        rgba_str(&fg, 1.0),
        rgba_str(&muted, 1.0),
        rgba_str(&ansi[1], 1.0),
        radius.min(10)
    );
    let _ = fs::write(root.join("hyprlock/hyprlock.conf"), hyprlock);

    // 10. Dynamic OSC 4/10/11/12 live-reload sequence for open foot terminals (zero window closes!)
    let alpha_pct = (foot_alpha * 100.0).round().clamp(10.0, 100.0) as u32;
    let mut osc = format!(
        "\x1b]10;{fg}\x1b\\\x1b]11;[{alpha_pct}]{bg}\x1b\\\x1b]12;{accent}\x1b\\"
    );
    for (i, col) in ansi.iter().enumerate() {
        osc.push_str(&format!("\x1b]4;{i};{col}\x1b\\"));
    }
    let _ = fs::write(root.join("state/osc-palette.seq"), osc);

    println!("[lamna-rust] Tema '{}' ({}) compilada con éxito.", title, slug);
    Ok(())
}
