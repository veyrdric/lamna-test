use crate::theme::{hex_to_rgb, home_dir, lamna_root, list_theme_wallpapers, parse_simple_toml};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

const SHARK: &str = "\u{f18ba}";
const FIN: &str = "\u{f1673}";

// ── Direct Linux POSIX FFI (zero external crates, ultra-fast compile) ────
#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    c_iflag: u32,
    c_oflag: u32,
    c_cflag: u32,
    c_lflag: u32,
    c_line: u8,
    c_cc: [u8; 32],
    c_ispeed: u32,
    c_ospeed: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Winsize {
    ws_row: u16,
    ws_col: u16,
    ws_xpixel: u16,
    ws_ypixel: u16,
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

extern "C" {
    fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    fn ioctl(fd: i32, request: u64, ...) -> i32;
    fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32;
    fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
}

const TCSANOW: i32 = 0;
const ICANON: u32 = 0o0000002;
const ECHO: u32 = 0o0000010;
const ISIG: u32 = 0o0000001;
const TIOCGWINSZ: u64 = 0x5413;
const POLLIN: i16 = 0x001;

/// Persistent Raw TTY Guard — keeps ECHO OFF for the entire Studio lifetime!
/// Fixes the `^[[B` escape-echo bug completely!
pub struct RawTty {
    orig: Termios,
    active: bool,
}

impl RawTty {
    pub fn enter() -> Self {
        let mut orig = Termios {
            c_iflag: 0, c_oflag: 0, c_cflag: 0, c_lflag: 0,
            c_line: 0, c_cc: [0; 32], c_ispeed: 0, c_ospeed: 0,
        };
        let ok = unsafe { tcgetattr(0, &mut orig) == 0 };
        if ok {
            let mut raw = orig;
            raw.c_lflag &= !(ICANON | ECHO | ISIG);
            raw.c_cc[6] = 1; // VMIN
            raw.c_cc[5] = 0; // VTIME
            unsafe { tcsetattr(0, TCSANOW, &raw) };
        }
        print!("\x1b[?1049h\x1b[?25l\x1b[2J");
        let _ = io::stdout().flush();
        Self { orig, active: ok }
    }
}

impl Drop for RawTty {
    fn drop(&mut self) {
        if self.active {
            unsafe { tcsetattr(0, TCSANOW, &self.orig) };
        }
        print!("\x1b[?25h\x1b[?1049l");
        let _ = io::stdout().flush();
    }
}

pub fn get_winsize() -> (u16, u16, u16, u16) {
    let mut ws = Winsize::default();
    let rc = unsafe { ioctl(1, TIOCGWINSZ, &mut ws) };
    if rc == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
        let xpx = if ws.ws_xpixel > 0 { ws.ws_xpixel } else { ws.ws_col * 10 };
        let ypx = if ws.ws_ypixel > 0 { ws.ws_ypixel } else { ws.ws_row * 22 };
        (ws.ws_col, ws.ws_row, xpx, ypx)
    } else {
        (100, 28, 1000, 620)
    }
}

#[derive(PartialEq, Eq)]
enum Key {
    Up,
    Down,
    PgUp,
    PgDn,
    Enter,
    Preview,
    ColorMode,
    FpsMode,
    StopLive,
    Esc,
    None,
}

fn poll_key(timeout_ms: i32) -> Key {
    let mut pfd = PollFd { fd: 0, events: POLLIN, revents: 0 };
    let rc = unsafe { poll(&mut pfd, 1, timeout_ms) };
    if rc <= 0 || (pfd.revents & POLLIN) == 0 {
        return Key::None;
    }
    let mut b = [0u8; 16];
    let n = unsafe { read(0, b.as_mut_ptr(), b.len()) };
    if n <= 0 {
        return Key::None;
    }
    let slice = &b[..n as usize];
    if slice[0] == 0x1b {
        if slice.len() == 1 {
            return Key::Esc;
        }
        // Parse last arrow event in burst if multiple buffered!
        let mut last = Key::None;
        let mut i = 0;
        while i < slice.len() {
            if slice[i] == 0x1b && i + 2 < slice.len() && slice[i + 1] == b'[' {
                match slice[i + 2] {
                    b'A' => last = Key::Up,
                    b'B' => last = Key::Down,
                    b'5' => last = Key::PgUp,
                    b'6' => last = Key::PgDn,
                    _ => {}
                }
                i += 3;
            } else {
                i += 1;
            }
        }
        return last;
    }
    match slice[0] {
        b'\r' | b'\n' => Key::Enter,
        0x03 | b'q' | b'Q' => Key::Esc,
        b'k' | b'K' => Key::Up,
        b'j' | b'J' => Key::Down,
        b'p' | b'P' => Key::Preview,
        b'c' | b'C' => Key::ColorMode,
        b'f' | b'F' => Key::FpsMode,
        b's' | b'S' => Key::StopLive,
        _ => Key::None,
    }
}

