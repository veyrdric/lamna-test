//! OSD minimalista de volumen, micrófono y brillo (notificación sincronizada de mako).
use std::process::{Command, Stdio};

fn out(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn show(icon: &str, title: &str, value: Option<u32>, body: &str) {
    let mut a: Vec<String> = vec![
        "-a".into(),
        "lamna-osd".into(),
        "-u".into(),
        "low".into(),
        "-t".into(),
        "1200".into(),
        "-h".into(),
        "string:x-canonical-private-synchronous:lamna-osd".into(),
    ];
    if let Some(v) = value {
        a.push("-h".into());
        a.push(format!("int:value:{}", v.min(100)));
    }
    a.push(format!("{icon}  {title}"));
    a.push(body.to_string());
    let _ = Command::new("notify-send").args(&a).status();
}

fn volume_state(target: &str) -> (u32, bool) {
    let t = out("wpctl", &["get-volume", target]);
    let v: f32 = t.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    ((v * 100.0).round() as u32, t.contains("MUTED"))
}

pub fn cmd_osd(args: &[String]) {
    let kind = args.first().map(|s| s.as_str()).unwrap_or("volume");
    let act = args.get(1).map(|s| s.as_str()).unwrap_or("");
    match kind {
        "volume" | "vol" => {
            let sink = "@DEFAULT_AUDIO_SINK@";
            match act {
                "up" => drop(out("wpctl", &["set-volume", "-l", "1.0", sink, "5%+"])),
                "down" => drop(out("wpctl", &["set-volume", sink, "5%-"])),
                "mute" => drop(out("wpctl", &["set-mute", sink, "toggle"])),
                _ => {}
            }
            let (v, muted) = volume_state(sink);
            if muted {
                show("󰝟", "Volumen", Some(0), "silenciado");
            } else {
                let icon = if v < 33 { "󰕿" } else if v < 66 { "󰖀" } else { "󰕾" };
                show(icon, "Volumen", Some(v), &format!("{v}%"));
            }
        }
        "mic" => {
            let src = "@DEFAULT_AUDIO_SOURCE@";
            if act == "mute" || act.is_empty() {
                out("wpctl", &["set-mute", src, "toggle"]);
            }
            let (_, muted) = volume_state(src);
            if muted {
                show("󰍭", "Micrófono", Some(0), "silenciado");
            } else {
                show("󰍬", "Micrófono", Some(100), "activo");
            }
        }
        "brightness" | "brillo" => {
            match act {
                "up" => drop(out("brightnessctl", &["set", "5%+"])),
                "down" => drop(out("brightnessctl", &["set", "5%-"])),
                _ => {}
            }
            let t = out("brightnessctl", &["-m"]);
            let pct: u32 = t
                .trim()
                .split(',')
                .nth(3)
                .and_then(|s| s.trim_end_matches('%').parse().ok())
                .unwrap_or(0);
            show("󰃠", "Brillo", Some(pct), &format!("{pct}%"));
        }
        _ => eprintln!("Uso: lamna osd <volume|mic|brightness> [up|down|mute]"),
    }
}
