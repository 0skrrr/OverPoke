//! Frame → tiny RGB thumbnail. This is the only per-frame work done for every captured
//! frame, so it samples sparsely and allocates nothing.

/// Thumbnail grid. Portrait phones are ~9:20, so 12×26 cells keeps them roughly square.
pub const TW: usize = 12;
pub const TH: usize = 26;
pub const THUMB_LEN: usize = TW * TH * 3;

/// Fraction of the screen height ignored at the top (status bar) and bottom (gesture bar).
/// The status bar changes constantly (clock, battery) and would only add noise.
const CROP_TOP: f32 = 0.035;
const CROP_BOTTOM: f32 = 0.02;

/// Samples taken per cell along each axis (4×4 = 16 pixels per cell).
const SAMPLES: usize = 4;

pub type Thumb = [u8; THUMB_LEN];

/// Build a thumbnail from an RGBA/RGBX buffer with arbitrary row stride
/// (Android `ImageReader` rows are often padded).
///
/// `pixel_stride` is bytes per pixel (4 for RGBA_8888).
pub fn thumbnail(buf: &[u8], width: usize, height: usize, row_stride: usize, pixel_stride: usize) -> Option<Thumb> {
    if width == 0 || height == 0 || pixel_stride < 3 {
        return None;
    }
    if buf.len() < (height - 1) * row_stride + width * pixel_stride {
        return None;
    }
    let y0 = (height as f32 * CROP_TOP) as usize;
    let y1 = height - (height as f32 * CROP_BOTTOM) as usize;
    let ch = (y1 - y0) as f32 / TH as f32;
    let cw = width as f32 / TW as f32;

    let mut out = [0u8; THUMB_LEN];
    for ty in 0..TH {
        for tx in 0..TW {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for sy in 0..SAMPLES {
                let y = y0 + ((ty as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * ch) as usize;
                let row = y.min(height - 1) * row_stride;
                for sx in 0..SAMPLES {
                    let x = ((tx as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * cw) as usize;
                    let p = row + x.min(width - 1) * pixel_stride;
                    r += buf[p] as u32;
                    g += buf[p + 1] as u32;
                    b += buf[p + 2] as u32;
                }
            }
            let n = (SAMPLES * SAMPLES) as u32;
            let o = (ty * TW + tx) * 3;
            out[o] = (r / n) as u8;
            out[o + 1] = (g / n) as u8;
            out[o + 2] = (b / n) as u8;
        }
    }
    Some(out)
}

/// Mean absolute difference per channel (0–255). Used both for change detection and
/// as the classifier distance.
pub fn distance(a: &Thumb, b: &Thumb) -> u32 {
    let sum: u32 = a.iter().zip(b.iter()).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs()).sum();
    sum / THUMB_LEN as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_row_padding() {
        let (w, h, stride) = (24, 52, 24 * 4 + 16);
        let mut buf = vec![0u8; stride * h];
        for y in 0..h {
            for x in 0..w {
                let p = y * stride + x * 4;
                buf[p] = 200; // red everywhere
            }
        }
        let t = thumbnail(&buf, w, h, stride, 4).unwrap();
        assert!(t.chunks(3).all(|c| c[0] == 200 && c[1] == 0 && c[2] == 0));
    }

    #[test]
    fn rejects_short_buffer() {
        assert!(thumbnail(&[0; 10], 24, 52, 96, 4).is_none());
    }
}