fn cache_dir() -> PathBuf {
    let d = home_dir().join(".cache/lamna-thumbs-v2");
    let _ = fs::create_dir_all(&d);
    d
}

fn thumb_cache_path(img: &Path, w: u32, h: u32) -> PathBuf {
    let mtime = fs::metadata(img).map(|m| m.mtime()).unwrap_or(0);
    // Fast FNV-1a 64-bit hash
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in format!("{}:{}:{}x{}", img.display(), mtime, w, h).bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    cache_dir().join(format!("{hash:016x}.six"))
}

fn render_sixel(img: &Path, w: u32, h: u32) -> Vec<u8> {
    let cp = thumb_cache_path(img, w, h);
    if let Ok(bytes) = fs::read(&cp) {
        if !bytes.is_empty() {
            return bytes;
        }
    }
    if let Ok(out) = Command::new("magick")
        .args([
            "-define", &format!("jpeg:size={}x{}", w * 2, h * 2),
            img.to_str().unwrap_or(""),
            "-thumbnail", &format!("{w}x{h}^"),
            "-gravity", "center",
            "-extent", &format!("{w}x{h}"),
            "-dither", "None",
            "-colors", "192",
            "sixel:-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() && !out.stdout.is_empty() {
            let _ = fs::write(&cp, &out.stdout);
            return out.stdout;
        }
    }
    Vec::new()
}

pub fn active_accent_rgb() -> (u8, u8, u8) {
    let root = lamna_root();
    let slug = fs::read_to_string(root.join("state/current-theme"))
        .unwrap_or_else(|_| "pieta".to_string())
        .trim()
        .to_string();
    if let Ok(txt) = fs::read_to_string(root.join("themes").join(slug).join("colors.toml")) {
        let m = parse_simple_toml(&txt);
        if let Some(acc) = m.get("accent") {
            return hex_to_rgb(acc);
        }
    }
    (200, 45, 64)
}

fn collect_wallpapers() -> Vec<(String, PathBuf)> {
    let root = lamna_root();
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    if let Ok(rd) = fs::read_dir(root.join("themes")) {
        let mut tdirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        tdirs.sort();
        for tdir in tdirs {
            let tname = tdir.file_name().unwrap_or_default().to_string_lossy().to_string();
            for p in list_theme_wallpapers(&tdir) {
                if let Ok(canon) = p.canonicalize() {
                    if seen.insert(canon) {
                        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                        out.push((format!("[{tname}] {stem}"), p));
                    }
                }
            }
        }
    }

    let udir = home_dir().join("Pictures/Wallpapers");
    if let Ok(rd) = fs::read_dir(udir) {
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if matches!(ext.to_lowercase().as_str(), "jpg" | "jpeg" | "png") {
                    if let Ok(canon) = p.canonicalize() {
                        if seen.insert(canon) {
                            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                            out.push((name, p));
                        }
                    }
                }
            }
        }
    }
    out
}

/// Calculate full right-pane Sixel pixel dimensions from real TIOCGWINSZ pixels!
fn compute_preview_px(cols: u16, rows: u16, xpx: u16, ypx: u16, left_cols: u16, top_row: u16, bot_margin: u16) -> (u32, u32) {
    let cell_w = (xpx as f32 / cols.max(1) as f32).max(7.0);
    let cell_h = (ypx as f32 / rows.max(1) as f32).max(14.0);
    let avail_cols = cols.saturating_sub(left_cols + 6);
    let avail_rows = rows.saturating_sub(top_row + bot_margin);
    let mut pw = (avail_cols as f32 * cell_w).round() as u32;
    let mut ph = (avail_rows as f32 * cell_h).round() as u32;
    // Keep clean 16:10 monitor aspect ratio while filling the entire right pane!
    if pw * 10 > ph * 16 {
        pw = (ph * 16) / 10;
    } else {
        ph = (pw * 10) / 16;
    }
    (pw.clamp(380, 1400), ph.clamp(240, 900))
}

