use decadence_core::deck::{Card, Rank, Suit};
use relic::prelude::{Texture2D, TextureFilter, TextureWrap};

const TEX_W: u32 = 256;
const TEX_H: u32 = 384;

/// Build a crisp procedural RGBA8 Texture2D for a Decadence/Subdecadence 3D data-card.
pub fn build_card_texture(card: Card, subdecadence: bool) -> Texture2D {
    let is_queen = card.rank == Rank::Queen;
    let accent = if subdecadence || is_queen {
        [0xFF, 0x20, 0x40, 0xFF] // Infrared Crimson
    } else {
        [0x00, 0xFF, 0x66, 0xFF] // Matrix Phosphor Green
    };
    let dim_accent = if subdecadence || is_queen {
        [0x66, 0x0C, 0x1A, 0xFF]
    } else {
        [0x00, 0x55, 0x24, 0xFF]
    };
    let glow_accent = if subdecadence || is_queen {
        [0xFF, 0x80, 0x95, 0xFF]
    } else {
        [0x99, 0xFF, 0xC2, 0xFF]
    };
    let bg = [0x05, 0x08, 0x06, 0xFF];

    let mut px = vec![0u8; (TEX_W * TEX_H * 4) as usize];
    fill_rect(&mut px, 0, 0, TEX_W, TEX_H, bg);

    // Subtle scanlines across the card face
    for y in (0..TEX_H).step_by(4) {
        fill_rect(&mut px, 0, y, TEX_W, 1, [0x09, 0x10, 0x0B, 0xFF]);
    }

    // Circuit trace lines
    draw_circuit_traces(&mut px, dim_accent);

    // Outer luminous double border
    draw_rect_outline(&mut px, 6, 6, TEX_W - 12, TEX_H - 12, 3, accent);
    draw_rect_outline(&mut px, 14, 14, TEX_W - 28, TEX_H - 28, 1, dim_accent);

    // Corner L-brackets
    draw_corner_brackets(&mut px, 16, 16, TEX_W - 32, TEX_H - 32, 18, 2, glow_accent);

    // Top-left & bottom-right rank + suit code
    let rank_str = match card.rank {
        Rank::Queen => "Q0",
        Rank::Ace => "01",
        Rank::Two => "02",
        Rank::Three => "03",
        Rank::Four => "04",
        Rank::Five => "05",
        Rank::Six => "06",
        Rank::Seven => "07",
        Rank::Eight => "08",
        Rank::Nine => "09",
    };
    let suit_ch = card.suit.code();
    let header = format!("{}//{}", rank_str, suit_ch);
    draw_text(&mut px, 24, 26, &header, 3, accent);
    draw_text(&mut px, TEX_W - 116, TEX_H - 48, &header, 3, dim_accent);

    // Large center numeral or "Q"
    let big_label = card.rank.short_label();
    // Scale 18 for giant crisp numeral in center
    let glyph_w = 5 * 18;
    let glyph_h = 7 * 18;
    let cx = (TEX_W - glyph_w) / 2;
    let cy = (TEX_H - glyph_h) / 2 - 22;
    // Soft bloom halo behind numeral
    draw_text(&mut px, cx.saturating_sub(2), cy, big_label, 18, dim_accent);
    draw_text(&mut px, cx + 2, cy, big_label, 18, dim_accent);
    draw_text(&mut px, cx, cy.saturating_sub(2), big_label, 18, dim_accent);
    draw_text(&mut px, cx, cy + 2, big_label, 18, dim_accent);
    draw_text(&mut px, cx, cy, big_label, 18, glow_accent);

    // Suit geometric sigil below big numeral
    draw_suit_glyph(&mut px, TEX_W / 2, cy + glyph_h + 44, 24, card.suit, accent);

    // Bottom telemetry tag
    let footer = if is_queen {
        "QUEEN // 00"
    } else if subdecadence {
        "SYZYGY_09"
    } else {
        "DECADENCE_10"
    };
    let footer_w = (footer.len() as u32) * 12;
    let fx = (TEX_W.saturating_sub(footer_w)) / 2;
    draw_text(&mut px, fx, TEX_H - 80, footer, 2, accent);

    Texture2D::from_rgba8(TEX_W, TEX_H, px)
        .with_wrap(TextureWrap::ClampToEdge)
        .with_filter(TextureFilter::Linear)
}

