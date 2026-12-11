mod ascii_live;
mod studio;
mod system;
mod theme;
mod tui;
mod osd;

use std::path::PathBuf;
use std::process::Command;

fn print_banner() {
    println!(
        "\x1b[1;31m   ◢██◣    \x1b[1;37mL A M N A\x1b[0m  \x1b[90mv1.1\x1b[0m\n\
         \x1b[1;31m  ◢████◣   \x1b[90mSilent. Pelagic. Zero fat. (CachyOS + Niri)\x1b[0m\n\n\
         \x1b[1;37m  USAGE\x1b[0m\n    lamna <command> [args]\n\n\
         \x1b[1;37m  COMMANDS\x1b[0m\n\
         \x1b[1;31m    live\x1b[0m   [studio|stop]   Live Wallpapers de Video en ASCII a color (Super+Ctrl+V)\n\
         \x1b[1;31m    sonar\x1b[0m                  Telemetría nativa /proc de RAM vs presupuesto 8 GB\n\
         \x1b[1;31m    frenzy\x1b[0m [on|off|toggle] Modo caza / gaming: auto-pausa ASCII + 0 blur (Super+G)\n\
         \x1b[1;31m    theme\x1b[0m   list|set|pick   Compilador Rust de temas + shaders GLSL (Super+Ctrl+T)\n\
         \x1b[1;31m    theme\x1b[0m   install <url>   Instalar cualquier tema desde GitHub\n\
         \x1b[1;31m    depth\x1b[0m                  Estudio visual Sixel de fondos en Rust (Super+Ctrl+Space)\n\
         \x1b[1;31m    hunt\x1b[0m   [section]       Menú central de control Lamna (Super+Alt+Space)\n\
         \x1b[1;31m    webapp\x1b[0m add|list        Crear WebApp liviana sin bordes (0 MB Electron)\n\
         \x1b[1;31m    capture\x1b[0m region|screen|window  Capturas rápidas\n\
         \x1b[1;31m    about\x1b[0m                  Tarjeta flotante Jaws / Fastfetch"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");

    match cmd {
        "live" => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("studio");
            match sub {
                "stop" => ascii_live::stop_live(),
                "set" => {
                    if let Some(v) = args.get(2) {
                        let mode = args.get(3).map(|s| s.as_str()).unwrap_or("truecolor");
                        let fps = args.get(4).map(|s| s.as_str()).unwrap_or("20");
                        let exe = std::env::current_exe().unwrap_or_else(|_| theme::lamna_root().join("bin/lamna"));
                        let _ = Command::new("pkill").args(["-f", "lamna live-daemon"]).output();
                        let _ = Command::new("niri")
                            .args(["msg", "action", "spawn", "--", exe.to_str().unwrap_or("lamna"), "live-daemon", v, mode, fps])
                            .status();
                    }
                }
                _ => {
                    let root = theme::lamna_root();
                    let exe = std::env::current_exe().unwrap_or_else(|_| root.join("bin/lamna"));
                    let _ = Command::new(root.join("scripts/terminal.sh"))
                        .args(["--popup", exe.to_str().unwrap_or("lamna"), "studio", "live"])
                        .status();
                }
            }
        }
        "live-daemon" => {
            if let Some(v) = args.get(1) {
                let mode = args.get(2).map(|s| s.as_str()).unwrap_or("truecolor");
                let fps: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(20);
                ascii_live::run_daemon(&PathBuf::from(v), mode, fps);
            }
        }
        "audio" | "sound" => tui::run_audio(),
        "wifi" | "net" => tui::run_wifi(),
        "bluetooth" | "bt" => tui::run_bluetooth(),
        "osd" => osd::cmd_osd(&args[1..]),
        "sonar" | "status" | "doctor" => system::cmd_sonar(),
        "frenzy" | "gamemode" => {
            let act = args.get(1).map(|s| s.as_str()).unwrap_or("toggle");
            system::cmd_frenzy(act);
        }
        "skin" | "theme" => system::cmd_skin(&args[1..]),
        "depth" | "wallpaper" => {
            let root = theme::lamna_root();
            let exe = std::env::current_exe().unwrap_or_else(|_| root.join("bin/lamna"));
            let _ = Command::new(root.join("scripts/terminal.sh"))
                .args(["--popup", exe.to_str().unwrap_or("lamna"), "studio", "depth"])
                .status();
        }
        "studio" => {
            let mode = args.get(1).map(|s| s.as_str()).unwrap_or("depth");
            match mode {
                "skin" => studio::run_skin_studio(),
                "live" => studio::run_live_studio(),
                _ => studio::run_depth_studio(),
            }
        }
        "hunt" | "menu" => {
            let sec = args.get(1).map(|s| s.as_str()).unwrap_or("main");
            system::cmd_hunt(sec);
        }
        "webapp" => system::cmd_webapp(&args[1..]),
        "about" => system::cmd_about(),
        "capture" => {
            let mode = args.get(1).map(|s| s.as_str()).unwrap_or("region");
            let act = match mode {
                "screen" => "screenshot-screen",
                "window" => "screenshot-window",
                _ => "screenshot",
            };
            let _ = Command::new("niri").args(["msg", "action", act]).status();
        }
        _ => print_banner(),
    }
}
