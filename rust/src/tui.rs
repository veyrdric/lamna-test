//! TUIs propias de Lamna: Audio (wpctl), Wi-Fi (nmcli) y Bluetooth (bluetoothctl).
use crate::studio::{active_accent_rgb, get_winsize, poll_byte, RawTty};
use std::process::{Command, Stdio};

const SHARK: &str = "\u{f18ba}";

// ── Teclado ──────────────────────────────────────────────────────────────
#[derive(PartialEq, Eq, Clone, Copy)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Back,
    Ch(char),
    Tick,
    Other,
}

fn next_key(ms: i32) -> Key {
    let b = match poll_byte(ms) {
        Some(b) => b,
        None => return Key::Tick,
    };
    match b {
        0x1b => match poll_byte(25) {
            None => Key::Esc,
            Some(b'[') | Some(b'O') => match poll_byte(25) {
                Some(b'A') => Key::Up,
                Some(b'B') => Key::Down,
                Some(b'C') => Key::Right,
                Some(b'D') => Key::Left,
                Some(_) => {
                    while let Some(x) = poll_byte(5) {
                        if x.is_ascii_alphabetic() || x == b'~' {
                            break;
                        }
                    }
                    Key::Other
                }
                None => Key::Esc,
            },
            Some(_) => Key::Other,
        },
        b'\r' | b'\n' => Key::Enter,
        0x7f | 0x08 => Key::Back,
        0x03 => Key::Esc,
        c if (0x20..0x7f).contains(&c) => Key::Ch(c as char),
        _ => Key::Other,
    }
}

// ── Dibujo ───────────────────────────────────────────────────────────────
struct Line {
    header: bool,
    left: String,
    right: String,
}

struct Ui {
    b: String,
    cols: usize,
    rows: usize,
    acc: String,
    acc_bg: String,
    w: usize,
}

fn trunc(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(w.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

impl Ui {
    fn new(title: &str, right: &str) -> Ui {
        let (c, r, _, _) = get_winsize();
        let (cols, rows) = (c as usize, r as usize);
        let (ar, ag, ab) = active_accent_rgb();
        let acc = format!("\x1b[38;2;{ar};{ag};{ab}m");
        let acc_bg = format!("\x1b[48;2;{ar};{ag};{ab}m\x1b[38;2;12;12;16m\x1b[1m");
        let w = cols.saturating_sub(6).max(20);
        let mut u = Ui { b: String::from("\x1b[?2026h\x1b[H\x1b[2J"), cols, rows, acc, acc_bg, w };
        let sp = title.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        let head = format!("\x1b[2;4H{}\x1b[1m{SHARK}  {sp}\x1b[0m", u.acc);
        u.b.push_str(&head);
        if !right.is_empty() {
            let col = (cols.saturating_sub(3)).saturating_sub(right.chars().count()).max(4);
            let r = format!("\x1b[2;{col}H\x1b[2m{right}\x1b[0m");
            u.b.push_str(&r);
        }
        let rule = format!("\x1b[3;4H\x1b[2m{}\x1b[0m", "─".repeat(w));
        u.b.push_str(&rule);
        u
    }

    fn row(&mut self, r: usize, left: &str, right: &str, sel: bool) {
        let rl = right.chars().count();
        let l = trunc(left, self.w.saturating_sub(rl + 4));
        let sp = self.w.saturating_sub(2 + l.chars().count() + rl);
        let inner = format!(" {l}{}{right} ", " ".repeat(sp));
        let s = if sel {
            format!("\x1b[{r};4H{}{inner}\x1b[0m", self.acc_bg)
        } else {
            format!("\x1b[{r};4H{inner}")
        };
        self.b.push_str(&s);
    }

    fn list(&mut self, items: &[Line], sel_row: usize) {
        let top = 5;
        let vis = self.rows.saturating_sub(9).max(3);
        let off = if sel_row >= vis { sel_row + 1 - vis } else { 0 };
        for (i, it) in items.iter().skip(off).take(vis).enumerate() {
            let r = top + i;
            if it.header {
                let s = format!("\x1b[{r};4H{}\x1b[1m {}\x1b[0m", self.acc, it.left);
                self.b.push_str(&s);
            } else {
                self.row(r, &it.left, &it.right, i + off == sel_row);
            }
        }
    }

    fn msg(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let r = self.rows.saturating_sub(3).max(4);
        let t = format!("\x1b[{r};4H{} {}\x1b[0m", self.acc, trunc(s, self.w));
        self.b.push_str(&t);
    }

    fn footer(&mut self, hints: &[(&str, &str)]) {
        let rule = format!("\x1b[{};4H\x1b[2m{}\x1b[0m", self.rows.saturating_sub(2).max(5), "─".repeat(self.w));
        self.b.push_str(&rule);
        let parts: Vec<String> =
            hints.iter().map(|(k, d)| format!("{}{k}\x1b[0m\x1b[2m {d}\x1b[0m", self.acc)).collect();
        let t = format!("\x1b[{};4H{}", self.rows.saturating_sub(1).max(6), parts.join("   "));
        self.b.push_str(&t);
    }

    fn done(mut self) {
        let _ = self.cols;
        self.b.push_str("\x1b[?2026l");
        use std::io::Write;
        let mut o = std::io::stdout();
        let _ = o.write_all(self.b.as_bytes());
        let _ = o.flush();
    }
}

fn bar(frac: f32, width: usize) -> String {
    let f = ((frac.clamp(0.0, 1.0)) * width as f32).round() as usize;
    format!("{}{}", "━".repeat(f), "─".repeat(width - f.min(width)))
}

fn run(cmd: &str, args: &[&str]) -> (bool, String) {
    match Command::new(cmd).args(args).stdin(Stdio::null()).output() {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout).to_string();
            let err = String::from_utf8_lossy(&o.stderr).to_string();
            let txt = if o.status.success() { out } else if err.trim().is_empty() { out } else { err };
            (o.status.success(), txt)
        }
        Err(e) => (false, format!("{cmd}: {e}")),
    }
}