/// Build a procedural glowing cyber-occult card back / holographic channeling card texture.
pub fn build_card_back_texture(subdecadence: bool) -> Texture2D {
    let accent = if subdecadence {
        [0xFF, 0x20, 0x40, 0xFF]
    } else {
        [0x00, 0xFF, 0x66, 0xFF]
    };
    let dim = if subdecadence {
        [0x55, 0x0A, 0x16, 0xFF]
    } else {
        [0x00, 0x4D, 0x20, 0xFF]
    };
    let bg = [0x04, 0x09, 0x06, 0xFF];

    let mut px = vec![0u8; (TEX_W * TEX_H * 4) as usize];
    fill_rect(&mut px, 0, 0, TEX_W, TEX_H, bg);
    draw_circuit_traces(&mut px, dim);
    draw_rect_outline(&mut px, 6, 6, TEX_W - 12, TEX_H - 12, 3, accent);
    draw_rect_outline(&mut px, 18, 18, TEX_W - 36, TEX_H - 36, 2, dim);

    // Draw miniature Atlantean Cross sigil on card back
    let cx = TEX_W / 2;
    let cy = TEX_H / 2 - 14;
    // Vertical stem (open center)
    fill_rect(&mut px, cx - 3, cy - 72, 6, 56, accent);
    fill_rect(&mut px, cx - 3, cy + 16, 6, 94, accent);
    // Horizontal arms (open center)
    fill_rect(&mut px, cx - 64, cy - 3, 48, 6, accent);
    fill_rect(&mut px, cx + 16, cy - 3, 48, 6, accent);
    // Open center box
    draw_rect_outline(&mut px, cx - 16, cy - 16, 32, 32, 3, accent);
    // 4 T-bar terminals
    fill_rect(&mut px, cx - 22, cy - 74, 44, 6, accent);
    fill_rect(&mut px, cx - 22, cy + 108, 44, 6, accent);
    fill_rect(&mut px, cx - 66, cy - 22, 6, 44, accent);
    fill_rect(&mut px, cx + 60, cy - 22, 6, 44, accent);

    draw_text(&mut px, 42, 32, "CHANNELING", 3, accent);
    draw_text(&mut px, 44, TEX_H - 54, "AOE // CCRU", 3, dim);

    Texture2D::from_rgba8(TEX_W, TEX_H, px)
        .with_wrap(TextureWrap::ClampToEdge)
        .with_filter(TextureFilter::Linear)
}

fn put_pixel(px: &mut [u8], x: u32, y: u32, color: [u8; 4]) {
    if x >= TEX_W || y >= TEX_H {
        return;
    }
    let idx = ((y * TEX_W + x) * 4) as usize;
    px[idx..idx + 4].copy_from_slice(&color);
}

fn fill_rect(px: &mut [u8], x: u32, y: u32, w: u32, h: u32, color: [u8; 4]) {
    let x_end = (x + w).min(TEX_W);
    let y_end = (y + h).min(TEX_H);
    for py in y..y_end {
        for px_x in x..x_end {
            put_pixel(px, px_x, py, color);
        }
    }
}

fn draw_rect_outline(px: &mut [u8], x: u32, y: u32, w: u32, h: u32, t: u32, color: [u8; 4]) {
    fill_rect(px, x, y, w, t, color);
    fill_rect(px, x, y + h.saturating_sub(t), w, t, color);
    fill_rect(px, x, y, t, h, color);
    fill_rect(px, x + w.saturating_sub(t), y, t, h, color);
}

