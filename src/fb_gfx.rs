use fontdue::{Font, FontSettings};
use image::{imageops::FilterType, GenericImageView, ImageBuffer, Rgba};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const W: usize = 512;
pub const H: usize = 288;

static FONT_DISPLAY_BYTES: &[u8] = include_bytes!("../assets/fonts/Bangers-Regular.ttf");
static FONT_BODY_BYTES: &[u8] = include_bytes!("../assets/fonts/Cabin-Bold.ttf");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum Btn {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    Start,
    Select,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisplayConfig {
    pub preset: String, // "es_match" | "full_pal" | "custom"
    pub offset_x: i32,
    pub offset_y: i32,
    pub width: i32,  // 0 = auto from display info
    pub height: i32, // 0 = auto from display info
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            preset: "es_match".into(),
            offset_x: 0,
            offset_y: 0,
            width: 0,
            height: 0,
        }
    }
}

pub fn shared_display_cfg_path() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/pi"))
        .join(".config/hexadeck/display.json")
}

pub fn load_display_cfg() -> DisplayConfig {
    let p = shared_display_cfg_path();
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(c) = serde_json::from_str::<DisplayConfig>(&raw) {
            return c;
        }
    }
    DisplayConfig::default()
}

pub fn save_display_cfg(cfg: &DisplayConfig) {
    let p = shared_display_cfg_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(p, raw);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

pub struct FontStore {
    pub display: Font,
    pub body: Font,
    cache: HashMap<(bool, u16, char), (fontdue::Metrics, Vec<u8>)>,
    cap_mid_cache: HashMap<(bool, u16), i32>,
}

impl FontStore {
    pub fn new() -> Self {
        let display = Font::from_bytes(FONT_DISPLAY_BYTES, FontSettings::default()).expect("Bangers");
        let body = Font::from_bytes(FONT_BODY_BYTES, FontSettings::default()).expect("Cabin-Bold");
        Self {
            display,
            body,
            cache: HashMap::with_capacity(512),
            cap_mid_cache: HashMap::with_capacity(32),
        }
    }

    pub fn glyph(&mut self, is_display: bool, size: u16, ch: char) -> &(fontdue::Metrics, Vec<u8>) {
        self.cache.entry((is_display, size, ch)).or_insert_with(|| {
            let f = if is_display { &self.display } else { &self.body };
            f.rasterize(ch, size as f32)
        })
    }

    pub fn measure_width(&mut self, is_display: bool, size: u16, text: &str) -> i32 {
        let mut w = 0.0f32;
        for ch in text.chars() {
            let (m, _) = self.glyph(is_display, size, ch);
            w += m.advance_width;
        }
        w.round() as i32
    }

    /// Returns `(ink_left, ink_right)` relative to `x = 0` for pixel-accurate visual centering.
    pub fn measure_ink_x(&mut self, is_display: bool, size: u16, text: &str) -> (i32, i32) {
        let mut cx = 0i32;
        let mut min_x = i32::MAX;
        let mut max_x = i32::MIN;
        for ch in text.chars() {
            let (m, _) = self.glyph(is_display, size, ch);
            if m.width > 0 && m.height > 0 {
                min_x = min_x.min(cx + m.xmin);
                max_x = max_x.max(cx + m.xmin + m.width as i32);
            }
            cx += m.advance_width.round() as i32;
        }
        if min_x == i32::MAX {
            (0, cx)
        } else {
            (min_x, max_x)
        }
    }

    /// Visual vertical midpoint offset relative to baseline `0` for uppercase cap-height (`"HMX0"`).
    /// Using cap-height keeps sibling buttons/labels aligned on a shared baseline.
    pub fn cap_mid_offset(&mut self, is_display: bool, size: u16) -> i32 {
        if let Some(&v) = self.cap_mid_cache.get(&(is_display, size)) {
            return v;
        }
        let mut min_y = i32::MAX;
        let mut max_y = i32::MIN;
        for ch in ['H', 'M', 'X', '0'] {
            let (m, _) = self.glyph(is_display, size, ch);
            if m.height > 0 {
                let top = -(m.ymin + m.height as i32);
                let bot = -m.ymin;
                min_y = min_y.min(top);
                max_y = max_y.max(bot);
            }
        }
        let mid = if min_y == i32::MAX {
            -(size as i32) / 3
        } else {
            (min_y + max_y) / 2
        };
        self.cap_mid_cache.insert((is_display, size), mid);
        mid
    }

    /// Wraps `text` cleanly by measured pixel width rather than guessed char counts.
    pub fn wrap_lines(&mut self, is_display: bool, size: u16, text: &str, max_px: i32, max_lines: usize) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for w in text.split_whitespace() {
            let cand = if cur.is_empty() {
                w.to_string()
            } else {
                format!("{} {}", cur, w)
            };
            if self.measure_width(is_display, size, &cand) > max_px && !cur.is_empty() {
                lines.push(cur);
                cur = w.to_string();
                if lines.len() >= max_lines {
                    break;
                }
            } else {
                cur = cand;
            }
        }
        if lines.len() < max_lines && !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }
}

#[derive(Clone)]
pub struct Sprite {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

pub fn load_scaled_sprite(
    src_path: &Path,
    cache_dir: Option<&Path>,
    max_w: u32,
    max_h: u32,
    exact_fill: bool,
) -> Option<Sprite> {
    if !src_path.is_file() {
        return None;
    }

    let cache_file = cache_dir.map(|d| {
        let key_str = format!("{}|{}x{}|{}", src_path.display(), max_w, max_h, exact_fill as u8);
        let mut h: u64 = 0xcbf29ce484222325;
        for b in key_str.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        d.join(format!("{:016x}.bgra", h))
    });

    if let Some(ref cf) = cache_file {
        if let Ok(raw) = fs::read(cf) {
            if raw.len() >= 8 {
                let cw = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
                let ch = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
                if raw.len() == 8 + (cw * ch * 4) as usize {
                    return Some(Sprite {
                        w: cw,
                        h: ch,
                        bgra: raw[8..].to_vec(),
                    });
                }
            }
        }
    }

    let img = image::open(src_path).ok()?;
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return None;
    }

    let resized = if exact_fill {
        img.resize_exact(max_w, max_h, FilterType::Triangle)
    } else {
        img.resize(max_w, max_h, FilterType::Triangle)
    };
    let rgba = resized.to_rgba8();
    let (rw, rh) = rgba.dimensions();
    let mut bgra = Vec::with_capacity((rw * rh * 4) as usize);
    for px in rgba.pixels() {
        bgra.push(px[2]);
        bgra.push(px[1]);
        bgra.push(px[0]);
        bgra.push(px[3]);
    }

    if let Some(ref cf) = cache_file {
        if let Some(parent) = cf.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut blob = Vec::with_capacity(8 + bgra.len());
        blob.extend_from_slice(&rw.to_le_bytes());
        blob.extend_from_slice(&rh.to_le_bytes());
        blob.extend_from_slice(&bgra);
        let _ = fs::write(cf, blob);
    }

    Some(Sprite { w: rw, h: rh, bgra })
}

