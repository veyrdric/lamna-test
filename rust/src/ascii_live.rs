use crate::theme::{hex_to_rgb, lamna_root, parse_simple_toml};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

extern "C" {
    fn lamna_wl_init(out_max_w: *mut u32, out_max_h: *mut u32) -> i32;
    fn lamna_wl_present(src_xrgb: *const u32, src_w: u32, src_h: u32) -> i32;
    fn lamna_wl_pump() -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
}

const SIGSTOP: i32 = 19;
const SIGCONT: i32 = 18;

// 6x12px cell = 320x100 crisp ASCII characters on 1920x1200 (2.1x sharper detail, every letter legible!)
const CELL_W: usize = 6;
const CELL_H: usize = 12;
const DENSITY_COUNT: usize = 16;
// 16 density glyphs (ZERO solid '█' blocks!) + 4 directional Sobel contour glyphs: | - / \
const TOTAL_GLYPHS: usize = 20;
const EDGE_VERT: usize = 16;  // |
const EDGE_HORIZ: usize = 17; // -
const EDGE_DIAG1: usize = 18; // /
const EDGE_DIAG2: usize = 19; // \

fn rasterize_char(ch: &str) -> Option<[u8; CELL_W * CELL_H]> {
    let label = match ch {
        "%" => "%%",
        "\\" => "\\\\",
        other => other,
    };
    let out = Command::new("magick")
        .args([
            "-size", &format!("{CELL_W}x{CELL_H}"),
            "-background", "black",
            "-fill", "white",
            "-font", "JetBrainsMono-NF-Bold",
            "-pointsize", "10",
            "-gravity", "center",
            &format!("label:{label}"),
            "-depth", "8",
            "gray:-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;

    if out.status.success() && out.stdout.len() >= CELL_W * CELL_H {
        let mut buf = [0u8; CELL_W * CELL_H];
        buf.copy_from_slice(&out.stdout[..CELL_W * CELL_H]);
        // Normalize peak glyph alpha to 255 so thin characters stay crisp and readable
        let max_a = buf.iter().copied().max().unwrap_or(0) as u32;
        if max_a > 32 {
            for px in &mut buf {
                *px = ((*px as u32 * 255) / max_a).min(255) as u8;
            }
        }
        Some(buf)
    } else {
        None
    }
}

/// Builds 16 pure-ASCII density glyphs (sorted by actual visual ink coverage, NO solid blocks!)
/// plus 4 directional Sobel edge strokes (|, -, /, \) for crisp silhouette recognition.
fn build_glyph_atlas() -> [[u8; CELL_W * CELL_H]; TOTAL_GLYPHS] {
    let candidates = [".", "·", ":", ";", "-", "~", "+", "=", "*", "v", "o", "x", "%", "#", "&", "@"];
    let mut atlas = [[0u8; CELL_W * CELL_H]; TOTAL_GLYPHS];

    let mut rendered: Vec<(u32, [u8; CELL_W * CELL_H])> = Vec::with_capacity(15);
    for ch in &candidates[..15] {
        if let Some(g) = rasterize_char(ch) {
            let ink: u32 = g.iter().map(|v| *v as u32).sum();
            rendered.push((ink, g));
        }
    }
    // Sort strictly by measured visual ink density so shading ramps smoothly without jumps!
    rendered.sort_by_key(|(ink, _)| *ink);
    for (i, (_, g)) in rendered.into_iter().enumerate() {
        if i + 1 < DENSITY_COUNT {
            atlas[i + 1] = g;
        }
    }

    for (slot, ch) in [(EDGE_VERT, "|"), (EDGE_HORIZ, "-"), (EDGE_DIAG1, "/"), (EDGE_DIAG2, "\\")] {
        if let Some(g) = rasterize_char(ch) {
            atlas[slot] = g;
        }
    }
    atlas
}

fn read_theme_colors() -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    let root = lamna_root();
    let slug = fs::read_to_string(root.join("state/current-theme"))
        .unwrap_or_else(|_| "pieta".to_string())
        .trim()
        .to_string();
    if let Ok(txt) = fs::read_to_string(root.join("themes").join(slug).join("colors.toml")) {
        let m = parse_simple_toml(&txt);
        let bg = m.get("darker_background").or_else(|| m.get("background")).map(|s| hex_to_rgb(s)).unwrap_or((10, 14, 20));
        let fg = m.get("foreground").map(|s| hex_to_rgb(s)).unwrap_or((207, 208, 212));
        let acc = m.get("accent").map(|s| hex_to_rgb(s)).unwrap_or((200, 45, 64));
        return (bg, fg, acc);
    }
    ((10, 14, 20), (207, 208, 212), (200, 45, 64))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    TrueColor,
    Pelagic,
    Mono,
}

impl ColorMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "pelagic" | "theme" => Self::Pelagic,
            "mono" => Self::Mono,
            _ => Self::TrueColor,
        }
    }
}

