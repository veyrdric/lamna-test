use crate::theme::{apply_theme, home_dir, lamna_root};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

const SHARK: &str = "\u{f18ba}";
const FIN: &str = "\u{f1673}";

pub fn current_theme() -> String {
    fs::read_to_string(lamna_root().join("state/current-theme"))
        .unwrap_or_else(|_| "pieta".to_string())
        .trim()
        .to_string()
}

pub fn frenzy_state() -> String {
    fs::read_to_string(lamna_root().join("state/frenzy"))
        .unwrap_or_else(|_| "off".to_string())
        .trim()
        .to_string()
}

pub fn reload_stack() {
    let root = lamna_root();
    let _ = Command::new("niri").args(["msg", "action", "load-config-file"]).output();
    let _ = Command::new(root.join("scripts/start-wallpaper.sh")).spawn();
    let _ = Command::new("pkill").args(["-x", "mako"]).output();
    let _ = Command::new("niri")
        .args([
            "msg", "action", "spawn", "--", "mako", "-c",
            root.join("mako/config").to_str().unwrap_or(""),
        ])
        .output();
    let _ = Command::new("pkill").args(["-x", "waybar"]).output();
    let _ = Command::new("niri")
        .args([
            "msg", "action", "spawn", "--", "waybar",
            "-c", root.join("waybar/config.jsonc").to_str().unwrap_or(""),
            "-s", root.join("waybar/style.css").to_str().unwrap_or(""),
        ])
        .output();

    // Live-recolor all open terminals via OSC 4/10/11/12 without EVER killing foot --server!
    if let Ok(osc) = fs::read(root.join("state/osc-palette.seq")) {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        let my_uid = fs::metadata(&root).map(|m| m.uid()).unwrap_or(1000);
        if let Ok(rd) = fs::read_dir("/dev/pts") {
            for entry in rd.flatten() {
                let name = entry.file_name();
                if !name.to_string_lossy().chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let p = entry.path();
                if fs::metadata(&p).map(|m| m.uid() == my_uid).unwrap_or(false) {
                    if let Ok(mut f) = fs::OpenOptions::new().write(true).custom_flags(0o4000).open(&p) {
                        let _ = f.write_all(&osc);
                    }
                }
            }
        }
    }
    let _ = Command::new("pkill").args(["-USR1", "kitty"]).output();
}

/// Pure Rust /proc Sonar RAM telemetry (zero ps/awk subprocesses).
pub fn cmd_sonar() {
    let root = lamna_root();
    let theme = current_theme();
    let frenzy = frenzy_state();
    let wp = fs::read_to_string(root.join(".current-bg"))
        .ok()
        .and_then(|s| {
            std::path::Path::new(s.trim())
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "default".to_string());

    let targets = ["niri", "waybar", "foot", "lamna", "ffmpeg", "awww-daemon", "swaybg", "mako", "hypridle"];
    let mut rows: Vec<(String, f64)> = Vec::new();
    let page_kb = 4.0_f64;

    if let Ok(rd) = fs::read_dir("/proc") {
        for entry in rd.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if !s.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let p = entry.path();
            if let Ok(comm) = fs::read_to_string(p.join("comm")) {
                let cname = comm.trim();
                if targets.contains(&cname) {
                    if let Ok(statm) = fs::read_to_string(p.join("statm")) {
                        if let Some(res_pages) = statm.split_whitespace().nth(1) {
                            if let Ok(pages) = res_pages.parse::<f64>() {
                                let mb = (pages * page_kb) / 1024.0;
                                rows.push((cname.to_string(), mb));
                            }
                        }
                    }
                }
            }
        }
    }
    rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let total_mb: f64 = rows.iter().map(|r| r.1).sum();

    // Parse /proc/meminfo
    let (mut mem_total_kb, mut mem_avail_kb) = (0u64, 0u64);
    if let Ok(mi) = fs::read_to_string("/proc/meminfo") {
        for line in mi.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                mem_total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                mem_avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
    }
    let used_sys_mb = mem_total_kb.saturating_sub(mem_avail_kb) / 1024;
    let total_sys_mb = mem_total_kb / 1024;
    let pct = if total_sys_mb > 0 { (used_sys_mb * 100) / total_sys_mb } else { 0 };

    println!("\n  \x1b[1;31m{SHARK} LAMNA SONAR\x1b[0m \x1b[90m── Telemetría (Target: 8 GB RAM / Core i3-N)\x1b[0m");
    println!("  \x1b[90m─────────────────────────────────────────────────────────────────\x1b[0m");
    println!("  \x1b[1;37mTema activo:\x1b[0m  {theme}");
    println!("  \x1b[1;37mModo Frenzy (Game):\x1b[0m  {frenzy}");
    println!("  \x1b[1;37mFondo (Depth):\x1b[0m       {wp}");
    println!("  \x1b[90m─────────────────────────────────────────────────────────────────\x1b[0m");
    println!("  \x1b[90m{:<20} {:>12}\x1b[0m", "COMPONENTE", "RAM (MB)");
    for (c, mb) in &rows {
        println!("  {:<20} {:>9.1} MB", c, mb);
    }
    println!("  \x1b[90m─────────────────────────────────────────────────────────────────\x1b[0m");
    let badge = if total_mb < 280.0 { "ÓPTIMO (<280 MB budget)" } else { "ALTO" };
    println!("  \x1b[1;37mEscritorio Lamna:\x1b[0m  \x1b[1;31m{:.1} MB\x1b[0m  ({})", total_mb, badge);
    println!("  \x1b[1;37mRAM Sistema Total:\x1b[0m {} MB usados / {} MB totales ({}%)\n", used_sys_mb, total_sys_mb, pct);
}