pub struct Canvas {
    pub buf: Vec<u8>,
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            buf: vec![0u8; W * H * 4],
        }
    }

    pub fn load_bgra(&mut self, src: &[u8]) {
        if src.len() == self.buf.len() {
            self.buf.copy_from_slice(src);
        }
    }

    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, c: [u8; 4], alpha: u8) {
        if alpha == 0 || x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return;
        }
        let idx = (y as usize * W + x as usize) * 4;
        if alpha == 255 {
            self.buf[idx] = c[0];
            self.buf[idx + 1] = c[1];
            self.buf[idx + 2] = c[2];
            self.buf[idx + 3] = 255;
            return;
        }
        let a = alpha as u16;
        let inv = 255 - a;
        self.buf[idx] = ((c[0] as u16 * a + self.buf[idx] as u16 * inv) / 255) as u8;
        self.buf[idx + 1] = ((c[1] as u16 * a + self.buf[idx + 1] as u16 * inv) / 255) as u8;
        self.buf[idx + 2] = ((c[2] as u16 * a + self.buf[idx + 2] as u16 * inv) / 255) as u8;
        self.buf[idx + 3] = 255;
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(W as i32);
        let y1 = (y + h).min(H as i32);
        if c[3] == 255 {
            for py in y0..y1 {
                let row_off = py as usize * W * 4;
                for px in x0..x1 {
                    let idx = row_off + px as usize * 4;
                    self.buf[idx..idx + 4].copy_from_slice(&c);
                }
            }
        } else {
            for py in y0..y1 {
                for px in x0..x1 {
                    self.blend_px(px, py, c, c[3]);
                }
            }
        }
    }

    pub fn draw_rect_thick(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: [u8; 4]) {
        self.fill_rect(x, y, w, t, c);
        self.fill_rect(x, y + h - t, w, t, c);
        self.fill_rect(x, y, t, h, c);
        self.fill_rect(x + w - t, y, t, h, c);
    }

    /// Procedural Neo-Pop halftone dot fill inside `[x, y, w, h]`.
    pub fn fill_halftone(&mut self, x: i32, y: i32, w: i32, h: i32, bg: [u8; 4], dot: [u8; 4], step: i32) {
        self.fill_rect(x, y, w, h, bg);
        let s = step.max(4);
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(W as i32);
        let y1 = (y + h).min(H as i32);
        let mut row_i = 0;
        let mut py = y0 + 2;
        while py < y1 {
            let stagger = if row_i % 2 == 1 { s / 2 } else { 0 };
            let mut px = x0 + 2 + stagger;
            while px + 1 < x1 {
                self.blend_px(px, py, dot, dot[3]);
                self.blend_px(px + 1, py, dot, dot[3]);
                self.blend_px(px, py + 1, dot, dot[3]);
                self.blend_px(px + 1, py + 1, dot, dot[3]);
                px += s;
            }
            py += s;
            row_i += 1;
        }
    }

    /// Draws Neo-Pop radial speed-burst wedge rays clipped to `[rx, ry, rw, rh]`.
    pub fn fill_speed_rays(
        &mut self,
        rx: i32,
        ry: i32,
        rw: i32,
        rh: i32,
        cx: i32,
        cy: i32,
        ray_col: [u8; 4],
        num_rays: usize,
    ) {
        let x0 = rx.max(0);
        let y0 = ry.max(0);
        let x1 = (rx + rw).min(W as i32);
        let y1 = (ry + rh).min(H as i32);
        let period = std::f32::consts::TAU / num_rays.max(4) as f32;
        for py in y0..y1 {
            let dy = (py - cy) as f32;
            for px in x0..x1 {
                let dx = (px - cx) as f32;
                let ang = dy.atan2(dx) + std::f32::consts::PI;
                let phase = (ang / period).fract();
                if phase < 0.42 {
                    self.blend_px(px, py, ray_col, ray_col[3]);
                }
            }
        }
    }

    pub fn draw_panel(&mut self, x: i32, y: i32, w: i32, h: i32, fill: [u8; 4], border: [u8; 4], ink: [u8; 4], shadow: i32) {
        if shadow > 0 {
            self.fill_rect(x + shadow, y + shadow, w, h, ink);
        }
        self.fill_rect(x, y, w, h, fill);
        self.draw_rect_thick(x, y, w, h, 2, border);
    }

    pub fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend_px(x, y, c, c[3]);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    pub fn draw_starburst(&mut self, cx: i32, cy: i32, r_out: i32, r_in: i32, spikes: usize, fill: [u8; 4], outline: [u8; 4]) {
        let total = spikes * 2;
        let mut pts = Vec::with_capacity(total);
        for i in 0..total {
            let ang = (i as f32) * std::f32::consts::TAU / (total as f32) - std::f32::consts::FRAC_PI_2;
            let r = if i % 2 == 0 { r_out as f32 } else { r_in as f32 };
            pts.push((cx + (ang.cos() * r) as i32, cy + (ang.sin() * r) as i32));
        }
        let min_y = pts.iter().map(|p| p.1).min().unwrap_or(cy).max(0);
        let max_y = pts.iter().map(|p| p.1).max().unwrap_or(cy).min(H as i32 - 1);
        for py in min_y..=max_y {
            let mut xs = Vec::new();
            for i in 0..total {
                let (x0, y0) = pts[i];
                let (x1, y1) = pts[(i + 1) % total];
                if (y0 <= py && y1 > py) || (y1 <= py && y0 > py) {
                    let t = (py - y0) as f32 / (y1 - y0) as f32;
                    xs.push((x0 as f32 + t * (x1 - x0) as f32).round() as i32);
                }
            }
            xs.sort_unstable();
            for pair in xs.chunks_exact(2) {
                for px in pair[0]..=pair[1] {
                    self.blend_px(px, py, fill, fill[3]);
                }
            }
        }
        for i in 0..total {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % total];
            self.draw_line(x0, y0, x1, y1, outline);
        }
    }

    pub fn blit_sprite(&mut self, sp: &Sprite, dx: i32, dy: i32, alpha_mul: u8) {
        let sw = sp.w as i32;
        let sh = sp.h as i32;
        for sy in 0..sh {
            let ty = dy + sy;
            if ty < 0 || ty >= H as i32 {
                continue;
            }
            for sx in 0..sw {
                let tx = dx + sx;
                if tx < 0 || tx >= W as i32 {
                    continue;
                }
                let s_idx = (sy as usize * sp.w as usize + sx as usize) * 4;
                let sa = sp.bgra[s_idx + 3];
                if sa == 0 {
                    continue;
                }
                let eff_a = if alpha_mul == 255 {
                    sa
                } else {
                    ((sa as u16 * alpha_mul as u16) / 255) as u8
                };
                self.blend_px(
                    tx,
                    ty,
                    [sp.bgra[s_idx], sp.bgra[s_idx + 1], sp.bgra[s_idx + 2], 255],
                    eff_a,
                );
            }
        }
    }

    pub fn blit_centered(&mut self, sp: &Sprite, cx: i32, cy: i32, alpha_mul: u8) {
        self.blit_sprite(sp, cx - sp.w as i32 / 2, cy - sp.h as i32 / 2, alpha_mul);
    }

    /// Downscales `sp` proportionally into `[rx, ry, rw, rh]` without allocating.
    pub fn blit_fit_in_rect(&mut self, sp: &Sprite, rx: i32, ry: i32, rw: i32, rh: i32) {
        if sp.w == 0 || sp.h == 0 || rw <= 0 || rh <= 0 {
            return;
        }
        let sw = sp.w as i32;
        let sh = sp.h as i32;
        let (tw, th) = if sw * rh >= sh * rw {
            (rw, ((sh * rw) / sw).max(1))
        } else {
            (((sw * rh) / sh).max(1), rh)
        };
        let ox = rx + (rw - tw) / 2;
        let oy = ry + (rh - th) / 2;
        for dy in 0..th {
            let sy = ((dy * sh) / th).clamp(0, sh - 1) as usize;
            let ty = oy + dy;
            for dx in 0..tw {
                let sx = ((dx * sw) / tw).clamp(0, sw - 1) as usize;
                let s_idx = (sy * sp.w as usize + sx) * 4;
                let sa = sp.bgra[s_idx + 3];
                if sa > 16 {
                    self.blend_px(
                        ox + dx,
                        ty,
                        [sp.bgra[s_idx], sp.bgra[s_idx + 1], sp.bgra[s_idx + 2], 255],
                        sa,
                    );
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, c: [u8; 4]) {
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.blend_px(cx + dx, cy + dy, c, c[3]);
                }
            }
        }
    }

    pub fn draw_circle_ring(&mut self, cx: i32, cy: i32, r_out: i32, r_in: i32, c: [u8; 4]) {
        let ro2 = r_out * r_out;
        let ri2 = r_in * r_in;
        for dy in -r_out..=r_out {
            for dx in -r_out..=r_out {
                let d2 = dx * dx + dy * dy;
                if d2 <= ro2 && d2 >= ri2 {
                    self.blend_px(cx + dx, cy + dy, c, c[3]);
                }
            }
        }
    }

    pub fn fill_diag_stripes(&mut self, rx: i32, ry: i32, rw: i32, rh: i32, c: [u8; 4], period: i32, thickness: i32) {
        let p = period.max(4);
        let x0 = rx.max(0);
        let y0 = ry.max(0);
        let x1 = (rx + rw).min(W as i32);
        let y1 = (ry + rh).min(H as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                if (px + py).rem_euclid(p) < thickness {
                    self.blend_px(px, py, c, c[3]);
                }
            }
        }
    }

    /// Procedural Neo-Pop console & media motif centered at `(cx, cy)` (zero third-party logos).
    pub fn draw_console_motif(&mut self, sys_name: &str, cx: i32, cy: i32, accent: [u8; 4], ink: [u8; 4], light: [u8; 4]) {
        match sys_name {
            "gba" | "gb" | "gbc" | "gamegear" | "ngp" | "ngpc" | "wonderswan" | "wonderswancolor" => {
                // Pocket handheld silhouette
                self.draw_panel(cx - 21, cy - 12, 42, 24, accent, ink, ink, 2);
                self.fill_rect(cx - 10, cy - 8, 20, 15, ink);
                self.fill_rect(cx - 8, cy - 6, 16, 11, light);
                // Left D-pad + Right A/B dots
                self.fill_rect(cx - 17, cy - 3, 2, 6, ink);
                self.fill_rect(cx - 19, cy - 1, 6, 2, ink);
                self.fill_rect(cx + 13, cy + 1, 3, 3, ink);
                self.fill_rect(cx + 16, cy - 3, 3, 3, ink);
            }
            "psx" | "segacd" | "dreamcast" | "pcengine" => {
                // Optical Disc Jewel Icon
                self.fill_circle(cx + 2, cy + 2, 16, ink);
                self.fill_circle(cx, cy, 16, light);
                self.draw_circle_ring(cx, cy, 16, 14, ink);
                self.fill_circle(cx, cy, 13, accent);
                self.fill_circle(cx, cy, 6, light);
                self.draw_circle_ring(cx, cy, 6, 4, ink);
                self.fill_circle(cx, cy, 3, ink);
            }
            "arcade" | "fba" | "neogeo" | "mame-libretro" | "mame-advmame" | "mame-mame4all" => {
                // Coin-Op Joystick & Action Buttons
                self.draw_panel(cx - 20, cy - 4, 40, 18, ink, accent, ink, 2);
                self.fill_rect(cx - 11, cy - 12, 3, 10, light);
                self.fill_circle(cx - 10, cy - 14, 5, [92, 86, 255, 255]);
                self.draw_circle_ring(cx - 10, cy - 14, 5, 4, ink);
                self.fill_circle(cx + 3, cy + 4, 3, accent);
                self.fill_circle(cx + 11, cy + 2, 3, light);
            }
            "ports" => {
                // App / Native Code Window
                self.draw_panel(cx - 18, cy - 13, 36, 26, ink, accent, ink, 2);
                self.fill_rect(cx - 16, cy - 11, 32, 6, accent);
                self.fill_rect(cx - 14, cy - 9, 2, 2, ink);
                self.fill_rect(cx - 10, cy - 9, 2, 2, ink);
                self.draw_line(cx - 11, cy, cx - 5, cy + 4, light);
                self.draw_line(cx - 5, cy + 4, cx - 11, cy + 8, light);
                self.fill_rect(cx - 2, cy + 7, 10, 2, accent);
            }
            "retropie" => {
                // System Gear Badge
                self.fill_circle(cx + 2, cy + 2, 14, ink);
                self.fill_circle(cx, cy, 14, accent);
                self.draw_circle_ring(cx, cy, 14, 12, ink);
                self.fill_circle(cx, cy, 6, ink);
                self.fill_circle(cx, cy, 3, light);
            }
            _ => {
                // Retro Game Cartridge + Label
                self.draw_panel(cx - 16, cy - 14, 32, 28, light, ink, ink, 2);
                self.fill_rect(cx - 16, cy - 14, 32, 4, ink);
                self.fill_rect(cx - 11, cy - 6, 22, 14, accent);
                self.draw_rect_thick(cx - 11, cy - 6, 22, 14, 1, ink);
                self.fill_rect(cx - 9, cy + 10, 18, 2, ink);
            }
        }
    }

    pub fn draw_text_at_baseline(
        &mut self,
        fs: &mut FontStore,
        x: i32,
        baseline: i32,
        size: u16,
        is_display: bool,
        c: [u8; 4],
        text: &str,
        min_x: i32,
        max_x: i32,
    ) {
        let mut cx = x;
        for ch in text.chars() {
            let (m, bmp) = fs.glyph(is_display, size, ch);
            let adv = m.advance_width.round() as i32;
            if cx + m.xmin + m.width as i32 > max_x && cx > min_x {
                break;
            }
            let gx = cx + m.xmin;
            let gy = baseline - m.height as i32 - m.ymin;
            for row in 0..m.height {
                for col in 0..m.width {
                    let tx = gx + col as i32;
                    if tx < min_x || tx >= max_x {
                        continue;
                    }
                    let cov = bmp[row * m.width + col];
                    if cov > 14 {
                        self.blend_px(tx, gy + row as i32, c, cov);
                    }
                }
            }
            cx += adv;
        }
    }

    /// Aligns text cleanly inside box `[rx, ry, rw, rh]` using cap-height vertical midpoint
    /// and actual visual ink bounds (`Left` / `Center` / `Right`), eliminating top/bottom drift.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_in_rect(
        &mut self,
        fs: &mut FontStore,
        rx: i32,
        ry: i32,
        rw: i32,
        rh: i32,
        size: u16,
        is_display: bool,
        fg: [u8; 4],
        outline: Option<[u8; 4]>,
        align: HAlign,
        text: &str,
    ) {
        let cap_mid = fs.cap_mid_offset(is_display, size);
        let baseline = ry + rh / 2 - cap_mid;
        let (ix0, ix1) = fs.measure_ink_x(is_display, size, text);
        let x = match align {
            HAlign::Left => rx - ix0.min(0),
            HAlign::Center => rx + rw / 2 - (ix0 + ix1) / 2,
            HAlign::Right => rx + rw - ix1,
        };
        let min_x = rx.max(0);
        let max_x = (rx + rw).min(W as i32);
        if let Some(out) = outline {
            for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)] {
                self.draw_text_at_baseline(fs, x + ox, baseline + oy, size, is_display, out, text, min_x, max_x);
            }
        }
        self.draw_text_at_baseline(fs, x, baseline, size, is_display, fg, text, min_x, max_x);
    }

    pub fn export_png(&self, path: &Path) -> Result<(), String> {
        let mut rgba = vec![0u8; W * H * 4];
        for (i, px) in self.buf.chunks_exact(4).enumerate() {
            let o = i * 4;
            rgba[o] = px[2];
            rgba[o + 1] = px[1];
            rgba[o + 2] = px[0];
            rgba[o + 3] = 255;
        }
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(W as u32, H as u32, rgba).ok_or("png buffer")?;
        img.save(path).map_err(|e| format!("png: {}", e))
    }
}