fn draw_corner_brackets(
    px: &mut [u8],
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    len: u32,
    t: u32,
    color: [u8; 4],
) {
    // Top-left
    fill_rect(px, x, y, len, t, color);
    fill_rect(px, x, y, t, len, color);
    // Top-right
    fill_rect(px, x + w - len, y, len, t, color);
    fill_rect(px, x + w - t, y, t, len, color);
    // Bottom-left
    fill_rect(px, x, y + h - t, len, t, color);
    fill_rect(px, x, y + h - len, t, len, color);
    // Bottom-right
    fill_rect(px, x + w - len, y + h - t, len, t, color);
    fill_rect(px, x + w - t, y + h - len, t, len, color);
}

fn draw_circuit_traces(px: &mut [u8], color: [u8; 4]) {
    // Vertical side rails
    fill_rect(px, 24, 64, 2, TEX_H - 128, color);
    fill_rect(px, TEX_W - 26, 64, 2, TEX_H - 128, color);
    // Horizontal cross-ticks
    for y in [72u32, 118, 268, 312] {
        fill_rect(px, 24, y, 22, 2, color);
        fill_rect(px, TEX_W - 46, y, 22, 2, color);
        fill_rect(px, 44, y.saturating_sub(2), 6, 6, color);
        fill_rect(px, TEX_W - 50, y.saturating_sub(2), 6, 6, color);
    }
}

fn draw_suit_glyph(px: &mut [u8], cx: u32, cy: u32, r: u32, suit: Suit, color: [u8; 4]) {
    let cx_i = cx as i32;
    let cy_i = cy as i32;
    let r_i = r as i32;

    for dy in -r_i..=r_i {
        for dx in -r_i..=r_i {
            let x = dx as f32 / r_i as f32;
            let y = dy as f32 / r_i as f32;
            let inside = match suit {
                Suit::Diamonds => x.abs() + y.abs() <= 0.92,
                Suit::Spades => {
                    let top = (x.abs() * 1.15 - (y + 0.95) * 0.65) <= 0.0 && y <= 0.25 && y >= -0.95;
                    let left_lobe = (x + 0.35).powi(2) + (y - 0.15).powi(2) <= 0.18;
                    let right_lobe = (x - 0.35).powi(2) + (y - 0.15).powi(2) <= 0.18;
                    let stem = x.abs() <= 0.14 && y >= 0.25 && y <= 0.92;
                    let base = x.abs() <= 0.35 && y >= 0.78 && y <= 0.92;
                    top || left_lobe || right_lobe || stem || base
                }
                Suit::Hearts => {
                    let ny = -y;
                    let left = (x + 0.36).powi(2) + (ny - 0.30).powi(2) <= 0.20;
                    let right = (x - 0.36).powi(2) + (ny - 0.30).powi(2) <= 0.20;
                    let tri = ny <= 0.30 && ny >= -0.92 && x.abs() <= (ny + 0.92) * 0.68;
                    left || right || tri
                }
                Suit::Clubs => {
                    let top = x.powi(2) + (y + 0.42).powi(2) <= 0.17;
                    let left = (x + 0.42).powi(2) + (y - 0.10).powi(2) <= 0.17;
                    let right = (x - 0.42).powi(2) + (y - 0.10).powi(2) <= 0.17;
                    let stem = x.abs() <= 0.13 && y >= 0.10 && y <= 0.92;
                    let base = x.abs() <= 0.34 && y >= 0.78 && y <= 0.92;
                    top || left || right || stem || base
                }
            };
            if inside {
                let px_x = (cx_i + dx) as u32;
                let px_y = (cy_i + dy) as u32;
                put_pixel(px, px_x, px_y, color);
            }
        }
    }
}

fn draw_text(px: &mut [u8], x: u32, y: u32, text: &str, scale: u32, color: [u8; 4]) {
    let mut cursor = x;
    for ch in text.chars() {
        let rows = glyph_5x7(ch.to_ascii_uppercase());
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    fill_rect(
                        px,
                        cursor + rx * scale,
                        y + (ry as u32) * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cursor += 6 * scale;
    }
}

/// Crisp 5x7 monospace bitmap font for card numerals & telemetry.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        _ => [0; 7],
    }
}