pub fn cmd_frenzy(action: &str) {
    let root = lamna_root();
    let cur = frenzy_state();
    if action == "status" {
        if cur == "on" {
            println!("{{\"text\":\"{SHARK} FRENZY\",\"class\":\"active\",\"tooltip\":\"Modo Frenzy activo (0 blur / 0 animaciones — clic o Super+G para salir)\"}}");
        } else {
            println!("{{\"text\":\"\",\"class\":\"inactive\",\"tooltip\":\"\"}}");
        }
        return;
    }

    let next = match action {
        "on" => "on",
        "off" => "off",
        _ => if cur == "on" { "off" } else { "on" },
    };

    let _ = fs::create_dir_all(root.join("state"));
    if next == "on" {
        let _ = fs::write(
            root.join("niri/gamemode.kdl"),
            "// Lamna Frenzy Mode: ON\nblur { off }\nanimations { off }\nlayout { gaps 0; shadow { off } }\n",
        );
        let _ = fs::write(root.join("state/frenzy"), "on\n");
        let _ = Command::new("niri").args(["msg", "action", "load-config-file"]).output();
        let _ = Command::new("pkill").args(["-RTMIN+9", "waybar"]).output();
        let _ = Command::new("notify-send")
            .args([&format!("{SHARK} Modo Frenzy ACTIVADO"), "Blur, sombras y animaciones apagados para máximo FPS."])
            .spawn();
    } else {
        let _ = fs::write(root.join("niri/gamemode.kdl"), "// Lamna Frenzy Mode: OFF\n");
        let _ = fs::write(root.join("state/frenzy"), "off\n");
        let _ = Command::new("niri").args(["msg", "action", "load-config-file"]).output();
        let _ = Command::new("pkill").args(["-RTMIN+9", "waybar"]).output();
        let _ = Command::new("notify-send")
            .args([&format!("{SHARK} Modo Frenzy DESACTIVADO"), "Estética completa y shaders Sonar restaurados."])
            .spawn();
    }
}