#[cfg(unix)]
pub mod sys_io {
    use super::{Btn, DisplayConfig};
    use std::collections::{HashMap, HashSet};
    use std::ffi::{c_void, CString};
    use std::fs::{self, File, OpenOptions};
    use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr;
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    #[repr(C)]
    struct VcRect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    }

    #[repr(C)]
    struct DispmanxAlpha {
        flags: u32,
        opacity: u32,
        mask: u32,
    }

    #[repr(C)]
    struct DispmanxModeInfo {
        width: i32,
        height: i32,
        transform: i32,
        input_format: i32,
        display_num: u32,
    }

    #[repr(C)]
    struct EglDispmanxWindow {
        element: u32,
        width: i32,
        height: i32,
    }

    const RTLD_LAZY: libc::c_int = 0x00001;
    const RTLD_GLOBAL: libc::c_int = 0x00100;

    /// Hardware VSYNC-locked Broadcom EGL + GLES2 backend over EGL_DISPMANX_WINDOW_T.
    /// Eliminates HVS/VCHIQ blank flashes by matching EmulationStation's native GPU swap path.
    pub struct BrcmEglOut {
        display: u32,
        element: u32,
        pub base_w: i32,
        pub base_h: i32,
        _win: Box<EglDispmanxWindow>,
        egl_dpy: *mut c_void,
        egl_ctx: *mut c_void,
        egl_surf: *mut c_void,
        tex: u32,
        fn_upd_start: unsafe extern "C" fn(i32) -> u32,
        fn_elem_chg_attr: unsafe extern "C" fn(u32, u32, u32, i32, u8, *const VcRect, *const VcRect, u32, i32) -> i32,
        fn_elem_rem: unsafe extern "C" fn(u32, u32) -> i32,
        fn_upd_sync: unsafe extern "C" fn(u32) -> i32,
        fn_disp_close: unsafe extern "C" fn(u32) -> i32,
        fn_egl_make_cur: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32,
        fn_egl_swap: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32,
        fn_egl_destroy_surf: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32,
        fn_egl_destroy_ctx: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32,
        fn_egl_term: unsafe extern "C" fn(*mut c_void) -> u32,
        fn_gl_bind_tex: unsafe extern "C" fn(u32, u32),
        fn_gl_tex_sub: unsafe extern "C" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void),
        fn_gl_draw_arr: unsafe extern "C" fn(u32, i32, i32),
    }

    unsafe impl Send for BrcmEglOut {}

    impl BrcmEglOut {
        unsafe fn sym<T: Copy>(lib: *mut c_void, name: &[u8]) -> Option<T> {
            let p = libc::dlsym(lib, name.as_ptr() as *const libc::c_char);
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute_copy(&p))
            }
        }

        unsafe fn compile_shader(
            fn_create: unsafe extern "C" fn(u32) -> u32,
            fn_src: unsafe extern "C" fn(u32, i32, *const *const libc::c_char, *const i32),
            fn_comp: unsafe extern "C" fn(u32),
            fn_get_iv: unsafe extern "C" fn(u32, u32, *mut i32),
            kind: u32,
            src: &[u8],
        ) -> Option<u32> {
            let sh = fn_create(kind);
            if sh == 0 {
                return None;
            }
            let ptr = src.as_ptr() as *const libc::c_char;
            let len = src.len() as i32;
            fn_src(sh, 1, &ptr, &len);
            fn_comp(sh);
            let mut ok = 0i32;
            fn_get_iv(sh, 0x8B81, &mut ok); // GL_COMPILE_STATUS
            if ok == 0 { None } else { Some(sh) }
        }

        fn open(dcfg: &DisplayConfig) -> Option<Self> {
            unsafe {
                let p_bcm = CString::new("/opt/vc/lib/libbcm_host.so").ok()?;
                let p_gl = CString::new("/opt/vc/lib/libbrcmGLESv2.so").ok()?;
                let p_egl = CString::new("/opt/vc/lib/libbrcmEGL.so").ok()?;
                let lib_bcm = libc::dlopen(p_bcm.as_ptr(), RTLD_LAZY | RTLD_GLOBAL);
                let lib_gl = libc::dlopen(p_gl.as_ptr(), RTLD_LAZY | RTLD_GLOBAL);
                let lib_egl = libc::dlopen(p_egl.as_ptr(), RTLD_LAZY | RTLD_GLOBAL);
                if lib_bcm.is_null() || lib_gl.is_null() || lib_egl.is_null() {
                    return None;
                }

                let fn_init: unsafe extern "C" fn() = Self::sym(lib_bcm, b"bcm_host_init\0")?;
                let fn_disp_open: unsafe extern "C" fn(u32) -> u32 = Self::sym(lib_bcm, b"vc_dispmanx_display_open\0")?;
                let fn_disp_info: unsafe extern "C" fn(u32, *mut DispmanxModeInfo) -> i32 = Self::sym(lib_bcm, b"vc_dispmanx_display_get_info\0")?;
                let fn_upd_start: unsafe extern "C" fn(i32) -> u32 = Self::sym(lib_bcm, b"vc_dispmanx_update_start\0")?;
                let fn_elem_add: unsafe extern "C" fn(u32, u32, i32, *const VcRect, u32, *const VcRect, u32, *const DispmanxAlpha, *const c_void, i32) -> u32 =
                    Self::sym(lib_bcm, b"vc_dispmanx_element_add\0")?;
                let fn_elem_chg_attr: unsafe extern "C" fn(u32, u32, u32, i32, u8, *const VcRect, *const VcRect, u32, i32) -> i32 =
                    Self::sym(lib_bcm, b"vc_dispmanx_element_change_attributes\0")?;
                let fn_elem_rem: unsafe extern "C" fn(u32, u32) -> i32 = Self::sym(lib_bcm, b"vc_dispmanx_element_remove\0")?;
                let fn_upd_sync: unsafe extern "C" fn(u32) -> i32 = Self::sym(lib_bcm, b"vc_dispmanx_update_submit_sync\0")?;
                let fn_disp_close: unsafe extern "C" fn(u32) -> i32 = Self::sym(lib_bcm, b"vc_dispmanx_display_close\0")?;

                let fn_egl_get_dpy: unsafe extern "C" fn(*mut c_void) -> *mut c_void = Self::sym(lib_egl, b"eglGetDisplay\0")?;
                let fn_egl_init: unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32 = Self::sym(lib_egl, b"eglInitialize\0")?;
                let fn_egl_choose: unsafe extern "C" fn(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32 = Self::sym(lib_egl, b"eglChooseConfig\0")?;
                let fn_egl_ctx: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void = Self::sym(lib_egl, b"eglCreateContext\0")?;
                let fn_egl_surf: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void = Self::sym(lib_egl, b"eglCreateWindowSurface\0")?;
                let fn_egl_make_cur: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32 = Self::sym(lib_egl, b"eglMakeCurrent\0")?;
                let fn_egl_swap_iv: unsafe extern "C" fn(*mut c_void, i32) -> u32 = Self::sym(lib_egl, b"eglSwapInterval\0")?;
                let fn_egl_swap: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32 = Self::sym(lib_egl, b"eglSwapBuffers\0")?;
                let fn_egl_destroy_surf: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32 = Self::sym(lib_egl, b"eglDestroySurface\0")?;
                let fn_egl_destroy_ctx: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32 = Self::sym(lib_egl, b"eglDestroyContext\0")?;
                let fn_egl_term: unsafe extern "C" fn(*mut c_void) -> u32 = Self::sym(lib_egl, b"eglTerminate\0")?;

                let fn_gl_create_sh: unsafe extern "C" fn(u32) -> u32 = Self::sym(lib_gl, b"glCreateShader\0")?;
                let fn_gl_sh_src: unsafe extern "C" fn(u32, i32, *const *const libc::c_char, *const i32) = Self::sym(lib_gl, b"glShaderSource\0")?;
                let fn_gl_comp_sh: unsafe extern "C" fn(u32) = Self::sym(lib_gl, b"glCompileShader\0")?;
                let fn_gl_get_sh_iv: unsafe extern "C" fn(u32, u32, *mut i32) = Self::sym(lib_gl, b"glGetShaderiv\0")?;
                let fn_gl_create_prog: unsafe extern "C" fn() -> u32 = Self::sym(lib_gl, b"glCreateProgram\0")?;
                let fn_gl_attach: unsafe extern "C" fn(u32, u32) = Self::sym(lib_gl, b"glAttachShader\0")?;
                let fn_gl_link: unsafe extern "C" fn(u32) = Self::sym(lib_gl, b"glLinkProgram\0")?;
                let fn_gl_use: unsafe extern "C" fn(u32) = Self::sym(lib_gl, b"glUseProgram\0")?;
                let fn_gl_get_attr: unsafe extern "C" fn(u32, *const libc::c_char) -> i32 = Self::sym(lib_gl, b"glGetAttribLocation\0")?;
                let fn_gl_get_uni: unsafe extern "C" fn(u32, *const libc::c_char) -> i32 = Self::sym(lib_gl, b"glGetUniformLocation\0")?;
                let fn_gl_uni1i: unsafe extern "C" fn(i32, i32) = Self::sym(lib_gl, b"glUniform1i\0")?;
                let fn_gl_en_attr: unsafe extern "C" fn(u32) = Self::sym(lib_gl, b"glEnableVertexAttribArray\0")?;
                let fn_gl_vptr: unsafe extern "C" fn(u32, i32, u32, u8, i32, *const c_void) = Self::sym(lib_gl, b"glVertexAttribPointer\0")?;
                let fn_gl_gen_tex: unsafe extern "C" fn(i32, *mut u32) = Self::sym(lib_gl, b"glGenTextures\0")?;
                let fn_gl_bind_tex: unsafe extern "C" fn(u32, u32) = Self::sym(lib_gl, b"glBindTexture\0")?;
                let fn_gl_tex_param: unsafe extern "C" fn(u32, u32, i32) = Self::sym(lib_gl, b"glTexParameteri\0")?;
                let fn_gl_tex_img: unsafe extern "C" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void) = Self::sym(lib_gl, b"glTexImage2D\0")?;
                let fn_gl_tex_sub: unsafe extern "C" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void) = Self::sym(lib_gl, b"glTexSubImage2D\0")?;
                let fn_gl_viewport: unsafe extern "C" fn(i32, i32, i32, i32) = Self::sym(lib_gl, b"glViewport\0")?;
                let fn_gl_draw_arr: unsafe extern "C" fn(u32, i32, i32) = Self::sym(lib_gl, b"glDrawArrays\0")?;

                fn_init();
                let display = fn_disp_open(0);
                if display == 0 {
                    return None;
                }
                let mut info = DispmanxModeInfo {
                    width: 678,
                    height: 542,
                    transform: 0,
                    input_format: 0,
                    display_num: 0,
                };
                if fn_disp_info(display, &mut info) != 0 || info.width <= 0 || info.height <= 0 {
                    info.width = 678;
                    info.height = 542;
                }

                let dst_rect = DispmanxOut::compute_dst_rect(info.width, info.height, dcfg);
                let src_rect = VcRect {
                    x: 0,
                    y: 0,
                    width: (super::W as i32) << 16,
                    height: (super::H as i32) << 16,
                };
                let alpha = DispmanxAlpha { flags: 1, opacity: 255, mask: 0 };
                let upd = fn_upd_start(0);
                let element = fn_elem_add(upd, display, 10, &dst_rect, 0, &src_rect, 0, &alpha, ptr::null(), 0);
                fn_upd_sync(upd);
                if element == 0 {
                    fn_disp_close(display);
                    return None;
                }

                let mut win = Box::new(EglDispmanxWindow {
                    element,
                    width: super::W as i32,
                    height: super::H as i32,
                });

                let egl_dpy = fn_egl_get_dpy(ptr::null_mut());
                if egl_dpy.is_null() || fn_egl_init(egl_dpy, ptr::null_mut(), ptr::null_mut()) == 0 {
                    let u = fn_upd_start(0);
                    fn_elem_rem(u, element);
                    fn_upd_sync(u);
                    fn_disp_close(display);
                    return None;
                }

                let cfg_attrs: [i32; 11] = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3040, 4, 0x3038];
                let mut cfg = ptr::null_mut();
                let mut num = 0i32;
                if fn_egl_choose(egl_dpy, cfg_attrs.as_ptr(), &mut cfg, 1, &mut num) == 0 || num == 0 || cfg.is_null() {
                    fn_egl_term(egl_dpy);
                    let u = fn_upd_start(0);
                    fn_elem_rem(u, element);
                    fn_upd_sync(u);
                    fn_disp_close(display);
                    return None;
                }

                let ctx_attrs: [i32; 3] = [0x3098, 2, 0x3038];
                let egl_ctx = fn_egl_ctx(egl_dpy, cfg, ptr::null_mut(), ctx_attrs.as_ptr());
                let egl_surf = fn_egl_surf(egl_dpy, cfg, (&mut *win as *mut EglDispmanxWindow) as *mut c_void, ptr::null());
                if egl_ctx.is_null() || egl_surf.is_null() || fn_egl_make_cur(egl_dpy, egl_surf, egl_surf, egl_ctx) == 0 {
                    if !egl_surf.is_null() { fn_egl_destroy_surf(egl_dpy, egl_surf); }
                    if !egl_ctx.is_null() { fn_egl_destroy_ctx(egl_dpy, egl_ctx); }
                    fn_egl_term(egl_dpy);
                    let u = fn_upd_start(0);
                    fn_elem_rem(u, element);
                    fn_upd_sync(u);
                    fn_disp_close(display);
                    return None;
                }
                fn_egl_swap_iv(egl_dpy, 1);

                let vs_src = b"attribute vec2 a_pos;\nattribute vec2 a_uv;\nvarying vec2 v_uv;\nvoid main(){ gl_Position = vec4(a_pos, 0.0, 1.0); v_uv = a_uv; }\n";
                let fs_src = b"precision mediump float;\nvarying vec2 v_uv;\nuniform sampler2D u_tex;\nvoid main(){ gl_FragColor = vec4(texture2D(u_tex, v_uv).rgb, 1.0); }\n";
                let vs = match Self::compile_shader(fn_gl_create_sh, fn_gl_sh_src, fn_gl_comp_sh, fn_gl_get_sh_iv, 0x8B31, vs_src) {
                    Some(s) => s,
                    None => return None,
                };
                let fs = match Self::compile_shader(fn_gl_create_sh, fn_gl_sh_src, fn_gl_comp_sh, fn_gl_get_sh_iv, 0x8B30, fs_src) {
                    Some(s) => s,
                    None => return None,
                };
                let prog = fn_gl_create_prog();
                fn_gl_attach(prog, vs);
                fn_gl_attach(prog, fs);
                fn_gl_link(prog);
                fn_gl_use(prog);

                let loc_pos = fn_gl_get_attr(prog, b"a_pos\0".as_ptr() as *const libc::c_char) as u32;
                let loc_uv = fn_gl_get_attr(prog, b"a_uv\0".as_ptr() as *const libc::c_char) as u32;
                let loc_tex = fn_gl_get_uni(prog, b"u_tex\0".as_ptr() as *const libc::c_char);
                fn_gl_uni1i(loc_tex, 0);

                // Keep static vertex arrays alive for GLES2 client-side attrib pointers
                static VERTS: [f32; 8] = [-1.0, 1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
                static UVS: [f32; 8] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0];
                fn_gl_en_attr(loc_pos);
                fn_gl_vptr(loc_pos, 2, 0x1406, 0, 0, VERTS.as_ptr() as *const c_void);
                fn_gl_en_attr(loc_uv);
                fn_gl_vptr(loc_uv, 2, 0x1406, 0, 0, UVS.as_ptr() as *const c_void);

                let mut tex = 0u32;
                fn_gl_gen_tex(1, &mut tex);
                fn_gl_bind_tex(0x0DE1, tex);
                fn_gl_tex_param(0x0DE1, 0x2801, 0x2600); // MIN_FILTER = NEAREST
                fn_gl_tex_param(0x0DE1, 0x2800, 0x2600); // MAG_FILTER = NEAREST
                fn_gl_tex_param(0x0DE1, 0x2802, 0x812F); // WRAP_S = CLAMP_TO_EDGE
                fn_gl_tex_param(0x0DE1, 0x2803, 0x812F); // WRAP_T = CLAMP_TO_EDGE
                fn_gl_tex_img(0x0DE1, 0, 0x80E1, super::W as i32, super::H as i32, 0, 0x80E1, 0x1401, ptr::null());
                fn_gl_viewport(0, 0, super::W as i32, super::H as i32);

                Some(Self {
                    display,
                    element,
                    base_w: info.width,
                    base_h: info.height,
                    _win: win,
                    egl_dpy,
                    egl_ctx,
                    egl_surf,
                    tex,
                    fn_upd_start,
                    fn_elem_chg_attr,
                    fn_elem_rem,
                    fn_upd_sync,
                    fn_disp_close,
                    fn_egl_make_cur,
                    fn_egl_swap,
                    fn_egl_destroy_surf,
                    fn_egl_destroy_ctx,
                    fn_egl_term,
                    fn_gl_bind_tex,
                    fn_gl_tex_sub,
                    fn_gl_draw_arr,
                })
            }
        }

        pub fn apply_display_cfg(&mut self, dcfg: &DisplayConfig) {
            let dst_rect = DispmanxOut::compute_dst_rect(self.base_w, self.base_h, dcfg);
            unsafe {
                let upd = (self.fn_upd_start)(0);
                // 1<<2 = ELEMENT_CHANGE_DEST_RECT
                (self.fn_elem_chg_attr)(upd, self.element, 4, 10, 255, &dst_rect, ptr::null(), 0, 0);
                (self.fn_upd_sync)(upd);
            }
        }

        fn present(&mut self, bgra: &[u8]) {
            unsafe {
                (self.fn_gl_bind_tex)(0x0DE1, self.tex);
                (self.fn_gl_tex_sub)(0x0DE1, 0, 0, 0, super::W as i32, super::H as i32, 0x80E1, 0x1401, bgra.as_ptr() as *const c_void);
                (self.fn_gl_draw_arr)(0x0005, 0, 4); // GL_TRIANGLE_STRIP
                (self.fn_egl_swap)(self.egl_dpy, self.egl_surf);
            }
        }
    }

    impl Drop for BrcmEglOut {
        fn drop(&mut self) {
            unsafe {
                (self.fn_egl_make_cur)(self.egl_dpy, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
                (self.fn_egl_destroy_surf)(self.egl_dpy, self.egl_surf);
                (self.fn_egl_destroy_ctx)(self.egl_dpy, self.egl_ctx);
                (self.fn_egl_term)(self.egl_dpy);
                let upd = (self.fn_upd_start)(0);
                (self.fn_elem_rem)(upd, self.element);
                (self.fn_upd_sync)(upd);
                (self.fn_disp_close)(self.display);
            }
        }
    }

    /// Double-buffered DispmanX overlay fallback when Broadcom EGL is unavailable.
    pub struct DispmanxOut {
        lib: *mut c_void,
        display: u32,
        resources: [u32; 2],
        front_idx: usize,
        element: u32,
        pub base_w: i32,
        pub base_h: i32,
        fn_res_write: unsafe extern "C" fn(u32, i32, i32, *const c_void, *const VcRect) -> i32,
        fn_res_del: unsafe extern "C" fn(u32) -> i32,
        fn_upd_start: unsafe extern "C" fn(i32) -> u32,
        fn_elem_add: unsafe extern "C" fn(u32, u32, i32, *const VcRect, u32, *const VcRect, u32, *const DispmanxAlpha, *const c_void, i32) -> u32,
        fn_elem_chg_src: unsafe extern "C" fn(u32, u32, u32) -> i32,
        fn_elem_rem: unsafe extern "C" fn(u32, u32) -> i32,
        fn_upd_sync: unsafe extern "C" fn(u32) -> i32,
        fn_disp_close: unsafe extern "C" fn(u32) -> i32,
    }

    impl DispmanxOut {
        unsafe fn sym<T: Copy>(lib: *mut c_void, name: &[u8]) -> Option<T> {
            let p = libc::dlsym(lib, name.as_ptr() as *const libc::c_char);
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute_copy(&p))
            }
        }

        fn compute_dst_rect(base_w: i32, base_h: i32, dcfg: &DisplayConfig) -> VcRect {
            match dcfg.preset.as_str() {
                "full_pal" => VcRect { x: -32, y: -18, width: 720, height: 576 },
                "fit_16_9" => {
                    let bw = base_w.max(320);
                    let bh = base_h.max(200);
                    let target_h = (bw * 9) / 16;
                    if target_h <= bh {
                        VcRect { x: 0, y: (bh - target_h) / 2, width: bw, height: target_h }
                    } else {
                        let target_w = (bh * 16) / 9;
                        VcRect { x: (bw - target_w) / 2, y: 0, width: target_w, height: bh }
                    }
                }
                "custom" => VcRect {
                    x: dcfg.offset_x,
                    y: dcfg.offset_y,
                    width: if dcfg.width > 0 { dcfg.width } else { base_w },
                    height: if dcfg.height > 0 { dcfg.height } else { base_h },
                },
                _ => VcRect { x: 0, y: 0, width: base_w, height: base_h },
            }
        }

        fn open(dcfg: &DisplayConfig) -> Option<Self> {
            unsafe {
                let lib_path = CString::new("/opt/vc/lib/libbcm_host.so").ok()?;
                let mut lib = libc::dlopen(lib_path.as_ptr(), libc::RTLD_LAZY);
                if lib.is_null() {
                    let fallback = CString::new("libbcm_host.so").ok()?;
                    lib = libc::dlopen(fallback.as_ptr(), libc::RTLD_LAZY);
                }
                if lib.is_null() {
                    return None;
                }

                let fn_init: unsafe extern "C" fn() = Self::sym(lib, b"bcm_host_init\0")?;
                let fn_disp_open: unsafe extern "C" fn(u32) -> u32 = Self::sym(lib, b"vc_dispmanx_display_open\0")?;
                let fn_disp_info: unsafe extern "C" fn(u32, *mut DispmanxModeInfo) -> i32 = Self::sym(lib, b"vc_dispmanx_display_get_info\0")?;
                let fn_res_create: unsafe extern "C" fn(i32, u32, u32, *mut u32) -> u32 = Self::sym(lib, b"vc_dispmanx_resource_create\0")?;
                let fn_res_write: unsafe extern "C" fn(u32, i32, i32, *const c_void, *const VcRect) -> i32 = Self::sym(lib, b"vc_dispmanx_resource_write_data\0")?;
                let fn_res_del: unsafe extern "C" fn(u32) -> i32 = Self::sym(lib, b"vc_dispmanx_resource_delete\0")?;
                let fn_upd_start: unsafe extern "C" fn(i32) -> u32 = Self::sym(lib, b"vc_dispmanx_update_start\0")?;
                let fn_elem_add: unsafe extern "C" fn(
                    u32, u32, i32, *const VcRect, u32, *const VcRect, u32, *const DispmanxAlpha, *const c_void, i32
                ) -> u32 = Self::sym(lib, b"vc_dispmanx_element_add\0")?;
                let fn_elem_chg_src: unsafe extern "C" fn(u32, u32, u32) -> i32 = Self::sym(lib, b"vc_dispmanx_element_change_source\0")?;
                let fn_elem_rem: unsafe extern "C" fn(u32, u32) -> i32 = Self::sym(lib, b"vc_dispmanx_element_remove\0")?;
                let fn_upd_sync: unsafe extern "C" fn(u32) -> i32 = Self::sym(lib, b"vc_dispmanx_update_submit_sync\0")?;
                let fn_disp_close: unsafe extern "C" fn(u32) -> i32 = Self::sym(lib, b"vc_dispmanx_display_close\0")?;

                fn_init();
                let display = fn_disp_open(0);
                if display == 0 {
                    libc::dlclose(lib);
                    return None;
                }
                let mut info = DispmanxModeInfo {
                    width: 678,
                    height: 542,
                    transform: 0,
                    input_format: 0,
                    display_num: 0,
                };
                if fn_disp_info(display, &mut info) != 0 || info.width <= 0 || info.height <= 0 {
                    info.width = 678;
                    info.height = 542;
                }

                let mut nh0 = 0u32;
                let mut nh1 = 0u32;
                let r0 = fn_res_create(44, super::W as u32, super::H as u32, &mut nh0);
                let r1 = fn_res_create(44, super::W as u32, super::H as u32, &mut nh1);
                if r0 == 0 || r1 == 0 {
                    if r0 != 0 { fn_res_del(r0); }
                    if r1 != 0 { fn_res_del(r1); }
                    fn_disp_close(display);
                    libc::dlclose(lib);
                    return None;
                }

                let dst_rect = Self::compute_dst_rect(info.width, info.height, dcfg);
                let src_rect = VcRect {
                    x: 0,
                    y: 0,
                    width: (super::W as i32) << 16,
                    height: (super::H as i32) << 16,
                };
                let alpha = DispmanxAlpha { flags: 1, opacity: 255, mask: 0 };
                let upd = fn_upd_start(0);
                let element = fn_elem_add(upd, display, 10, &dst_rect, r0, &src_rect, 0, &alpha, ptr::null(), 0);
                fn_upd_sync(upd);
                if element == 0 {
                    fn_res_del(r0);
                    fn_res_del(r1);
                    fn_disp_close(display);
                    libc::dlclose(lib);
                    return None;
                }

                Some(Self {
                    lib,
                    display,
                    resources: [r0, r1],
                    front_idx: 0,
                    element,
                    base_w: info.width,
                    base_h: info.height,
                    fn_res_write,
                    fn_res_del,
                    fn_upd_start,
                    fn_elem_add,
                    fn_elem_chg_src,
                    fn_elem_rem,
                    fn_upd_sync,
                    fn_disp_close,
                })
            }
        }

        pub fn apply_display_cfg(&mut self, dcfg: &DisplayConfig) {
            let dst_rect = Self::compute_dst_rect(self.base_w, self.base_h, dcfg);
            let src_rect = VcRect {
                x: 0,
                y: 0,
                width: (super::W as i32) << 16,
                height: (super::H as i32) << 16,
            };
            let alpha = DispmanxAlpha { flags: 1, opacity: 255, mask: 0 };
            let cur_res = self.resources[self.front_idx];
            unsafe {
                let upd = (self.fn_upd_start)(0);
                (self.fn_elem_rem)(upd, self.element);
                self.element = (self.fn_elem_add)(
                    upd,
                    self.display,
                    10,
                    &dst_rect,
                    cur_res,
                    &src_rect,
                    0,
                    &alpha,
                    ptr::null(),
                    0,
                );
                (self.fn_upd_sync)(upd);
            }
        }

        fn present(&mut self, bgra: &[u8]) {
            let back_idx = 1 - self.front_idx;
            let back_res = self.resources[back_idx];
            let rect = VcRect { x: 0, y: 0, width: super::W as i32, height: super::H as i32 };
            unsafe {
                (self.fn_res_write)(back_res, 44, (super::W * 4) as i32, bgra.as_ptr() as *const c_void, &rect);
                let upd = (self.fn_upd_start)(0);
                (self.fn_elem_chg_src)(upd, self.element, back_res);
                (self.fn_upd_sync)(upd);
            }
            self.front_idx = back_idx;
        }
    }

    impl Drop for DispmanxOut {
        fn drop(&mut self) {
            unsafe {
                let upd = (self.fn_upd_start)(0);
                (self.fn_elem_rem)(upd, self.element);
                (self.fn_upd_sync)(upd);
                (self.fn_res_del)(self.resources[0]);
                (self.fn_res_del)(self.resources[1]);
                (self.fn_disp_close)(self.display);
                libc::dlclose(self.lib);
            }
        }
    }

    pub enum Framebuffer {
        BrcmEgl(BrcmEglOut),
        Dispmanx(DispmanxOut),
        Fb0 {
            file: File,
            is_16bpp: bool,
            stride: usize,
            w: usize,
            h: usize,
            x_map: Vec<usize>,
            y_map: Vec<usize>,
            frame_buf: Vec<u8>,
        },
    }

    impl Framebuffer {
        pub fn open(dcfg: &DisplayConfig) -> Option<Self> {
            if let Some(egl) = BrcmEglOut::open(dcfg) {
                return Some(Framebuffer::BrcmEgl(egl));
            }
            if let Some(dx) = DispmanxOut::open(dcfg) {
                return Some(Framebuffer::Dispmanx(dx));
            }
            let file = OpenOptions::new().read(true).write(true).open("/dev/fb0").ok()?;
            // Query visible geometry via FBIOGET_VSCREENINFO (0x4600) so KMS HDMI /dev/fb0
            // doesn't accidentally double-height from virtual_size.
            let mut vinfo_raw = [0u32; 40];
            let has_vinfo = unsafe { libc::ioctl(file.as_raw_fd(), 0x4600, vinfo_raw.as_mut_ptr()) } == 0;
            let (mut w, mut h, mut bpp) = if has_vinfo && vinfo_raw[0] > 0 && vinfo_raw[1] > 0 {
                (vinfo_raw[0] as usize, vinfo_raw[1] as usize, vinfo_raw[6] as usize)
            } else {
                let vsize = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size").ok();
                let (vw, vh) = vsize
                    .and_then(|s| {
                        let mut p = s.trim().split(',');
                        Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?))
                    })
                    .unwrap_or((512, 288));
                let b = std::fs::read_to_string("/sys/class/graphics/fb0/bits_per_pixel")
                    .ok()
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .unwrap_or(32);
                (vw, vh, b)
            };
            if bpp != 16 {
                bpp = 32;
            }
            let stride = std::fs::read_to_string("/sys/class/graphics/fb0/stride")
                .ok()
                .and_then(|s| s.trim().parse::<usize>().ok())
                .unwrap_or(w * (bpp / 8));
            if w == 0 || h == 0 {
                w = 512;
                h = 288;
            }
            let x_map: Vec<usize> = (0..w).map(|x| (x * super::W) / w).collect();
            let y_map: Vec<usize> = (0..h).map(|y| (y * super::H) / h).collect();
            Some(Framebuffer::Fb0 {
                file,
                is_16bpp: bpp == 16,
                stride,
                w,
                h,
                x_map,
                y_map,
                frame_buf: vec![0u8; stride * h],
            })
        }

        pub fn apply_display_cfg(&mut self, dcfg: &DisplayConfig) {
            match self {
                Framebuffer::BrcmEgl(egl) => egl.apply_display_cfg(dcfg),
                Framebuffer::Dispmanx(dx) => dx.apply_display_cfg(dcfg),
                Framebuffer::Fb0 { .. } => {}
            }
        }

        pub fn base_dims(&self) -> (i32, i32) {
            match self {
                Framebuffer::BrcmEgl(egl) => (egl.base_w, egl.base_h),
                Framebuffer::Dispmanx(dx) => (dx.base_w, dx.base_h),
                Framebuffer::Fb0 { w, h, .. } => (*w as i32, *h as i32),
            }
        }

        pub fn present(&mut self, bgra: &[u8]) {
            match self {
                Framebuffer::BrcmEgl(egl) => egl.present(bgra),
                Framebuffer::Dispmanx(dx) => dx.present(bgra),
                Framebuffer::Fb0 {
                    file,
                    is_16bpp,
                    stride,
                    w,
                    h,
                    x_map,
                    y_map,
                    frame_buf,
                } => {
                    if file.seek(SeekFrom::Start(0)).is_err() {
                        return;
                    }
                    if !*is_16bpp && *stride == *w * 4 && *w == super::W && *h == super::H {
                        let _ = file.write_all(bgra);
                        return;
                    }
                    frame_buf.resize(*stride * *h, 0);
                    if *is_16bpp {
                        for (dy, &sy) in y_map.iter().enumerate() {
                            let src_row = sy * super::W * 4;
                            let dst_row = dy * *stride;
                            for (dx, &sx) in x_map.iter().enumerate() {
                                let s = src_row + sx * 4;
                                let b = (bgra[s] >> 3) as u16;
                                let g = (bgra[s + 1] >> 2) as u16;
                                let r = (bgra[s + 2] >> 3) as u16;
                                let rgb565 = (r << 11) | (g << 5) | b;
                                let d = dst_row + dx * 2;
                                frame_buf[d..d + 2].copy_from_slice(&rgb565.to_le_bytes());
                            }
                        }
                    } else {
                        for (dy, &sy) in y_map.iter().enumerate() {
                            let src_row = sy * super::W * 4;
                            let dst_row = dy * *stride;
                            for (dx, &sx) in x_map.iter().enumerate() {
                                let s = src_row + sx * 4;
                                let d = dst_row + dx * 4;
                                frame_buf[d..d + 4].copy_from_slice(&bgra[s..s + 4]);
                            }
                        }
                    }
                    let _ = file.write_all(frame_buf);
                }
            }
        }
    }

    const EVIOCGRAB: libc::c_ulong = 0x40044590;
    const EVIOCGABS_BASE: libc::c_ulong = 0x8018_4540;
    const EV_KEY: u16 = 1;
    const EV_ABS: u16 = 3;

    #[repr(C)]
    struct InputAbsInfo {
        value: i32,
        minimum: i32,
        maximum: i32,
        fuzz: i32,
        flat: i32,
        resolution: i32,
    }

    struct EvdevDevice {
        idx: usize,
        file: File,
        held: HashSet<u16>,
        abs_ranges: HashMap<u16, (i32, i32)>,
        hat_x: i8,
        hat_y: i8,
        stick_x: i8,
        stick_y: i8,
    }

    impl EvdevDevice {
        fn query_abs_range(&mut self, axis: u16) -> (i32, i32) {
            if let Some(&rng) = self.abs_ranges.get(&axis) {
                return rng;
            }
            let mut info = InputAbsInfo {
                value: 0,
                minimum: 0,
                maximum: 0,
                fuzz: 0,
                flat: 0,
                resolution: 0,
            };
            let ok = unsafe {
                libc::ioctl(
                    self.file.as_raw_fd(),
                    EVIOCGABS_BASE + axis as libc::c_ulong,
                    &mut info,
                )
            } == 0;
            let rng = if ok && info.maximum > info.minimum {
                (info.minimum, info.maximum)
            } else if axis == 16 || axis == 17 {
                (-1, 1)
            } else {
                (0, 255)
            };
            self.abs_ranges.insert(axis, rng);
            rng
        }
    }

    /// Maps GPIO keys, standard USB keyboards, USB gamepads (`BTN_GAMEPAD`/`BTN_JOYSTICK`),
    /// and D-Pad HAT / analog axes (`ABS_HAT0*`, `ABS_X`/`ABS_Y`) with live hot-plugging.
    pub struct EvdevReader {
        devs: Vec<EvdevDevice>,
        last_scan: Instant,
        repeat_due: Option<(Btn, Instant)>,
        x_hold_due: Option<(usize, u16, Instant)>,
    }

    impl EvdevReader {
        pub fn open_all() -> Self {
            let mut reader = Self {
                devs: Vec::new(),
                last_scan: Instant::now() - Duration::from_secs(2),
                repeat_due: None,
                x_hold_due: None,
            };
            reader.scan_hotplug();
            reader
        }

        fn scan_hotplug(&mut self) {
            self.last_scan = Instant::now();
            for idx in 0..64 {
                if self.devs.iter().any(|d| d.idx == idx) {
                    continue;
                }
                let p = format!("/dev/input/event{}", idx);
                if Path::new(&p).exists() {
                    if let Ok(f) = OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_NONBLOCK)
                        .open(&p)
                    {
                        unsafe {
                            libc::ioctl(f.as_raw_fd(), EVIOCGRAB, 1 as libc::c_int);
                        }
                        self.devs.push(EvdevDevice {
                            idx,
                            file: f,
                            held: HashSet::new(),
                            abs_ranges: HashMap::new(),
                            hat_x: 0,
                            hat_y: 0,
                            stick_x: 0,
                            stick_y: 0,
                        });
                    }
                }
            }
        }

        pub fn map_key_to_btn(code: u16) -> Option<Btn> {
            match code {
                103 | 544 => Some(Btn::Up),
                108 | 545 => Some(Btn::Down),
                105 | 546 => Some(Btn::Left),
                106 | 547 => Some(Btn::Right),
                44 | 57 | 96 | 304 | 288 => Some(Btn::A),
                45 | 1 | 14 | 305 | 289 => Some(Btn::B),
                30 | 33 | 111 | 307 | 306 | 290 => Some(Btn::X),
                31 | 308 | 291 => Some(Btn::Y),
                16 | 104 | 26 | 310 | 292 | 294 => Some(Btn::L1),
                17 | 109 | 27 | 311 | 293 | 295 => Some(Btn::R1),
                28 | 59 | 315 | 316 | 297 | 299 => Some(Btn::Start),
                54 | 15 | 314 | 296 | 298 => Some(Btn::Select),
                _ => None,
            }
        }

        fn is_nav_btn(b: Btn) -> bool {
            matches!(b, Btn::Up | Btn::Down | Btn::Left | Btn::Right | Btn::L1 | Btn::R1)
        }

        pub fn axis_to_dir(axis: u16, val: i32, min: i32, max: i32) -> i8 {
            if axis == 16 || axis == 17 || (max - min) <= 4 {
                return if val < 0 { -1 } else if val > 0 { 1 } else { 0 };
            }
            let mid = (min + max) / 2;
            let dz = ((max - min) / 4).max(1);
            if val <= mid - dz {
                -1
            } else if val >= mid + dz {
                1
            } else {
                0
            }
        }

        fn apply_dir_axis(
            old: &mut i8,
            new: i8,
            neg_btn: Btn,
            pos_btn: Btn,
            btns: &mut Vec<Btn>,
            repeat_due: &mut Option<(Btn, Instant)>,
        ) {
            if *old == new {
                return;
            }
            *old = new;
            if let Some((rb, _)) = *repeat_due {
                if rb == neg_btn || rb == pos_btn {
                    *repeat_due = None;
                }
            }
            if new != 0 {
                let b = if new < 0 { neg_btn } else { pos_btn };
                btns.push(b);
                *repeat_due = Some((b, Instant::now() + Duration::from_millis(190)));
            }
        }

        pub fn poll(&mut self) -> Vec<Btn> {
            if self.last_scan.elapsed() >= Duration::from_millis(500) {
                self.scan_hotplug();
            }

            #[cfg(target_pointer_width = "64")]
            const EV_SZ: usize = 24;
            #[cfg(not(target_pointer_width = "64"))]
            const EV_SZ: usize = 16;
            const OFF_TYPE: usize = EV_SZ - 8;
            const OFF_CODE: usize = EV_SZ - 6;
            const OFF_VAL: usize = EV_SZ - 4;

            let mut btns = Vec::new();
            let mut buf = [0u8; EV_SZ * 32];
            let mut dead_indices: Vec<usize> = Vec::new();

            for d in &mut self.devs {
                loop {
                    match d.file.read(&mut buf) {
                        Ok(0) => {
                            dead_indices.push(d.idx);
                            break;
                        }
                        Ok(n) => {
                            if n < EV_SZ {
                                break;
                            }
                            for ev in buf[..n].chunks_exact(EV_SZ) {
                                let ev_type = u16::from_le_bytes([ev[OFF_TYPE], ev[OFF_TYPE + 1]]);
                                let code = u16::from_le_bytes([ev[OFF_CODE], ev[OFF_CODE + 1]]);
                                let val = i32::from_le_bytes([
                                    ev[OFF_VAL],
                                    ev[OFF_VAL + 1],
                                    ev[OFF_VAL + 2],
                                    ev[OFF_VAL + 3],
                                ]);
                                if ev_type == EV_KEY {
                                    let btn = Self::map_key_to_btn(code);
                                    if val == 0 {
                                        d.held.remove(&code);
                                        if let Some((xidx, xcode, _)) = self.x_hold_due {
                                            if xidx == d.idx && xcode == code {
                                                self.x_hold_due = None;
                                            }
                                        }
                                        if let (Some(b), Some((rb, _))) = (btn, self.repeat_due) {
                                            if b == rb {
                                                self.repeat_due = None;
                                            }
                                        }
                                    } else if val == 1 {
                                        let is_new = d.held.insert(code);
                                        if let Some(b) = btn {
                                            if b == Btn::X {
                                                if is_new {
                                                    self.x_hold_due = Some((
                                                        d.idx,
                                                        code,
                                                        Instant::now() + Duration::from_millis(420),
                                                    ));
                                                }
                                                continue;
                                            }
                                            if is_new {
                                                btns.push(b);
                                                if Self::is_nav_btn(b) {
                                                    self.repeat_due = Some((
                                                        b,
                                                        Instant::now() + Duration::from_millis(190),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                } else if ev_type == EV_ABS {
                                    match code {
                                        16 => {
                                            let (mn, mx) = d.query_abs_range(16);
                                            let dir = Self::axis_to_dir(16, val, mn, mx);
                                            Self::apply_dir_axis(&mut d.hat_x, dir, Btn::Left, Btn::Right, &mut btns, &mut self.repeat_due);
                                        }
                                        17 => {
                                            let (mn, mx) = d.query_abs_range(17);
                                            let dir = Self::axis_to_dir(17, val, mn, mx);
                                            Self::apply_dir_axis(&mut d.hat_y, dir, Btn::Up, Btn::Down, &mut btns, &mut self.repeat_due);
                                        }
                                        0 => {
                                            let (mn, mx) = d.query_abs_range(0);
                                            let dir = Self::axis_to_dir(0, val, mn, mx);
                                            Self::apply_dir_axis(&mut d.stick_x, dir, Btn::Left, Btn::Right, &mut btns, &mut self.repeat_due);
                                        }
                                        1 => {
                                            let (mn, mx) = d.query_abs_range(1);
                                            let dir = Self::axis_to_dir(1, val, mn, mx);
                                            Self::apply_dir_axis(&mut d.stick_y, dir, Btn::Up, Btn::Down, &mut btns, &mut self.repeat_due);
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        Err(_) => {
                            dead_indices.push(d.idx);
                            break;
                        }
                    }
                }
            }

            if !dead_indices.is_empty() {
                self.devs.retain(|d| !dead_indices.contains(&d.idx));
                self.repeat_due = None;
                if let Some((xidx, _, _)) = self.x_hold_due {
                    if dead_indices.contains(&xidx) {
                        self.x_hold_due = None;
                    }
                }
            }

            if let Some((_, _, due)) = self.x_hold_due {
                if Instant::now() >= due {
                    self.x_hold_due = None;
                    btns.push(Btn::X);
                }
            }
            if let Some((rb, due)) = self.repeat_due {
                if Instant::now() >= due {
                    btns.push(rb);
                    self.repeat_due = Some((rb, Instant::now() + Duration::from_millis(55)));
                }
            }
            btns
        }
    }

    impl Drop for EvdevReader {
        fn drop(&mut self) {
            for d in &self.devs {
                unsafe {
                    libc::ioctl(d.file.as_raw_fd(), EVIOCGRAB, 0 as libc::c_int);
                }
            }
            unsafe {
                libc::tcflush(0, libc::TCIFLUSH);
            }
        }
    }

    pub struct SoundPlayer {
        tx: mpsc::Sender<PathBuf>,
    }

    impl SoundPlayer {
        pub fn new() -> Self {
            let (tx, rx) = mpsc::channel::<PathBuf>();
            thread::spawn(move || {
                while let Ok(mut wav) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        wav = newer;
                    }
                    if wav.is_file() {
                        let _ = Command::new("aplay")
                            .arg("-q")
                            .arg(&wav)
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status();
                    }
                }
            });
            Self { tx }
        }

        pub fn play(&self, wav_path: &Path) {
            let _ = self.tx.send(wav_path.to_path_buf());
        }
    }

    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    pub struct NetStatus {
        pub bt_on: bool,
        pub bt_connected: bool,
        pub wifi_on: bool,
        pub wifi_connected: bool,
    }

    pub fn query_net_status() -> NetStatus {
        let hci_present = Path::new("/sys/class/bluetooth/hci0").exists();
        let mut bt_unblocked = false;
        let mut wlan_unblocked = false;
        let mut wlan_rfkill_seen = false;
        if let Ok(entries) = fs::read_dir("/sys/class/rfkill") {
            for e in entries.flatten() {
                let p = e.path();
                if let Ok(kind) = fs::read_to_string(p.join("type")) {
                    let soft = fs::read_to_string(p.join("soft")).unwrap_or_default();
                    let hard = fs::read_to_string(p.join("hard")).unwrap_or_default();
                    let unblocked = soft.trim() == "0" && hard.trim() == "0";
                    match kind.trim() {
                        "bluetooth" if unblocked => bt_unblocked = true,
                        "wlan" => {
                            wlan_rfkill_seen = true;
                            if unblocked {
                                wlan_unblocked = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        let bt_on = hci_present && bt_unblocked;
        let mut bt_connected = false;
        if bt_on {
            if let Ok(entries) = fs::read_dir("/sys/class/bluetooth") {
                for e in entries.flatten() {
                    if let Some(name) = e.file_name().to_str() {
                        if name.starts_with("hci0:") {
                            bt_connected = true;
                            break;
                        }
                    }
                }
            }
        }

        let wlan_present = Path::new("/sys/class/net/wlan0").exists();
        let wifi_on = wlan_present && (wlan_unblocked || !wlan_rfkill_seen);
        let oper_up = fs::read_to_string("/sys/class/net/wlan0/operstate")
            .map(|s| s.trim() == "up")
            .unwrap_or(false);
        let has_route = fs::read_to_string("/proc/net/route")
            .map(|s| s.lines().any(|l| l.starts_with("wlan0\t")))
            .unwrap_or(false);
        let wifi_connected = wifi_on && oper_up && has_route;

        NetStatus {
            bt_on,
            bt_connected,
            wifi_on,
            wifi_connected,
        }
    }

    pub fn system_stats_text() -> String {
        let temp = fs::read_to_string("/sys/class/thermal/thermal_zone0/temp")
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .map(|t| format!("{:.1}C", t / 1000.0))
            .unwrap_or_else(|| "--C".into());
        let mem_avail = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("MemAvailable:"))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|v| v.parse::<u64>().ok())
            })
            .map(|kb| format!("{}MB free", kb / 1024))
            .unwrap_or_default();
        format!("{} | {}", temp, mem_avail)
    }

    fn active_usb_card() -> Option<String> {
        let s = fs::read_to_string("/etc/asound.conf").ok()?;
        for line in s.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("card ") {
                let c = rest.trim().to_string();
                if c != "0" && c.chars().all(|ch| ch.is_ascii_digit()) {
                    return Some(c);
                }
            }
        }
        None
    }

    pub fn query_audio_state() -> (u8, String, bool) {
        let asound = fs::read_to_string("/etc/asound.conf").unwrap_or_default();
        let usb_card = active_usb_card();
        let out_mode = if usb_card.is_some() {
            "USB Audio".into()
        } else if asound.contains("bluealsa") {
            "BT TWS".into()
        } else {
            "Speaker".into()
        };
        let (card, ctls): (String, &[&str]) = if let Some(uc) = usb_card {
            (uc, &["Speaker", "Headphone", "PCM", "Master"])
        } else {
            ("0".into(), &["Headphone"])
        };
        let mut vol = 90u8;
        for ctl in ctls {
            if let Ok(o) = Command::new("amixer").args(["-c", &card, "sget", ctl]).output() {
                if o.status.success() {
                    let txt = String::from_utf8_lossy(&o.stdout);
                    if let Some(l) = txt.find('[') {
                        if let Some(r) = txt[l + 1..].find('%') {
                            if let Ok(v) = txt[l + 1..l + 1 + r].parse::<u8>() {
                                vol = v;
                                break;
                            }
                        }
                    }
                }
            }
        }
        let pwm_mute = Command::new("systemctl")
            .args(["is-active", "--quiet", "pwm-idle-mute.service"])
            .status()
            .map(|st| st.success())
            .unwrap_or(false);
        (vol, out_mode, pwm_mute)
    }

    pub fn set_master_volume(pct: u8) {
        let clamped = pct.min(100);
        if let Some(uc) = active_usb_card() {
            for ctl in ["Speaker", "Headphone", "PCM", "Master"] {
                let _ = Command::new("amixer")
                    .args(["-q", "-c", &uc, "sset", ctl, &format!("{}%", clamped)])
                    .status();
            }
        } else {
            let _ = Command::new("amixer")
                .args(["-q", "-c", "0", "sset", "Headphone", &format!("{}%", clamped)])
                .status();
        }
    }

    pub fn trigger_bt_resync() -> String {
        let ok = Command::new("sudo")
            .args(["/usr/local/bin/bt-audio-switch.sh", "0"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok { "Audio Synced!".into() } else { "Sync Error".into() }
    }

    pub fn toggle_pwm_idle_mute(enable: bool) {
        let verb = if enable { "start" } else { "stop" };
        let _ = Command::new("sudo")
            .args(["systemctl", verb, "pwm-idle-mute.service"])
            .status();
    }

    pub fn toggle_bluetooth(enable: bool) -> (bool, String) {
        let rfkill = if Path::new("/usr/sbin/rfkill").exists() {
            "/usr/sbin/rfkill"
        } else {
            "rfkill"
        };
        if enable {
            let _ = Command::new("sudo").args([rfkill, "unblock", "bluetooth"]).status();
            let _ = Command::new("sudo").args(["systemctl", "start", "bluetooth", "bluealsa"]).status();
            (true, "Bluetooth Radio: ON".into())
        } else {
            let _ = Command::new("sudo").args([rfkill, "block", "bluetooth"]).status();
            let _ = Command::new("sudo").args(["/usr/local/bin/bt-audio-switch.sh", "0"]).status();
            (false, "Bluetooth Radio: OFF".into())
        }
    }

    pub fn toggle_wifi(enable: bool) -> (bool, String) {
        let rfkill = if Path::new("/usr/sbin/rfkill").exists() {
            "/usr/sbin/rfkill"
        } else {
            "rfkill"
        };
        if enable {
            let _ = Command::new("sudo").args([rfkill, "unblock", "wifi"]).status();
            let _ = Command::new("sudo").args(["ip", "link", "set", "wlan0", "up"]).status();
            let _ = Command::new("sudo").args(["wpa_cli", "-i", "wlan0", "reconfigure"]).status();
            (true, "Wi-Fi Radio: ON (Connecting...)".into())
        } else {
            let _ = Command::new("sudo").args([rfkill, "block", "wifi"]).status();
            (false, "Wi-Fi Radio: OFF".into())
        }
    }
}

#[cfg(not(unix))]
pub mod sys_io {
    use super::{Btn, DisplayConfig};
    use std::path::Path;
    pub struct Framebuffer;
    impl Framebuffer {
        pub fn open(_dcfg: &DisplayConfig) -> Option<Self> { None }
        pub fn apply_display_cfg(&mut self, _dcfg: &DisplayConfig) {}
        pub fn base_dims(&self) -> (i32, i32) { (678, 542) }
        pub fn present(&mut self, _bgra: &[u8]) {}
    }
    pub struct EvdevReader;
    impl EvdevReader {
        pub fn open_all() -> Self { Self }
        pub fn poll(&mut self) -> Vec<Btn> { Vec::new() }
    }
    pub struct SoundPlayer;
    impl SoundPlayer {
        pub fn new() -> Self { Self }
        pub fn play(&self, _wav_path: &Path) {}
    }
    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    pub struct NetStatus {
        pub bt_on: bool,
        pub bt_connected: bool,
        pub wifi_on: bool,
        pub wifi_connected: bool,
    }
    pub fn query_net_status() -> NetStatus {
        NetStatus { bt_on: true, bt_connected: false, wifi_on: true, wifi_connected: true }
    }
    pub fn system_stats_text() -> String { "43.8C | 351MB free".into() }
    pub fn query_audio_state() -> (u8, String, bool) { (96, "Speaker".into(), true) }
    pub fn set_master_volume(_pct: u8) {}
    pub fn trigger_bt_resync() -> String { "Synced (Mock)".into() }
    pub fn toggle_pwm_idle_mute(_enable: bool) {}
    pub fn toggle_bluetooth(enable: bool) -> (bool, String) {
        (enable, if enable { "Bluetooth Radio: ON".into() } else { "Bluetooth Radio: OFF".into() })
    }
    pub fn toggle_wifi(enable: bool) -> (bool, String) {
        (enable, if enable { "Wi-Fi Radio: ON".into() } else { "Wi-Fi Radio: OFF".into() })
    }
}

pub fn default_cache_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".cache/hexadeck")
}

fn build_pcm_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Synthesizes original, license-clean HEXADECK UI click/confirm PCM WAVs into `sfx_dir`
/// if not already present (zero third-party sound asset dependency).
pub fn ensure_builtin_sfx(sfx_dir: &Path) {
    let _ = fs::create_dir_all(sfx_dir);
    let sr = 22050u32;

    let write_if_missing = |name: &str, samples: Vec<i16>| {
        let p = sfx_dir.join(name);
        if !p.is_file() {
            let _ = fs::write(p, build_pcm_wav(&samples, sr));
        }
    };

    // 1. Tactile Pop (32 ms short crisp pitch sweep)
    let pop_len = (sr as f32 * 0.032) as usize;
    let mut pop = Vec::with_capacity(pop_len);
    let mut phase = 0.0f32;
    for i in 0..pop_len {
        let t = i as f32 / pop_len as f32;
        let freq = 680.0 + 480.0 * t;
        let env = (1.0 - t).powf(2.2) * 0.35;
        phase += std::f32::consts::TAU * freq / sr as f32;
        pop.push((phase.sin() * env * 32767.0) as i16);
    }
    write_if_missing("scroll.wav", pop);

    // 2. Arcade Chime (135 ms dual-note crisp blip)
    let coin_len = (sr as f32 * 0.135) as usize;
    let mut coin = Vec::with_capacity(coin_len);
    phase = 0.0;
    for i in 0..coin_len {
        let t = i as f32 / coin_len as f32;
        let freq = if t < 0.32 { 987.77 } else { 1318.51 };
        let env = (1.0 - t).powf(1.5) * 0.32;
        phase += std::f32::consts::TAU * freq / sr as f32;
        coin.push(((phase.sin() + 0.25 * (phase * 2.0).sin()) * env * 32767.0).clamp(-32767.0, 32767.0) as i16);
    }
    write_if_missing("coin.wav", coin);

    // 3. Power Trio (180 ms 3-step rising confirm)
    let up_len = (sr as f32 * 0.18) as usize;
    let mut oneup = Vec::with_capacity(up_len);
    phase = 0.0;
    for i in 0..up_len {
        let t = i as f32 / up_len as f32;
        let freq = if t < 0.33 { 523.25 } else if t < 0.66 { 659.25 } else { 783.99 };
        let env = (1.0 - t).powf(1.3) * 0.30;
        phase += std::f32::consts::TAU * freq / sr as f32;
        oneup.push((phase.sin() * env * 32767.0) as i16);
    }
    write_if_missing("1up.wav", oneup);
}