fn last_line(s: &str) -> String {
    s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()
}

// ── Audio ────────────────────────────────────────────────────────────────
struct Dev {
    id: u32,
    name: String,
    vol: f32,
    muted: bool,
    def: bool,
    sink: bool,
}

fn load_audio() -> Vec<Dev> {
    let (_, txt) = run("wpctl", &["status"]);
    let mut audio = false;
    let mut sec = 0;
    let mut v = Vec::new();
    for line in txt.lines() {
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            audio = line.starts_with("Audio");
            sec = 0;
            continue;
        }
        if !audio {
            continue;
        }
        let t = line.trim_start_matches(|c: char| " │├└─".contains(c));
        if (line.contains("├─") || line.contains("└─")) && t.trim_end().ends_with(':') {
            sec = match t.trim() {
                "Sinks:" => 1,
                "Sources:" => 2,
                _ => 0,
            };
            continue;
        }
        if sec == 0 {
            continue;
        }
        let def = t.starts_with('*');
        let t = t.trim_start_matches(|c: char| c == '*' || c == ' ');
        let (idp, rest) = match t.split_once(". ") {
            Some(x) => x,
            None => continue,
        };
        let id: u32 = match idp.trim().parse() {
            Ok(i) => i,
            Err(_) => continue,
        };
        let (name, vol) = match rest.split_once("[vol:") {
            Some((n, r)) => (
                n.trim().to_string(),
                r.trim_start().split([']', ' ']).next().unwrap_or("0").parse::<f32>().unwrap_or(0.0),
            ),
            None => (rest.trim().to_string(), 0.0),
        };
        v.push(Dev { id, name, vol, muted: line.contains("MUTED"), def, sink: sec == 1 });
    }
    v.sort_by_key(|d| !d.sink);
    v
}