pub fn dmenu(prompt: &str, placeholder: &str, width: u32, lines: u32, items: &[&str]) -> Option<String> {
    let conf = lamna_root().join("fuzzel/fuzzel.ini");
    let mut child = Command::new("fuzzel")
        .args([
            "--dmenu",
            "--config", conf.to_str().unwrap_or(""),
            "--no-icons",
            "--width", &width.to_string(),
            "--lines", &lines.to_string(),
            "--prompt", &format!("  {prompt}   "),
            "--placeholder", placeholder,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(items.join("\n").as_bytes());
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub fn cmd_skin(args: &[String]) {
    let root = lamna_root();
    let sub = args.first().map(|s| s.as_str()).unwrap_or("list");
    match sub {
        "list" => {
            let cur = current_theme();
            if let Ok(rd) = fs::read_dir(root.join("themes")) {
                let mut slugs: Vec<String> = rd
                    .flatten()
                    .filter(|e| e.path().join("colors.toml").exists())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect();
                slugs.sort();
                for s in slugs {
                    if s == cur {
                        println!("* {s} (activo)");
                    } else {
                        println!("  {s}");
                    }
                }
            }
        }
        "current" => println!("{}", current_theme()),
        "set" => {
            if let Some(slug) = args.get(1) {
                match apply_theme(slug) {
                    Ok(()) => {
                        reload_stack();
                        let _ = Command::new("notify-send")
                            .args([&format!("{SHARK} Lamna Tema"), &format!("Tema aplicado: {slug}")])
                            .spawn();
                    }
                    Err(e) => eprintln!("Error: {e}"),
                }
            } else {
                eprintln!("Uso: lamna theme set <slug>");
            }
        }
        "pick" => {
            let exe = std::env::current_exe().unwrap_or_else(|_| root.join("bin/lamna"));
            let _ = Command::new(root.join("scripts/terminal.sh"))
                .args(["--popup", exe.to_str().unwrap_or("lamna"), "studio", "skin"])
                .status();
        }
        "install" => {
            if let Some(url) = args.get(1) {
                let base = url.trim_end_matches('/').rsplit('/').next().unwrap_or("custom");
                let slug = base
                    .trim_end_matches(".git")
                    .trim_start_matches("omarchy-")
                    .trim_end_matches("-theme");
                let dest = root.join("themes").join(slug);
                let _ = fs::remove_dir_all(&dest);
                println!("==> Clonando tema '{slug}'...");
                if Command::new("git")
                    .args(["clone", "--depth", "1", url, dest.to_str().unwrap_or("")])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                {
                    let _ = fs::remove_dir_all(dest.join(".git"));
                    let bg_dir = dest.join("backgrounds");
                    if let Ok(rd) = fs::read_dir(&bg_dir) {
                        for entry in rd.flatten() {
                            let p = entry.path();
                            if p.is_file() {
                                let out_jpg = p.with_extension("jpg");
                                let _ = Command::new("magick")
                                    .args([
                                        p.to_str().unwrap_or(""),
                                        "-resize", "1920x1200>",
                                        "-quality", "90",
                                        out_jpg.to_str().unwrap_or(""),
                                    ])
                                    .status();
                                if p != out_jpg {
                                    let _ = fs::remove_file(p);
                                }
                            }
                        }
                    }
                    if apply_theme(slug).is_ok() {
                        reload_stack();
                        let _ = Command::new("notify-send")
                            .args([&format!("{SHARK} Lamna Tema"), &format!("Instalado y aplicado: {slug}")])
                            .spawn();
                    }
                }
            } else {
                eprintln!("Uso: lamna theme install <git-url>");
            }
        }
        _ => eprintln!("Uso: lamna theme [list|current|set <slug>|pick|install <url>]"),
    }
}

pub fn cmd_webapp(args: &[String]) {
    let appdir = home_dir().join(".local/share/applications");
    let _ = fs::create_dir_all(&appdir);
    let sub = args.first().map(|s| s.as_str()).unwrap_or("list");
    match sub {
        "add" => {
            let name = args.get(1).cloned().or_else(|| dmenu("󰖟", "Nombre WebApp (ej. WhatsApp)...", 40, 1, &[""])) ;
            let url = args.get(2).cloned().or_else(|| dmenu("󰖟", "URL (https://...)...", 46, 1, &["https://"]));
            if let (Some(n), Some(u)) = (name, url) {
                if n.is_empty() || u.is_empty() { return; }
                let slug: String = n.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
                let mut exec_cmd = format!("xdg-open {u}");
                for b in ["chromium", "brave", "google-chrome-stable", "zen-browser", "firefox"] {
                    if Command::new("sh").args(["-c", &format!("command -v {b}")]).output().map(|o| o.status.success()).unwrap_or(false) {
                        if matches!(b, "chromium" | "brave" | "google-chrome-stable") {
                            exec_cmd = format!("{b} --app={u}");
                        } else {
                            exec_cmd = format!("{b} --new-window {u}");
                        }
                        break;
                    }
                }
                let desk = format!(
                    "[Desktop Entry]\nName={n}\nComment=Lamna WebApp ({u})\nExec={exec_cmd}\nTerminal=false\nType=Application\nCategories=Network;WebBrowser;\nStartupNotify=true\n"
                );
                let _ = fs::write(appdir.join(format!("lamna-webapp-{slug}.desktop")), desk);
                let _ = Command::new("notify-send").args([&format!("{SHARK} Lamna WebApp"), &format!("Creada '{n}' (Super+Space)")]).spawn();
            }
        }
        "list" => {
            if let Ok(rd) = fs::read_dir(&appdir) {
                for e in rd.flatten() {
                    let fname = e.file_name().to_string_lossy().to_string();
                    if fname.starts_with("lamna-webapp-") {
                        println!("  {}", fname.trim_start_matches("lamna-webapp-").trim_end_matches(".desktop"));
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn cmd_hunt(section: &str) {
    let root = lamna_root();
    let exe = std::env::current_exe().unwrap_or_else(|_| root.join("bin/lamna"));
    match section {
        "style" | "theme" => {
            let items = [
                "󱢺   Cambiar Tema",
                "󰸉   Cambiar Fondo Estático (Depth Studio)",
                "󰕧   Fondo Animado en ASCII (Live ASCII Studio)",
                "󰇚   Instalar tema (URL de GitHub)",
                "󰁍   Volver",
            ];
            if let Some(c) = dmenu(SHARK, "Estilo & Temas...", 42, 5, &items) {
                if c.contains("Tema") {
                    cmd_skin(&["pick".to_string()]);
                } else if c.contains("Estático") {
                    let _ = Command::new("pkill").args(["-f", "lamna live-daemon"]).output();
                    let _ = Command::new(root.join("scripts/wallpaper-picker.sh")).spawn();
                } else if c.contains("ASCII") {
                    let _ = Command::new(root.join("scripts/terminal.sh"))
                        .args(["--popup", exe.to_str().unwrap_or("lamna"), "studio", "live"])
                        .spawn();
                } else if c.contains("Instalar") {
                    if let Some(u) = dmenu("󰇚", "Pegar URL git de tema...", 52, 1, &[""]) {
                        let _ = Command::new(root.join("scripts/terminal.sh"))
                            .args(["--popup", "sh", "-c", &format!("'{}' theme install '{}'; read -n 1 -s -r -p 'Listo.'", exe.display(), u)])
                            .spawn();
                    }
                } else if c.contains("Volver") {
                    cmd_hunt("main");
                }
            }
        }
        "tui" => {
            let items = [
                "󰉋   Archivos (yazi)",
                "󰍛   Actividad / Procesos (btop)",
                "󰊢   Git (lazygit)",
                "󰅩   Editor (neovim)",
                "󰖩   Redes Wi-Fi",
                "󰓃   Audio",
                "󰂯   Bluetooth",
                "󰓃   Visualizador Audio (cava)",
                "󱢺   Sonar de RAM (lamna sonar)",
                "󰁍   Volver",
            ];
            if let Some(c) = dmenu(FIN, "Arsenal TUI...", 36, 10, &items) {
                let term = root.join("scripts/terminal.sh");
                if c.contains("yazi") {
                    let _ = Command::new(term).arg("yazi").spawn();
                } else if c.contains("btop") {
                    let _ = Command::new(term).args([
                        "--popup", "btop", "-c",
                        root.join("btop/btop.conf").to_str().unwrap_or(""),
                        "--themes-dir", root.join("btop/themes").to_str().unwrap_or(""),
                    ]).spawn();
                } else if c.contains("lazygit") {
                    let _ = Command::new(term).arg("lazygit").spawn();
                } else if c.contains("neovim") {
                    let _ = Command::new(term).arg("nvim").spawn();
                } else if c.contains("Wi-Fi") {
                    let _ = Command::new(term).args(["--tui", exe.to_str().unwrap_or("lamna"), "wifi"]).spawn();
                } else if c.contains("Audio") && !c.contains("Visual") {
                    let _ = Command::new(term).args(["--tui", exe.to_str().unwrap_or("lamna"), "audio"]).spawn();
                } else if c.contains("Bluetooth") {
                    let _ = Command::new(term).args(["--tui", exe.to_str().unwrap_or("lamna"), "bluetooth"]).spawn();
                } else if c.contains("cava") {
                    let _ = Command::new(term).args(["--popup", "cava"]).spawn();
                } else if c.contains("Sonar") {
                    let _ = Command::new(term)
                        .args(["--popup", "sh", "-c", &format!("'{}' sonar; read -n 1 -s -r -p '  [Tecla para cerrar]'", exe.display())])
                        .spawn();
                } else if c.contains("Volver") {
                    cmd_hunt("main");
                }
            }
        }
        "capture" => {
            let items = ["󰩭   Capturar región", "󰍹   Capturar pantalla completa", "󰖯   Capturar ventana activa", "󰁍   Volver"];
            if let Some(c) = dmenu("󰄀", "Capturas...", 32, 4, &items) {
                if c.contains("región") {
                    let _ = Command::new("niri").args(["msg", "action", "screenshot"]).spawn();
                } else if c.contains("pantalla") {
                    let _ = Command::new("niri").args(["msg", "action", "screenshot-screen"]).spawn();
                } else if c.contains("ventana") {
                    let _ = Command::new("niri").args(["msg", "action", "screenshot-window"]).spawn();
                } else if c.contains("Volver") {
                    cmd_hunt("main");
                }
            }
        }
        "system" => {
            let items = [
                "󱢺   Acerca de Lamna (Jaws Fetch)",
                "󰍛   Sonar de RAM (Rust /proc)",
                "󰖟   Crear WebApp liviana",
                "󰚰   Actualizar sistema (pacman -Syu)",
                "󰌌   Guía de atajos (Super+F1)",
                "󰐥   Energía / Sesión (Super+Esc)",
                "󰁍   Volver",
            ];
            if let Some(c) = dmenu("󰒓", "Sistema...", 38, 7, &items) {
                let term = root.join("scripts/terminal.sh");
                if c.contains("Acerca") {
                    cmd_about();
                } else if c.contains("Sonar") {
                    let _ = Command::new(term)
                        .args(["--popup", "sh", "-c", &format!("'{}' sonar; read -n 1 -s -r -p '  [Tecla para cerrar]'", exe.display())])
                        .spawn();
                } else if c.contains("WebApp") {
                    cmd_webapp(&["add".to_string()]);
                } else if c.contains("Actualizar") {
                    let _ = Command::new(term).args(["--popup", "sh", "-c", "sudo pacman -Syu; read -n 1 -s -r -p 'Listo.'"]).spawn();
                } else if c.contains("atajos") {
                    let _ = Command::new(root.join("scripts/keybinds-help.sh")).spawn();
                } else if c.contains("Energía") {
                    let _ = Command::new(root.join("scripts/power-menu.sh")).spawn();
                } else if c.contains("Volver") {
                    cmd_hunt("main");
                }
            }
        }
        "keybinds" => {
            let _ = Command::new(root.join("scripts/keybinds-help.sh")).spawn();
        }
        _ => {
            let flabel = if frenzy_state() == "on" {
                "󱐋   Modo Frenzy: ACTIVO (apagar)"
            } else {
                "󱐋   Modo Frenzy / Gaming (Super+G)"
            };
            let items = [
                "   Aplicaciones (Super+Space)",
                "󰆍   Arsenal TUI  ›",
                "󱢺   Estilo & Temas  ›",
                flabel,
                "󰄀   Capturas  ›",
                "󰒓   Sistema & Sonar  ›",
                "󰌌   Atajos (Super+F1)",
                "󰐥   Energía (Super+Esc)",
            ];
            if let Some(c) = dmenu(SHARK, "Lamna...", 34, 8, &items) {
                if c.contains("Aplicaciones") {
                    let _ = Command::new("fuzzel")
                        .args(["--config", root.join("fuzzel/fuzzel.ini").to_str().unwrap_or("")])
                        .spawn();
                } else if c.contains("Arsenal") {
                    cmd_hunt("tui");
                } else if c.contains("Estilo") {
                    cmd_hunt("style");
                } else if c.contains("Frenzy") {
                    cmd_frenzy("toggle");
                } else if c.contains("Capturas") {
                    cmd_hunt("capture");
                } else if c.contains("Sistema") {
                    cmd_hunt("system");
                } else if c.contains("Atajos") {
                    let _ = Command::new(root.join("scripts/keybinds-help.sh")).spawn();
                } else if c.contains("Energía") {
                    let _ = Command::new(root.join("scripts/power-menu.sh")).spawn();
                }
            }
        }
    }
}

pub fn cmd_about() {
    let root = lamna_root();
    let _ = Command::new(root.join("scripts/terminal.sh"))
        .args([
            "--popup", "sh", "-c",
            &format!("fastfetch -c '{}'; echo ''; read -n 1 -s -r -p '  [Presioná cualquier tecla para cerrar]'", root.join("fastfetch/config.jsonc").display()),
        ])
        .spawn();
}
