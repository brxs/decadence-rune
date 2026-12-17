//! Procedural RGBA8 textures for the matte-black cyber-occult data-cards.

use relic::prelude::{Texture2D, TextureFilter, TextureWrap};

const TEX_W: u32 = 256;
const TEX_H: u32 = 384;

/// Palette for procedural card textures (Decadence phosphor-green vs Subdecadence crimson).
#[derive(Clone, Copy)]
pub struct CardPalette {
    pub bg: [u8; 4],
    pub dark_trace: [u8; 4],
    pub mid_glow: [u8; 4],
    pub bright: [u8; 4],
}

impl CardPalette {
    pub const DECADENCE: Self = Self {
        bg: [6, 12, 8, 255],
        dark_trace: [10, 62, 32, 255],
        mid_glow: [0, 175, 76, 255],
        bright: [0, 255, 110, 255],
    };

    pub const SUBDECADENCE: Self = Self {
        bg: [14, 5, 7, 255],
        dark_trace: [76, 12, 22, 255],
        mid_glow: [195, 22, 48, 255],
        bright: [255, 38, 72, 255],
    };
}

struct Canvas {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(w: u32, h: u32, fill: [u8; 4]) -> Self {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            rgba.extend_from_slice(&fill);
        }
        Self {
            w: w as usize,
            h: h as usize,
            rgba,
        }
    }

    #[inline]
    fn set_px(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 4;
        self.rgba[idx..idx + 4].copy_from_slice(&col);
    }

    fn fill_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, col: [u8; 4]) {
        for y in y0..(y0 + h) {
            for x in x0..(x0 + w) {
                self.set_px(x, y, col);
            }
        }
    }

    fn stroke_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, t: i32, col: [u8; 4]) {
        self.fill_rect(x0, y0, w, t, col);
        self.fill_rect(x0, y0 + h - t, w, t, col);
        self.fill_rect(x0, y0, t, h, col);
        self.fill_rect(x0 + w - t, y0, t, h, col);
    }

    fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thickness: i32, col: [u8; 4]) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut cx = x0;
        let mut cy = y0;
        let half = thickness / 2;
        loop {
            for oy in -half..=half {
                for ox in -half..=half {
                    self.set_px(cx + ox, cy + oy, col);
                }
            }
            if cx == x1 && cy == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                cx += sx;
            }
            if e2 <= dx {
                err += dx;
                cy += sy;
            }
        }
    }

    fn draw_circle(&mut self, cx: i32, cy: i32, r: i32, thickness: i32, col: [u8; 4]) {
        let r_out = (r + thickness / 2) * (r + thickness / 2);
        let r_in = (r - thickness / 2 - 1).max(0) * (r - thickness / 2 - 1).max(0);
        for y in (cy - r - thickness)..=(cy + r + thickness) {
            for x in (cx - r - thickness)..=(cx + r + thickness) {
                let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if d2 <= r_out && d2 >= r_in {
                    self.set_px(x, y, col);
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, col: [u8; 4]) {
        let r2 = r * r;
        for y in (cy - r)..=(cy + r) {
            for x in (cx - r)..=(cx + r) {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r2 {
                    self.set_px(x, y, col);
                }
            }
        }
    }

    /// Draw a bold 7-segment-style cyber numeral (`0`..=`9`) centered at `(cx, cy)`.
    fn draw_digit(&mut self, digit: u8, cx: i32, cy: i32, w: i32, h: i32, t: i32, col: [u8; 4]) {
        // Segments: a=top, b=tr, c=br, d=bot, e=bl, f=tl, g=mid
        let mask: u8 = match digit {
            0 => 0b0111_1110,
            1 => 0b0011_0000,
            2 => 0b0110_1101,
            3 => 0b0111_1001,
            4 => 0b0011_0011,
            5 => 0b0101_1011,
            6 => 0b0101_1111,
            7 => 0b0111_0000,
            8 => 0b0111_1111,
            9 => 0b0111_1011,
            _ => 0b0000_0001,
        };
        let x0 = cx - w / 2;
        let x1 = cx + w / 2 - t;
        let y0 = cy - h / 2;
        let ym = cy - t / 2;
        let y1 = cy + h / 2 - t;
        let hh = h / 2;

        if mask & 0b0100_0000 != 0 {
            self.fill_rect(x0, y0, w, t, col);
        }
        if mask & 0b0010_0000 != 0 {
            self.fill_rect(x1, y0, t, hh, col);
        }
        if mask & 0b0001_0000 != 0 {
            self.fill_rect(x1, ym, t, hh, col);
        }
        if mask & 0b0000_1000 != 0 {
            self.fill_rect(x0, y1, w, t, col);
        }
        if mask & 0b0000_0100 != 0 {
            self.fill_rect(x0, ym, t, hh, col);
        }
        if mask & 0b0000_0010 != 0 {
            self.fill_rect(x0, y0, t, hh, col);
        }
        if mask & 0b0000_0001 != 0 {
            self.fill_rect(x0, ym, w, t, col);
        }
    }

    fn into_texture(self) -> Texture2D {
        Texture2D::from_rgba8(self.w as u32, self.h as u32, self.rgba)
            .with_wrap(TextureWrap::ClampToEdge)
            .with_filter(TextureFilter::Linear)
    }
}

/// Build the cyber-occult data-card top-face texture (Atlantean Cross reticle + circuit traces).
/// `active_glow` brightens the outer frame and core reticle when it is the player's turn.
/// `digit` optionally draws a bold central card-slot numeral (`1`..=`9` or `0`).
pub fn build_card_texture(palette: CardPalette, active_glow: bool, digit: Option<u8>) -> Texture2D {
    let mut c = Canvas::new(TEX_W, TEX_H, palette.bg);
    let w = TEX_W as i32;
    let h = TEX_H as i32;

    // Subtle scanline texture
    for y in (0..h).step_by(4) {
        let scan = [
            palette.bg[0].saturating_add(3),
            palette.bg[1].saturating_add(5),
            palette.bg[2].saturating_add(3),
            255,
        ];
        c.fill_rect(0, y, w, 1, scan);
    }

    let edge_col = if active_glow {
        palette.bright
    } else {
        palette.mid_glow
    };

    // Outer double bezel frame
    c.stroke_rect(8, 8, w - 16, h - 16, 4, edge_col);
    c.stroke_rect(18, 18, w - 36, h - 36, 2, palette.dark_trace);

    // Corner chamfers / brackets
    let bl = 22;
    for &(cx, cy, sx, sy) in &[
        (16, 16, 1, 1),
        (w - 17, 16, -1, 1),
        (16, h - 17, 1, -1),
        (w - 17, h - 17, -1, -1),
    ] {
        c.draw_line(cx, cy, cx + sx * bl, cy, 3, palette.bright);
        c.draw_line(cx, cy, cx, cy + sy * bl, 3, palette.bright);
        c.fill_circle(cx + sx * 10, cy + sy * 10, 3, palette.bright);
    }

    // Circuit trace branches top & bottom
    c.draw_line(34, 48, 86, 48, 2, palette.mid_glow);
    c.draw_line(86, 48, 102, 64, 2, palette.mid_glow);
    c.fill_circle(102, 64, 4, palette.bright);

    c.draw_line(w - 34, 48, w - 86, 48, 2, palette.mid_glow);
    c.draw_line(w - 86, 48, w - 102, 64, 2, palette.mid_glow);
    c.fill_circle(w - 102, 64, 4, palette.bright);

    c.draw_line(34, h - 48, 86, h - 48, 2, palette.mid_glow);
    c.draw_line(86, h - 48, 102, h - 64, 2, palette.mid_glow);
    c.fill_circle(102, h - 64, 4, palette.bright);

    c.draw_line(w - 34, h - 48, w - 86, h - 48, 2, palette.mid_glow);
    c.draw_line(w - 86, h - 48, w - 102, h - 64, 2, palette.mid_glow);
    c.fill_circle(w - 102, h - 64, 4, palette.bright);

    // Side telemetry tick marks
    for y in (96..h - 96).step_by(18) {
        c.fill_rect(22, y, 8, 2, palette.dark_trace);
        c.fill_rect(w - 30, y, 8, 2, palette.dark_trace);
    }

    // Center polar reticle + Atlantean Cross schematic
    let cx = w / 2;
    let cy = h / 2;
    c.draw_circle(cx, cy, 78, 2, palette.dark_trace);
    c.draw_circle(cx, cy, 56, 2, palette.mid_glow);

    // Crosshair lines (open center)
    c.draw_line(cx, cy - 104, cx, cy - 36, 2, palette.mid_glow);
    c.draw_line(cx, cy + 36, cx, cy + 124, 2, palette.mid_glow);
    c.draw_line(cx - 88, cy, cx - 36, cy, 2, palette.mid_glow);
    c.draw_line(cx + 36, cy, cx + 88, cy, 2, palette.mid_glow);

    // 4 T-bar terminals of the Atlantean Cross
    c.draw_line(cx - 18, cy - 104, cx + 18, cy - 104, 3, palette.bright);
    c.draw_line(cx - 18, cy + 124, cx + 18, cy + 124, 3, palette.bright);
    c.draw_line(cx - 88, cy - 18, cx - 88, cy + 18, 3, palette.bright);
    c.draw_line(cx + 88, cy - 18, cx + 88, cy + 18, 3, palette.bright);

    // Central numeral or diamond sigil
    if let Some(d) = digit {
        c.draw_digit(d, cx, cy, 52, 86, 10, palette.bright);
    } else {
        // Glowing hollow diamond sigil
        let r = 28;
        c.draw_line(cx, cy - r, cx + r, cy, 3, palette.bright);
        c.draw_line(cx + r, cy, cx, cy + r, 3, palette.bright);
        c.draw_line(cx, cy + r, cx - r, cy, 3, palette.bright);
        c.draw_line(cx - r, cy, cx, cy - r, 3, palette.bright);
        c.fill_circle(cx, cy, 6, palette.bright);
    }

    // Bottom status bar lines
    c.fill_rect(44, h - 30, 68, 4, palette.mid_glow);
    c.fill_rect(w - 112, h - 30, 68, 4, palette.dark_trace);

    c.into_texture()
}