pub fn run_daemon(video_path: &Path, mode_str: &str, fps: u32) {
    if !video_path.exists() {
        eprintln!("[lamna-live] Video no encontrado: {}", video_path.display());
        return;
    }

    let _ = Command::new("pkill").args(["-x", "awww-daemon"]).output();
    let _ = Command::new("pkill").args(["-x", "swaybg"]).output();

    let mut max_w: u32 = 1920;
    let mut max_h: u32 = 1200;
    let outs = unsafe { lamna_wl_init(&mut max_w, &mut max_h) };
    if outs <= 0 {
        eprintln!("[lamna-live] No se pudo conectar a wlr-layer-shell ({outs})");
        return;
    }

    let fb_w = (max_w as usize / CELL_W) * CELL_W;
    let fb_h = (max_h as usize / CELL_H) * CELL_H;
    let cols = fb_w / CELL_W;
    let rows = fb_h / CELL_H;

    let atlas = build_glyph_atlas();
    let mode = ColorMode::from_str(mode_str);
    let fps = fps.clamp(8, 60);

    // Smooth non-clipping gamma 0.86 LUT: lifts dark midtones WITHOUT blowing out highlights to white!
    let mut gamma_lut = [0u32; 256];
    for (i, slot) in gamma_lut.iter_mut().enumerate() {
        let norm = (i as f32 / 255.0).powf(0.86);
        *slot = (norm * 255.0).round().clamp(0.0, 255.0) as u32;
    }

    let root = lamna_root();
    let _ = fs::create_dir_all(root.join("state"));
    let _ = fs::write(
        root.join("state/live-wallpaper"),
        format!("{}\n{}\n{}\n", video_path.display(), mode_str, fps),
    );

    let vf = format!("scale={cols}:{rows}:flags=area,fps={fps}");
    let mut ff = match Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-loglevel", "quiet",
            "-threads", "2",
            "-stream_loop", "-1",
            "-re",
            "-i", video_path.to_str().unwrap_or(""),
            "-vf", &vf,
            "-f", "rawvideo",
            "-pix_fmt", "rgb24",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[lamna-live] Error al iniciar ffmpeg: {e}");
            return;
        }
    };

    let ff_pid = ff.id() as i32;
    let mut stdout = ff.stdout.take().unwrap();
    let mut rgb_buf = vec![0u8; cols * rows * 3];
    let mut lum_grid = vec![0i32; cols * rows];
    let mut xrgb_fb = vec![0u32; fb_w * fb_h];

    let mut frame_counter: u64 = 0;
    let (mut bg_rgb, mut fg_rgb, mut acc_rgb) = read_theme_colors();
    let mut paused = false;

    loop {
        if frame_counter % (fps as u64) == 0 {
            let frenzy = fs::read_to_string(root.join("state/frenzy"))
                .unwrap_or_default()
                .trim() == "on";
            if frenzy {
                if !paused {
                    unsafe { kill(ff_pid, SIGSTOP) };
                    paused = true;
                }
                let _ = unsafe { lamna_wl_pump() };
                thread::sleep(Duration::from_millis(500));
                continue;
            } else if paused {
                unsafe { kill(ff_pid, SIGCONT) };
                paused = false;
            }
            let (b, f, a) = read_theme_colors();
            bg_rgb = b;
            fg_rgb = f;
            acc_rgb = a;
        }

        if stdout.read_exact(&mut rgb_buf).is_err() {
            break;
        }

        // Pass 1: Precompute perceptual luminance grid for Sobel contour detection
        for i in 0..(cols * rows) {
            let r = rgb_buf[i * 3] as i32;
            let g = rgb_buf[i * 3 + 1] as i32;
            let b = rgb_buf[i * 3 + 2] as i32;
            lum_grid[i] = (77 * r + 150 * g + 29 * b) >> 8;
        }

        let br_theme = bg_rgb.0 as u32;
        let bg_theme = bg_rgb.1 as u32;
        let bb_theme = bg_rgb.2 as u32;

        // Pass 2: Render crisp directional + tonal ASCII with subtle 22% color underlay
        for cy in 0..rows {
            let py_base = cy * CELL_H;
            for cx in 0..cols {
                let ci = cy * cols + cx;
                let r_raw = rgb_buf[ci * 3] as u32;
                let g_raw = rgb_buf[ci * 3 + 1] as u32;
                let b_raw = rgb_buf[ci * 3 + 2] as u32;
                let lum = lum_grid[ci].clamp(0, 255) as usize;

                // Compute cell color (preserving hue & saturation without clipping highlights to white!)
                let (cr, cg, cb) = match mode {
                    ColorMode::TrueColor => (
                        gamma_lut[r_raw as usize],
                        gamma_lut[g_raw as usize],
                        gamma_lut[b_raw as usize],
                    ),
                    ColorMode::Pelagic => {
                        let hi = lum as u32;
                        let tr = ((fg_rgb.0 as u32 * (255 - hi) + acc_rgb.0 as u32 * hi) >> 8).min(255);
                        let tg = ((fg_rgb.1 as u32 * (255 - hi) + acc_rgb.1 as u32 * hi) >> 8).min(255);
                        let tb = ((fg_rgb.2 as u32 * (255 - hi) + acc_rgb.2 as u32 * hi) >> 8).min(255);
                        (
                            ((gamma_lut[r_raw as usize] * 165 + tr * 91) >> 8).min(255),
                            ((gamma_lut[g_raw as usize] * 165 + tg * 91) >> 8).min(255),
                            ((gamma_lut[b_raw as usize] * 165 + tb * 91) >> 8).min(255),
                        )
                    }
                    ColorMode::Mono => {
                        let hi = lum as u32;
                        let mr = ((fg_rgb.0 as u32 * (255 - hi / 2) + acc_rgb.0 as u32 * (hi / 2)) >> 8).min(255);
                        let mg = ((fg_rgb.1 as u32 * (255 - hi / 2) + acc_rgb.1 as u32 * (hi / 2)) >> 8).min(255);
                        let mb = ((fg_rgb.2 as u32 * (255 - hi / 2) + acc_rgb.2 as u32 * (hi / 2)) >> 8).min(255);
                        ( (mr * (hi + 55) / 310).min(255), (mg * (hi + 55) / 310).min(255), (mb * (hi + 55) / 310).min(255) )
                    }
                };

                // Subtle 22% tonal background underlay per cell: preserves full image readability
                // while crisp ASCII glyphs carry the texture & highlights!
                let cell_br = (br_theme * 200 + cr * 56) >> 8;
                let cell_bg = (bg_theme * 200 + cg * 56) >> 8;
                let cell_bb = (bb_theme * 200 + cb * 56) >> 8;
                let cell_bg_px = (cell_br << 16) | (cell_bg << 8) | cell_bb;

                // 3x3 Sobel edge detector for crisp directional contour strokes (| - / \)
                let mut g_idx = (gamma_lut[lum] as usize * DENSITY_COUNT) >> 8;
                if cx > 0 && cx + 1 < cols && cy > 0 && cy + 1 < rows {
                    let tl = lum_grid[(cy - 1) * cols + (cx - 1)];
                    let tc = lum_grid[(cy - 1) * cols + cx];
                    let tr = lum_grid[(cy - 1) * cols + (cx + 1)];
                    let ml = lum_grid[cy * cols + (cx - 1)];
                    let mr = lum_grid[cy * cols + (cx + 1)];
                    let bl = lum_grid[(cy + 1) * cols + (cx - 1)];
                    let bc = lum_grid[(cy + 1) * cols + cx];
                    let br = lum_grid[(cy + 1) * cols + (cx + 1)];

                    let gx = -tl + tr - 2 * ml + 2 * mr - bl + br;
                    let gy = -tl - 2 * tc - tr + bl + 2 * bc + br;
                    let mag_sq = gx * gx + gy * gy;

                    // Strong visual contour -> replace generic density char with crisp directional stroke!
                    if mag_sq > 18_500 {
                        let ax = gx.abs();
                        let ay = gy.abs();
                        // Gradient is perpendicular to the visual edge direction!
                        g_idx = if ax > ay * 2 {
                            EDGE_VERT
                        } else if ay > ax * 2 {
                            EDGE_HORIZ
                        } else if (gx > 0 && gy > 0) || (gx < 0 && gy < 0) {
                            EDGE_DIAG1 // '/' edge has (+,+) or (-,-) normal
                        } else {
                            EDGE_DIAG2 // '\' edge
                        };
                    }
                }

                let px_base = cx * CELL_W;
                if g_idx == 0 {
                    for gy in 0..CELL_H {
                        let fb_row = (py_base + gy) * fb_w + px_base;
                        for gx in 0..CELL_W {
                            xrgb_fb[fb_row + gx] = cell_bg_px;
                        }
                    }
                    continue;
                }

                let glyph = &atlas[g_idx.min(TOTAL_GLYPHS - 1)];
                for gy in 0..CELL_H {
                    let fb_row = (py_base + gy) * fb_w + px_base;
                    let g_row = gy * CELL_W;
                    for gx in 0..CELL_W {
                        let a = glyph[g_row + gx] as u32;
                        if a == 0 {
                            xrgb_fb[fb_row + gx] = cell_bg_px;
                        } else {
                            let ia = 255 - a;
                            let or = (cr * a + cell_br * ia) >> 8;
                            let og = (cg * a + cell_bg * ia) >> 8;
                            let ob = (cb * a + cell_bb * ia) >> 8;
                            xrgb_fb[fb_row + gx] = (or << 16) | (og << 8) | ob;
                        }
                    }
                }
            }
        }

        if unsafe { lamna_wl_present(xrgb_fb.as_ptr(), fb_w as u32, fb_h as u32) } < 0 {
            break;
        }
        frame_counter = frame_counter.wrapping_add(1);
    }

    let _ = ff.kill();
}

pub fn stop_live() {
    let root = lamna_root();
    let _ = fs::remove_file(root.join("state/live-wallpaper"));
    let _ = Command::new("pkill").args(["-f", "lamna live-daemon"]).output();
    let _ = Command::new("niri")
        .args([
            "msg", "action", "spawn", "--",
            root.join("scripts/start-wallpaper.sh").to_str().unwrap_or(""),
        ])
        .status();
}