pub fn run_audio() {
    let _tty = RawTty::enter();
    let mut sel = 0usize;
    let mut msg = String::new();
    loop {
        let devs = load_audio();
        if sel >= devs.len() {
            sel = devs.len().saturating_sub(1);
        }
        let mut ui = Ui::new("A U D I O", "");
        let mut lines = Vec::new();
        let mut sel_row = 0;
        let mut last_sink: Option<bool> = None;
        for (i, d) in devs.iter().enumerate() {
            if last_sink != Some(d.sink) {
                last_sink = Some(d.sink);
                lines.push(Line {
                    header: true,
                    left: if d.sink { "󰓃  Salidas".into() } else { "󰍬  Entradas".into() },
                    right: String::new(),
                });
            }
            if i == sel {
                sel_row = lines.len();
            }
            let right = if d.muted {
                "󰝟  silenciado        ".to_string()
            } else {
                format!("{}  {:>3}%", bar(d.vol / 1.0, 12), (d.vol * 100.0).round() as i32)
            };
            lines.push(Line {
                header: false,
                left: format!("{} {}", if d.def { "●" } else { "○" }, d.name),
                right,
            });
        }
        if devs.is_empty() {
            ui.msg("No se encontraron dispositivos de audio (¿PipeWire activo?)");
        }
        ui.list(&lines, sel_row);
        ui.msg(&msg);
        ui.footer(&[("↑↓", "elegir"), ("←→", "volumen"), ("m", "silenciar"), ("Enter", "predeterminado"), ("q", "salir")]);
        ui.done();
        msg.clear();
        let cur = devs.get(sel);
        match next_key(3000) {
            Key::Esc | Key::Ch('q') => break,
            Key::Up | Key::Ch('k') => sel = sel.saturating_sub(1),
            Key::Down | Key::Ch('j') => sel += 1,
            Key::Left | Key::Ch('h') => {
                if let Some(d) = cur {
                    run("wpctl", &["set-volume", &d.id.to_string(), "5%-"]);
                }
            }
            Key::Right | Key::Ch('l') => {
                if let Some(d) = cur {
                    run("wpctl", &["set-volume", "-l", "1.0", &d.id.to_string(), "5%+"]);
                }
            }
            Key::Ch('m') => {
                if let Some(d) = cur {
                    run("wpctl", &["set-mute", &d.id.to_string(), "toggle"]);
                }
            }
            Key::Enter | Key::Ch(' ') => {
                if let Some(d) = cur {
                    run("wpctl", &["set-default", &d.id.to_string()]);
                    msg = format!("Predeterminado: {}", d.name);
                }
            }
            _ => {}
        }
    }
}

// ── Wi-Fi ────────────────────────────────────────────────────────────────
struct Ap {
    ssid: String,
    sig: u32,
    sec: String,
    active: bool,
}

