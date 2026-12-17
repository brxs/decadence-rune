use qrcode::{Color as QrColor, QrCode};
use rune::Pixels;

/// Generate a crisp RGBA8 `rune::Pixels` image of a QR code for `data` with a 3-module white quiet zone.
/// Render with `.pixels(&qr).image_filter(rune::ImageFilter::Nearest)` for razor-sharp scanning.
pub fn build_qr_pixels(data: &str) -> Option<Pixels> {
    let code = QrCode::new(data.as_bytes()).ok()?;
    let w = code.width();
    let quiet = 3usize;
    let dim = w + quiet * 2;
    let mut rgba = vec![0xFFu8; dim * dim * 4]; // white background

    for y in 0..w {
        for x in 0..w {
            if code[(x, y)] == QrColor::Dark {
                let px = x + quiet;
                let py = y + quiet;
                let idx = (py * dim + px) * 4;
                rgba[idx] = 0x03;
                rgba[idx + 1] = 0x06;
                rgba[idx + 2] = 0x04;
                rgba[idx + 3] = 0xFF;
            }
        }
    }

    Some(Pixels::from_rgba(dim as u32, dim as u32, rgba))
}