pub fn run_depth_studio() {
    let items = collect_wallpapers();
    if items.is_empty() {
        return;
    }
    let root = lamna_root();
    let mut cur_wp = fs::read_to_string(root.join(".current-bg"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let mut idx = items.iter().position(|(_, p)| p.to_string_lossy() == cur_wp).unwrap_or(0);

    let _tty = RawTty::enter();
    let (ar, ag, ab) = active_accent_rgb();
    let acc = format!("\x1b[38;2;{ar};{ag};{ab}m");
    let acc_bg = format!("\x1b[48;2;{ar};{ag};{ab}m");

    // Asynchronous Sixel worker thread so UI scrolling is 100% instant & non-blocking!
    let req_seq = Arc::new(AtomicU64::new(0));
    let (req_tx, req_rx) = mpsc::channel::<(u64, PathBuf, u32, u32)>();
    let (res_tx, res_rx) = mpsc::channel::<(u64, Vec<u8>)>();
    let worker_seq = Arc::clone(&req_seq);

    thread::spawn(move || {
        while let Ok((seq, path, w, h)) = req_rx.recv() {
            // Skip stale requests if user already scrolled further!
            if worker_seq.load(Ordering::Relaxed) != seq {
                continue;
            }
            let data = render_sixel(&path, w, h);
            if worker_seq.load(Ordering::Relaxed) == seq {
                let _ = res_tx.send((seq, data));
            }
        }
    });

    // Background parallel pre-warmer for uncached wallpapers
    let (cols0, rows0, xpx0, ypx0) = get_winsize();
    let left_w0 = 34u16.min(cols0.saturating_sub(48)).max(26);
    let (pw0, ph0) = compute_preview_px(cols0, rows0, xpx0, ypx0, left_w0, 6, 4);
    let bg_items: Vec<PathBuf> = items.iter().map(|(_, p)| p.clone()).collect();
    thread::spawn(move || {
        for p in bg_items {
            let cp = thumb_cache_path(&p, pw0, ph0);
            if !cp.exists() {
                let _ = render_sixel(&p, pw0, ph0);
            }
        }
    });

    let mut dirty_ui = true;
    let mut dirty_img = true;
    let mut current_sixel: Option<Vec<u8>> = None;
    let mut last_ws = (0u16, 0u16, 0u16, 0u16);

    loop {
        let ws = get_winsize();
        if ws != last_ws {
            last_ws = ws;
            dirty_ui = true;
            dirty_img = true;
        }
        let (cols, rows, xpx, ypx) = ws;
        let left_w = 34u16.min(cols.saturating_sub(48)).max(26);
        let right_col = left_w + 5;
        let list_h = rows.saturating_sub(7).max(6) as usize;
        let (pw, ph) = compute_preview_px(cols, rows, xpx, ypx, left_w, 6, 4);

        if dirty_img {
            dirty_img = false;
            let (_, ref path) = items[idx];
            let cp = thumb_cache_path(path, pw, ph);
            if let Ok(cached) = fs::read(&cp) {
                current_sixel = Some(cached);
            } else {
                current_sixel = None;
                let seq = req_seq.fetch_add(1, Ordering::Relaxed) + 1;
                let _ = req_tx.send((seq, path.clone(), pw, ph));
            }
        }

        // Check if async worker finished rendering current image
        while let Ok((seq, data)) = res_rx.try_recv() {
            if seq == req_seq.load(Ordering::Relaxed) {
                current_sixel = Some(data);
                dirty_ui = true;
            }
        }

        if dirty_ui {
            dirty_ui = false;
            let start = idx.saturating_sub(list_h / 2).min(items.len().saturating_sub(list_h));
            let mut buf = String::with_capacity(8192);
            buf.push_str("\x1b[2J");
            buf.push_str(&format!(
                "\x1b[1;3H{acc}\x1b[1m{SHARK}  L A M N A   D E P T H   S T U D I O\x1b[0m  \x1b[2m({}/{})\x1b[0m",
                idx + 1,
                items.len()
            ));
            buf.push_str(&format!("\x1b[2;3H\x1b[2m{}\x1b[0m", "─".repeat(cols.saturating_sub(4) as usize)));

            for slot in 0..list_h {
                let i = start + slot;
                if i >= items.len() {
                    break;
                }
                let r = 4 + slot;
                let (ref label, ref path) = items[i];
                let is_cur = path.to_string_lossy() == cur_wp;
                let mark = if is_cur { format!("{FIN} ") } else { "  ".to_string() };
                let raw_text = format!("{mark}{label}");
                let max_chars = (left_w as usize).saturating_sub(2);
                let mut disp: String = raw_text.chars().take(max_chars).collect();
                let char_cnt = disp.chars().count();
                if char_cnt < max_chars {
                    disp.push_str(&" ".repeat(max_chars - char_cnt));
                }
                if i == idx {
                    buf.push_str(&format!("\x1b[{r};3H{acc_bg}\x1b[38;2;15;16;20m\x1b[1m {disp} \x1b[0m"));
                } else if is_cur {
                    buf.push_str(&format!("\x1b[{r};3H{acc} {disp} \x1b[0m"));
                } else {
                    buf.push_str(&format!("\x1b[{r};3H {disp} "));
                }
            }

            let (ref sel_label, ref sel_path) = items[idx];
            let size_kb = fs::metadata(sel_path).map(|m| m.len() / 1024).unwrap_or(0);
            let title_trim: String = sel_label.chars().take(46).collect();
            buf.push_str(&format!(
                "\x1b[4;{right_col}H\x1b[1m{title_trim}\x1b[0m  \x1b[2m({size_kb} KB)\x1b[0m"
            ));

            if current_sixel.is_none() {
                let mid_r = (rows / 2).max(8);
                buf.push_str(&format!(
                    "\x1b[{mid_r};{right_col}H\x1b[2m{SHARK}  Cargando vista previa...\x1b[0m\
                     \x1b[{};{right_col}H\x1b[2m   (Podés presionar Enter igual para aplicar)\x1b[0m",
                    mid_r + 2
                ));
            }

            buf.push_str(&format!("\x1b[{};3H\x1b[2m{}\x1b[0m", rows - 2, "─".repeat(cols.saturating_sub(4) as usize)));
            buf.push_str(&format!(
                "\x1b[{};3H{acc}↑/↓ j/k\x1b[0m\x1b[2m navegar  ·  \x1b[0m{acc}Enter\x1b[0m\x1b[2m aplicar  ·  \x1b[0m{acc}p\x1b[0m\x1b[2m probar en vivo  ·  \x1b[0m{acc}Esc/q\x1b[0m\x1b[2m cerrar\x1b[0m",
                rows - 1
            ));

            let mut out = io::stdout().lock();
            let _ = out.write_all(buf.as_bytes());
            if let Some(ref six) = current_sixel {
                let _ = write!(out, "\x1b[6;{right_col}H");
                let _ = out.write_all(six);
            }
            let _ = out.flush();
        }

        match poll_key(25) {
            Key::Esc => break,
            Key::Up => {
                idx = if idx == 0 { items.len() - 1 } else { idx - 1 };
                dirty_ui = true;
                dirty_img = true;
            }
            Key::Down => {
                idx = (idx + 1) % items.len();
                dirty_ui = true;
                dirty_img = true;
            }
            Key::PgUp => {
                idx = idx.saturating_sub(8);
                dirty_ui = true;
                dirty_img = true;
            }
            Key::PgDn => {
                idx = (idx + 8).min(items.len() - 1);
                dirty_ui = true;
                dirty_img = true;
            }
            Key::Preview => {
                let (_, ref sel_path) = items[idx];
                cur_wp = sel_path.to_string_lossy().to_string();
                let _ = fs::write(root.join(".current-bg"), format!("{cur_wp}\n"));
                let _ = Command::new("niri")
                    .args([
                        "msg", "action", "spawn", "--",
                        root.join("scripts/start-wallpaper.sh").to_str().unwrap_or(""),
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                dirty_ui = true;
            }
            Key::Enter => {
                let (ref sel_label, ref sel_path) = items[idx];
                let _ = fs::write(root.join(".current-bg"), format!("{}\n", sel_path.display()));
                let cmd = format!(
                    "'{}' && notify-send '{} Lamna Depth' '{}'",
                    root.join("scripts/start-wallpaper.sh").display(),
                    SHARK,
                    sel_label.replace('\'', "")
                );
                let _ = Command::new("niri")
                    .args(["msg", "action", "spawn", "--", "sh", "-c", &cmd])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                break;
            }
            _ => {}
        }
    }
}

struct SkinEntry {
    slug: String,
    name: String,
    active: bool,
    colors: HashMap<String, String>,
    meta: HashMap<String, String>,
    wallpaper: Option<PathBuf>,
}

pub fn run_skin_studio() {
    let root = lamna_root();
    let cur = fs::read_to_string(root.join("state/current-theme"))
        .unwrap_or_else(|_| "pieta".to_string())
        .trim()
        .to_string();

    let mut skins: Vec<SkinEntry> = Vec::new();
    if let Ok(rd) = fs::read_dir(root.join("themes")) {
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for d in dirs {
            let cf = d.join("colors.toml");
            if !cf.exists() {
                continue;
            }
            let colors = parse_simple_toml(&fs::read_to_string(&cf).unwrap_or_default());
            let mf = d.join("lamna.toml");
            let meta = if mf.exists() {
                parse_simple_toml(&fs::read_to_string(&mf).unwrap_or_default())
            } else {
                HashMap::new()
            };
            let slug = d.file_name().unwrap_or_default().to_string_lossy().to_string();
            let name = meta.get("name").cloned().unwrap_or_else(|| slug.replace('-', " "));
            let wallpaper = list_theme_wallpapers(&d).into_iter().next();
            skins.push(SkinEntry {
                active: slug == cur,
                slug,
                name,
                colors,
                meta,
                wallpaper,
            });
        }
    }
    if skins.is_empty() {
        return;
    }

    let mut idx = skins.iter().position(|s| s.active).unwrap_or(0);
    let _tty = RawTty::enter();

    let req_seq = Arc::new(AtomicU64::new(0));
    let (req_tx, req_rx) = mpsc::channel::<(u64, PathBuf, u32, u32)>();
    let (res_tx, res_rx) = mpsc::channel::<(u64, Vec<u8>)>();
    let worker_seq = Arc::clone(&req_seq);

    thread::spawn(move || {
        while let Ok((seq, path, w, h)) = req_rx.recv() {
            if worker_seq.load(Ordering::Relaxed) != seq {
                continue;
            }
            let data = render_sixel(&path, w, h);
            if worker_seq.load(Ordering::Relaxed) == seq {
                let _ = res_tx.send((seq, data));
            }
        }
    });

    let mut dirty_ui = true;
    let mut dirty_img = true;
    let mut current_sixel: Option<Vec<u8>> = None;
    let mut last_ws = (0u16, 0u16, 0u16, 0u16);

    loop {
        let ws = get_winsize();
        if ws != last_ws {
            last_ws = ws;
            dirty_ui = true;
            dirty_img = true;
        }
        let (cols, rows, xpx, ypx) = ws;
        let left_w = 30u16;
        let right_col = left_w + 5;
        let (pw, ph) = compute_preview_px(cols, rows, xpx, ypx, left_w, 7, 4);

        if dirty_img {
            dirty_img = false;
            if let Some(ref wp) = skins[idx].wallpaper {
                let cp = thumb_cache_path(wp, pw, ph);
                if let Ok(cached) = fs::read(&cp) {
                    current_sixel = Some(cached);
                } else {
                    current_sixel = None;
                    let seq = req_seq.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = req_tx.send((seq, wp.clone(), pw, ph));
                }
            } else {
                current_sixel = None;
            }
        }

        while let Ok((seq, data)) = res_rx.try_recv() {
            if seq == req_seq.load(Ordering::Relaxed) {
                current_sixel = Some(data);
                dirty_ui = true;
            }
        }

        if dirty_ui {
            dirty_ui = false;
            let s = &skins[idx];
            let (sr, sg, sb) = s.colors.get("accent").map(|a| hex_to_rgb(a)).unwrap_or((200, 45, 64));
            let s_acc = format!("\x1b[38;2;{sr};{sg};{sb}m");
            let s_acc_bg = format!("\x1b[48;2;{sr};{sg};{sb}m");

            let mut buf = String::with_capacity(8192);
            buf.push_str("\x1b[2J");
            buf.push_str(&format!(
                "\x1b[1;3H{s_acc}\x1b[1m{SHARK}  L A M N A   T H E M E   S T U D I O\x1b[0m"
            ));
            buf.push_str(&format!("\x1b[2;3H\x1b[2m{}\x1b[0m", "─".repeat(cols.saturating_sub(4) as usize)));

            for (i, sk) in skins.iter().enumerate() {
                let r = 4 + i * 2;
                let mark = if sk.active { format!("{FIN} ") } else { "  ".to_string() };
                let raw = format!("{mark}{} ({})", sk.name, sk.slug);
                let max_c = (left_w as usize).saturating_sub(2);
                let mut disp: String = raw.chars().take(max_c).collect();
                let cc = disp.chars().count();
                if cc < max_c {
                    disp.push_str(&" ".repeat(max_c - cc));
                }
                if i == idx {
                    buf.push_str(&format!("\x1b[{r};3H{s_acc_bg}\x1b[38;2;15;16;20m\x1b[1m {disp} \x1b[0m"));
                } else if sk.active {
                    buf.push_str(&format!("\x1b[{r};3H{s_acc} {disp} \x1b[0m"));
                } else {
                    buf.push_str(&format!("\x1b[{r};3H {disp} "));
                }
            }

            let rad = s.meta.get("corner_radius").cloned().unwrap_or_else(|| "2".to_string());
            let bw = s.meta.get("border_width").cloned().unwrap_or_else(|| "1".to_string());
            buf.push_str(&format!(
                "\x1b[4;{right_col}H\x1b[1m{}\x1b[0m  \x1b[2m· esquinas {rad}px · borde {bw}px · shader Sonar GLSL\x1b[0m",
                s.name
            ));

            let mut swatches = String::new();
            for key in ["background", "lighter_background", "selection", "accent", "foreground", "red", "green", "blue"] {
                if let Some(val) = s.colors.get(key) {
                    let (rr, gg, bb) = hex_to_rgb(val);
                    swatches.push_str(&format!("\x1b[48;2;{rr};{gg};{bb}m    \x1b[0m "));
                }
            }
            buf.push_str(&format!(
                "\x1b[5;{right_col}H{swatches} {s_acc}{}\x1b[0m",
                s.colors.get("accent").cloned().unwrap_or_default()
            ));

            buf.push_str(&format!("\x1b[{};3H\x1b[2m{}\x1b[0m", rows - 2, "─".repeat(cols.saturating_sub(4) as usize)));
            buf.push_str(&format!(
                "\x1b[{};3H{s_acc}↑/↓ j/k\x1b[0m\x1b[2m elegir tema  ·  \x1b[0m{s_acc}Enter\x1b[0m\x1b[2m aplicar  ·  \x1b[0m{s_acc}Esc/q\x1b[0m\x1b[2m cerrar\x1b[0m",
                rows - 1
            ));

            let mut out = io::stdout().lock();
            let _ = out.write_all(buf.as_bytes());
            if let Some(ref six) = current_sixel {
                let _ = write!(out, "\x1b[7;{right_col}H");
                let _ = out.write_all(six);
            }
            let _ = out.flush();
        }

        match poll_key(25) {
            Key::Esc => break,
            Key::Up => {
                idx = if idx == 0 { skins.len() - 1 } else { idx - 1 };
                dirty_ui = true;
                dirty_img = true;
            }
            Key::Down => {
                idx = (idx + 1) % skins.len();
                dirty_ui = true;
                dirty_img = true;
            }
            Key::Enter => {
                let slug = skins[idx].slug.clone();
                let exe = std::env::current_exe().unwrap_or_else(|_| root.join("bin/lamna"));
                let _ = Command::new("niri")
                    .args([
                        "msg", "action", "spawn", "--",
                        exe.to_str().unwrap_or("lamna"), "skin", "set", &slug,
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                break;
            }
            _ => {}
        }
    }
}

fn render_video_sixel(vid: &Path, w: u32, h: u32) -> Vec<u8> {
    let cp = thumb_cache_path(vid, w, h);
    if let Ok(bytes) = fs::read(&cp) {
        if !bytes.is_empty() {
            return bytes;
        }
    }
    let tmp_jpg = cache_dir().join(format!("vid_{}.jpg", std::process::id()));
    let _ = Command::new("ffmpeg")
        .args([
            "-nostdin", "-loglevel", "quiet", "-y",
            "-ss", "00:00:01",
            "-i", vid.to_str().unwrap_or(""),
            "-frames:v", "1",
            "-vf", &format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
            tmp_jpg.to_str().unwrap_or(""),
        ])
        .status();
    let out = if tmp_jpg.exists() {
        let d = render_sixel(&tmp_jpg, w, h);
        let _ = fs::remove_file(&tmp_jpg);
        if !d.is_empty() {
            let _ = fs::write(&cp, &d);
        }
        d
    } else {
        Vec::new()
    };
    out
}

pub fn run_live_studio() {
    let mut videos: Vec<(String, PathBuf)> = Vec::new();
    for dir in [
        home_dir().join("Pictures/Live/optimized"),
        home_dir().join("Pictures/Live"),
        lamna_root().join("live"),
    ] {
        if let Ok(rd) = fs::read_dir(&dir) {
            let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            files.sort();
            for p in files {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_lowercase().as_str(), "mp4" | "webm" | "mkv" | "gif") {
                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        videos.push((name, p));
                    }
                }
            }
        }
    }
    if videos.is_empty() {
        return;
    }

    let root = lamna_root();
    let cur_info = fs::read_to_string(root.join("state/live-wallpaper")).unwrap_or_default();
    let mut lines_it = cur_info.lines();
    let cur_vid = lines_it.next().unwrap_or("").to_string();
    let modes = ["truecolor", "pelagic", "mono"];
    let fps_opts = [15u32, 20, 24];
    let mut mode_idx = modes.iter().position(|m| Some(*m) == lines_it.next()).unwrap_or(0);
    let mut fps_idx = 1usize; // default 20 fps

    let mut idx = videos.iter().position(|(_, p)| p.to_string_lossy() == cur_vid).unwrap_or(0);
    let _tty = RawTty::enter();
    let (ar, ag, ab) = active_accent_rgb();
    let acc = format!("\x1b[38;2;{ar};{ag};{ab}m");
    let acc_bg = format!("\x1b[48;2;{ar};{ag};{ab}m");

    let req_seq = Arc::new(AtomicU64::new(0));
    let (req_tx, req_rx) = mpsc::channel::<(u64, PathBuf, u32, u32)>();
    let (res_tx, res_rx) = mpsc::channel::<(u64, Vec<u8>)>();
    let worker_seq = Arc::clone(&req_seq);

    thread::spawn(move || {
        while let Ok((seq, path, w, h)) = req_rx.recv() {
            if worker_seq.load(Ordering::Relaxed) != seq {
                continue;
            }
            let data = render_video_sixel(&path, w, h);
            if worker_seq.load(Ordering::Relaxed) == seq {
                let _ = res_tx.send((seq, data));
            }
        }
    });

    let mut dirty_ui = true;
    let mut dirty_img = true;
    let mut current_sixel: Option<Vec<u8>> = None;
    let mut last_ws = (0u16, 0u16, 0u16, 0u16);

    loop {
        let ws = get_winsize();
        if ws != last_ws {
            last_ws = ws;
            dirty_ui = true;
            dirty_img = true;
        }
        let (cols, rows, xpx, ypx) = ws;
        let left_w = 36u16.min(cols.saturating_sub(46)).max(26);
        let right_col = left_w + 5;
        let list_h = rows.saturating_sub(8).max(6) as usize;
        let (pw, ph) = compute_preview_px(cols, rows, xpx, ypx, left_w, 7, 4);

        if dirty_img {
            dirty_img = false;
            let (_, ref path) = videos[idx];
            let cp = thumb_cache_path(path, pw, ph);
            if let Ok(cached) = fs::read(&cp) {
                current_sixel = Some(cached);
            } else {
                current_sixel = None;
                let seq = req_seq.fetch_add(1, Ordering::Relaxed) + 1;
                let _ = req_tx.send((seq, path.clone(), pw, ph));
            }
        }

        while let Ok((seq, data)) = res_rx.try_recv() {
            if seq == req_seq.load(Ordering::Relaxed) {
                current_sixel = Some(data);
                dirty_ui = true;
            }
        }

        if dirty_ui {
            dirty_ui = false;
            let start = idx.saturating_sub(list_h / 2).min(videos.len().saturating_sub(list_h));
            let mut buf = String::with_capacity(8192);
            buf.push_str("\x1b[2J");
            buf.push_str(&format!(
                "\x1b[1;3H{acc}\x1b[1m{SHARK}  L A M N A   A S C I I   L I V E   W A L L P A P E R\x1b[0m  \x1b[2m({}/{})\x1b[0m",
                idx + 1,
                videos.len()
            ));
            buf.push_str(&format!("\x1b[2;3H\x1b[2m{}\x1b[0m", "─".repeat(cols.saturating_sub(4) as usize)));

            for slot in 0..list_h {
                let i = start + slot;
                if i >= videos.len() {
                    break;
                }
                let r = 4 + slot;
                let (ref label, ref path) = videos[i];
                let is_cur = path.to_string_lossy() == cur_vid;
                let mark = if is_cur { format!("{FIN} ") } else { "  ".to_string() };
                let raw = format!("{mark}{label}");
                let max_c = (left_w as usize).saturating_sub(2);
                let mut disp: String = raw.chars().take(max_c).collect();
                let cc = disp.chars().count();
                if cc < max_c {
                    disp.push_str(&" ".repeat(max_c - cc));
                }
                if i == idx {
                    buf.push_str(&format!("\x1b[{r};3H{acc_bg}\x1b[38;2;15;16;20m\x1b[1m {disp} \x1b[0m"));
                } else if is_cur {
                    buf.push_str(&format!("\x1b[{r};3H{acc} {disp} \x1b[0m"));
                } else {
                    buf.push_str(&format!("\x1b[{r};3H {disp} "));
                }
            }

            let (ref sel_label, ref sel_path) = videos[idx];
            let size_mb = fs::metadata(sel_path).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
            let mode_desc = match modes[mode_idx] {
                "pelagic" => "Pelagic (fusión con tema activo)",
                "mono" => "Monocromo (acento + mármol)",
                _ => "TrueColor RGB (colores originales en ASCII)",
            };
            buf.push_str(&format!(
                "\x1b[4;{right_col}H\x1b[1m{}\x1b[0m  \x1b[2m({size_mb:.1} MB)\x1b[0m",
                sel_label.chars().take(42).collect::<String>()
            ));
            buf.push_str(&format!(
                "\x1b[5;{right_col}H{acc}Modo Color [c]:\x1b[0m {mode_desc}   {acc}FPS [f]:\x1b[0m {} fps",
                fps_opts[fps_idx]
            ));

            if current_sixel.is_none() {
                let mid_r = (rows / 2).max(9);
                buf.push_str(&format!(
                    "\x1b[{mid_r};{right_col}H\x1b[2m{SHARK}  Extrayendo fotograma del video...\x1b[0m\
                     \x1b[{};{right_col}H\x1b[2m   (Podés presionar Enter igual para aplicar)\x1b[0m",
                    mid_r + 2
                ));
            }

            buf.push_str(&format!("\x1b[{};3H\x1b[2m{}\x1b[0m", rows - 2, "─".repeat(cols.saturating_sub(4) as usize)));
            buf.push_str(&format!(
                "\x1b[{};3H{acc}↑/↓\x1b[0m\x1b[2m elegir  ·  \x1b[0m{acc}Enter\x1b[0m\x1b[2m activar ASCII  ·  \x1b[0m{acc}c\x1b[0m\x1b[2m color  ·  \x1b[0m{acc}f\x1b[0m\x1b[2m fps  ·  \x1b[0m{acc}s\x1b[0m\x1b[2m volver a estático  ·  \x1b[0m{acc}Esc\x1b[0m\x1b[2m salir\x1b[0m",
                rows - 1
            ));

            let mut out = io::stdout().lock();
            let _ = out.write_all(buf.as_bytes());
            if let Some(ref six) = current_sixel {
                let _ = write!(out, "\x1b[7;{right_col}H");
                let _ = out.write_all(six);
            }
            let _ = out.flush();
        }

        match poll_key(25) {
            Key::Esc => break,
            Key::Up => {
                idx = if idx == 0 { videos.len() - 1 } else { idx - 1 };
                dirty_ui = true;
                dirty_img = true;
            }
            Key::Down => {
                idx = (idx + 1) % videos.len();
                dirty_ui = true;
                dirty_img = true;
            }
            Key::ColorMode => {
                mode_idx = (mode_idx + 1) % modes.len();
                dirty_ui = true;
            }
            Key::FpsMode => {
                fps_idx = (fps_idx + 1) % fps_opts.len();
                dirty_ui = true;
            }
            Key::StopLive => {
                crate::ascii_live::stop_live();
                break;
            }
            Key::Enter => {
                let (_, ref sel_path) = videos[idx];
                let exe = std::env::current_exe().unwrap_or_else(|_| root.join("bin/lamna"));
                let _ = Command::new("pkill").args(["-f", "lamna live-daemon"]).output();
                let _ = Command::new("niri")
                    .args([
                        "msg", "action", "spawn", "--",
                        exe.to_str().unwrap_or("lamna"),
                        "live-daemon",
                        sel_path.to_str().unwrap_or(""),
                        modes[mode_idx],
                        &fps_opts[fps_idx].to_string(),
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                break;
            }
            _ => {}
        }
    }
}

/// Lee un byte de stdin (con timeout). Usado por las TUIs de `tui.rs`.
pub fn poll_byte(timeout_ms: i32) -> Option<u8> {
    let mut pfd = PollFd { fd: 0, events: POLLIN, revents: 0 };
    let rc = unsafe { poll(&mut pfd, 1, timeout_ms) };
    if rc <= 0 || (pfd.revents & POLLIN) == 0 {
        return None;
    }
    let mut b = [0u8; 1];
    let n = unsafe { read(0, b.as_mut_ptr(), 1) };
    if n <= 0 { None } else { Some(b[0]) }
}