fn terse(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut it = line.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => {
                if let Some(n) = it.next() {
                    cur.push(n);
                }
            }
            ':' => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn load_wifi() -> Vec<Ap> {
    let (_, txt) = run("nmcli", &["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "dev", "wifi", "list"]);
    let mut v: Vec<Ap> = Vec::new();
    for l in txt.lines() {
        let f = terse(l);
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let ap = Ap { ssid: f[1].clone(), sig: f[2].parse().unwrap_or(0), sec: f[3].clone(), active: f[0] == "*" };
        if let Some(e) = v.iter_mut().find(|a| a.ssid == ap.ssid) {
            if ap.active || (!e.active && ap.sig > e.sig) {
                *e = ap;
            }
        } else {
            v.push(ap);
        }
    }
    v.sort_by(|a, b| b.active.cmp(&a.active).then(b.sig.cmp(&a.sig)));
    v
}

fn wifi_icon(sig: u32) -> &'static str {
    match sig {
        0..=25 => "󰤟",
        26..=50 => "󰤢",
        51..=75 => "󰤥",
        _ => "󰤨",
    }
}

fn draw_wifi(aps: &[Ap], sel: usize, msg: &str, radio: bool, pw: &Option<(String, String)>) {
    let mut ui = Ui::new("W I - F I", if radio { "radio activo" } else { "radio apagado" });
    let lines: Vec<Line> = aps
        .iter()
        .map(|a| Line {
            header: false,
            left: format!("{} {}", if a.active { "●" } else { " " }, a.ssid),
            right: format!("{} {:>3}%  {}", wifi_icon(a.sig), a.sig, if a.sec.is_empty() || a.sec == "--" { " " } else { "󰌾" }),
        })
        .collect();
    ui.list(&lines, sel);
    if aps.is_empty() {
        ui.msg(if radio { "Sin redes a la vista. Pulsá r para buscar." } else { "El Wi-Fi está apagado. Pulsá w para encenderlo." });
    }
    if let Some((ssid, p)) = pw {
        let s = format!("Contraseña de {ssid}: {}", "•".repeat(p.chars().count()));
        ui.msg(&s);
        ui.footer(&[("Enter", "conectar"), ("Esc", "cancelar")]);
    } else {
        ui.msg(msg);
        ui.footer(&[("↑↓", "elegir"), ("Enter", "conectar"), ("d", "desconectar"), ("r", "buscar"), ("f", "olvidar"), ("w", "radio"), ("q", "salir")]);
    }
    ui.done();
}

pub fn run_wifi() {
    let _tty = RawTty::enter();
    let mut aps = load_wifi();
    let mut sel = 0usize;
    let mut msg = String::new();
    let mut pw: Option<(String, String)> = None;
    let mut reload = false;
    loop {
        let radio = run("nmcli", &["radio", "wifi"]).1.trim() == "enabled";
        if reload {
            aps = load_wifi();
            reload = false;
        }
        if sel >= aps.len() {
            sel = aps.len().saturating_sub(1);
        }
        draw_wifi(&aps, sel, &msg, radio, &pw);
        msg.clear();
        let key = next_key(5000);
        if let Some((ssid, input)) = pw.as_mut() {
            match key {
                Key::Esc => pw = None,
                Key::Back => {
                    input.pop();
                }
                Key::Ch(c) => input.push(c),
                Key::Enter => {
                    let (s, p) = (ssid.clone(), input.clone());
                    pw = None;
                    draw_wifi(&aps, sel, &format!("Conectando a {s}…"), radio, &pw);
                    let (ok, out) = run("nmcli", &["-w", "20", "dev", "wifi", "connect", &s, "password", &p]);
                    msg = if ok { format!("Conectado a {s}") } else { last_line(&out) };
                    reload = true;
                }
                _ => {}
            }
            continue;
        }
        let cur = aps.get(sel);
        match key {
            Key::Esc | Key::Ch('q') => break,
            Key::Up | Key::Ch('k') => sel = sel.saturating_sub(1),
            Key::Down | Key::Ch('j') => sel += 1,
            Key::Tick => reload = true,
            Key::Ch('r') => {
                draw_wifi(&aps, sel, "Buscando redes…", radio, &pw);
                run("nmcli", &["dev", "wifi", "rescan"]);
                std::thread::sleep(std::time::Duration::from_millis(1500));
                reload = true;
            }
            Key::Ch('w') => {
                run("nmcli", &["radio", "wifi", if radio { "off" } else { "on" }]);
                reload = true;
            }
            Key::Ch('d') => {
                if let Some(a) = cur.filter(|a| a.active) {
                    run("nmcli", &["connection", "down", "id", &a.ssid]);
                    msg = format!("Desconectado de {}", a.ssid);
                    reload = true;
                }
            }
            Key::Ch('f') => {
                if let Some(a) = cur {
                    let (ok, _) = run("nmcli", &["connection", "delete", "id", &a.ssid]);
                    msg = if ok { format!("Red olvidada: {}", a.ssid) } else { "Esa red no estaba guardada".into() };
                    reload = true;
                }
            }
            Key::Enter => {
                if let Some(a) = cur {
                    if a.active {
                        msg = format!("Ya estás conectado a {}", a.ssid);
                        continue;
                    }
                    let known = run("nmcli", &["-t", "-f", "NAME", "connection", "show"])
                        .1
                        .lines()
                        .any(|l| l == a.ssid);
                    let open = a.sec.is_empty() || a.sec == "--";
                    if known || open {
                        draw_wifi(&aps, sel, &format!("Conectando a {}…", a.ssid), radio, &pw);
                        let (ok, out) = if known {
                            run("nmcli", &["-w", "20", "connection", "up", "id", &a.ssid])
                        } else {
                            run("nmcli", &["-w", "20", "dev", "wifi", "connect", &a.ssid])
                        };
                        msg = if ok { format!("Conectado a {}", a.ssid) } else { last_line(&out) };
                        reload = true;
                    } else {
                        pw = Some((a.ssid.clone(), String::new()));
                    }
                }
            }
            _ => {}
        }
    }
}

// ── Bluetooth ────────────────────────────────────────────────────────────
struct Bt {
    mac: String,
    name: String,
    conn: bool,
    paired: bool,
}

fn load_bt() -> (bool, Vec<Bt>) {
    let powered = run("bluetoothctl", &["show"]).1.contains("Powered: yes");
    let mut v = Vec::new();
    for l in run("bluetoothctl", &["devices"]).1.lines() {
        let mut p = l.splitn(3, ' ');
        if p.next() != Some("Device") {
            continue;
        }
        let (mac, name) = match (p.next(), p.next()) {
            (Some(m), Some(n)) => (m.to_string(), n.to_string()),
            _ => continue,
        };
        let info = run("bluetoothctl", &["info", &mac]).1;
        v.push(Bt { conn: info.contains("Connected: yes"), paired: info.contains("Paired: yes"), mac, name });
    }
    v.sort_by(|a, b| b.conn.cmp(&a.conn).then(b.paired.cmp(&a.paired)).then(a.name.cmp(&b.name)));
    (powered, v)
}

fn draw_bt(devs: &[Bt], sel: usize, msg: &str, powered: bool) {
    let mut ui = Ui::new("B L U E T O O T H", if powered { "encendido" } else { "apagado" });
    let lines: Vec<Line> = devs
        .iter()
        .map(|d| Line {
            header: false,
            left: format!("{} {}", if d.conn { "●" } else { "○" }, d.name),
            right: if d.conn { "conectado".into() } else if d.paired { "emparejado".into() } else { "nuevo".into() },
        })
        .collect();
    ui.list(&lines, sel);
    if devs.is_empty() {
        ui.msg(if powered { "Sin dispositivos. Pulsá s para buscar." } else { "Bluetooth apagado. Pulsá p para encenderlo." });
    }
    ui.msg(msg);
    ui.footer(&[("↑↓", "elegir"), ("Enter", "conectar/desconectar"), ("s", "buscar"), ("p", "encender"), ("x", "olvidar"), ("q", "salir")]);
    ui.done();
}

pub fn run_bluetooth() {
    let _tty = RawTty::enter();
    let (mut powered, mut devs) = load_bt();
    let mut sel = 0usize;
    let mut msg = String::new();
    let mut reload = false;
    loop {
        if reload {
            let r = load_bt();
            powered = r.0;
            devs = r.1;
            reload = false;
        }
        if sel >= devs.len() {
            sel = devs.len().saturating_sub(1);
        }
        draw_bt(&devs, sel, &msg, powered);
        msg.clear();
        let cur = devs.get(sel);
        match next_key(6000) {
            Key::Esc | Key::Ch('q') => break,
            Key::Up | Key::Ch('k') => sel = sel.saturating_sub(1),
            Key::Down | Key::Ch('j') => sel += 1,
            Key::Tick => reload = true,
            Key::Ch('p') => {
                run("bluetoothctl", &["power", if powered { "off" } else { "on" }]);
                reload = true;
            }
            Key::Ch('s') => {
                if !powered {
                    run("bluetoothctl", &["power", "on"]);
                }
                draw_bt(&devs, sel, "Buscando dispositivos (6 s)…", true);
                run("bluetoothctl", &["--timeout", "6", "scan", "on"]);
                reload = true;
            }
            Key::Ch('x') => {
                if let Some(d) = cur {
                    run("bluetoothctl", &["remove", &d.mac]);
                    msg = format!("Olvidado: {}", d.name);
                    reload = true;
                }
            }
            Key::Enter => {
                if let Some(d) = cur {
                    if d.conn {
                        run("bluetoothctl", &["disconnect", &d.mac]);
                        msg = format!("Desconectado de {}", d.name);
                    } else {
                        draw_bt(&devs, sel, &format!("Conectando a {}…", d.name), powered);
                        if !d.paired {
                            run("bluetoothctl", &["pair", &d.mac]);
                            run("bluetoothctl", &["trust", &d.mac]);
                        }
                        let (ok, out) = run("bluetoothctl", &["connect", &d.mac]);
                        msg = if ok { format!("Conectado a {}", d.name) } else { last_line(&out) };
                    }
                    reload = true;
                }
            }
            _ => {}
        }
    }
}
