//! Reads the appraisal panel: three IV bars (Attack / Defense / HP) and the
//! "This X was caught on DATE around PLACE." caption.
//!
//! Bars are measured in pixels: each bar is 15 IV points split into 3 segments with white gaps.
//! Filled points are coloured (red when the stat is 15, orange otherwise), empty points light grey.
//! IV = round(15 × coloured / (coloured + grey)); gaps and rounded caps are ignored.

use crate::detail::Line;

/// Pixel classes on a bar row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Px {
    Fill,
    Empty,
    Other,
}

fn class(r: u8, g: u8, b: u8) -> Px {
    let (r, g, b) = (r as i32, g as i32, b as i32);
    // Warm, saturated: red/orange fill. The blue game background has b > r and never matches.
    if r >= 190 && r - b >= 60 && r >= g {
        return Px::Fill;
    }
    // Light neutral grey: the unfilled part of the bar.
    if (195..=242).contains(&r) && (r - g).abs() <= 12 && (g - b).abs() <= 12 && (r - b).abs() <= 14 {
        return Px::Empty;
    }
    Px::Other
}

/// Count fill/empty pixels on one row, starting at `x0`, stopping when the bar is clearly over
/// (a long run of non-bar pixels after the bar started).
fn measure_row(buf: &[u8], width: usize, row_off: usize, ps: usize, x0: usize) -> (u32, u32) {
    let (mut fill, mut empty, mut gap) = (0u32, 0u32, 0usize);
    let mut started = false;
    for x in x0..width {
        let p = row_off + x * ps;
        match class(buf[p], buf[p + 1], buf[p + 2]) {
            Px::Fill => {
                fill += 1;
                started = true;
                gap = 0;
            }
            Px::Empty => {
                empty += 1;
                started = true;
                gap = 0;
            }
            Px::Other => {
                if started {
                    gap += 1;
                    // Segment gaps are ~1% of the width; 4% means the bar has ended.
                    if gap > width / 25 {
                        break;
                    }
                }
            }
        }
    }
    (fill, empty)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bar {
    iv: u8,
    len: u32,
}

fn median<T: Ord + Copy>(values: &mut [T]) -> Option<T> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

/// Read one bar below its label (label box normalised 0..1).
fn read_bar(buf: &[u8], width: usize, height: usize, stride: usize, ps: usize, label: &Line) -> Option<Bar> {
    let lh = ((label.b - label.t) * height as f32).max(4.0);
    let y_start = (label.b * height as f32) as usize;
    let y_end = ((label.b * height as f32 + 2.5 * lh) as usize).min(height - 1);
    // Bars start slightly left of the label text.
    let x0 = ((label.l * width as f32) as usize).saturating_sub(width / 40);
    // A real bar is at least ~25% of the screen wide.
    let rows: Vec<(u32, u32)> = (y_start..=y_end)
        .map(|y| measure_row(buf, width, y * stride, ps, x0))
        .filter(|(fill, empty)| (fill + empty) as usize >= width / 4)
        .collect();
    let mut ivs: Vec<u8> = rows.iter().map(|(f, e)| ((*f as f32 / (f + e) as f32) * 15.0).round() as u8).collect();
    let mut lens: Vec<u32> = rows.iter().map(|(f, e)| f + e).collect();
    Some(Bar { iv: median(&mut ivs)?, len: median(&mut lens)? })
}

const MAX_LENGTH_DIFFERENCE: f32 = 0.08;

/// IVs from the three bars. `lines` are OCR lines of the same image (normalised coordinates).
pub fn read_bars(buf: &[u8], width: usize, height: usize, stride: usize, ps: usize, lines: &[Line]) -> Option<[u8; 3]> {
    if buf.len() < height * stride || ps < 3 {
        return None;
    }
    let bar = |name: &str| {
        let label = lines.iter().find(|l| l.text.trim().eq_ignore_ascii_case(name))?;
        read_bar(buf, width, height, stride, ps, label)
    };
    let bars = [bar("Attack")?, bar("Defense")?, bar("HP")?];
    let (min, max) = (bars.iter().map(|b| b.len).min()?, bars.iter().map(|b| b.len).max()?);
    if (max - min) as f32 > max as f32 * MAX_LENGTH_DIFFERENCE {
        return None;
    }
    Some(bars.map(|b| b.iv))
}

/// "This Machamp was caught on 14/11/2026 around Březnice, Zlínský kraj, Czechia."
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caught {
    pub species: String,
    pub date: String,
    pub place: Option<String>,
}

pub fn read_caught(lines: &[Line]) -> Option<Caught> {
    let mut ls: Vec<&Line> = lines.iter().filter(|l| l.t > 0.5).collect();
    ls.sort_by(|a, b| a.t.total_cmp(&b.t));
    let text = ls.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ");
    let start = text.find("This ")? + 5;
    let rest = &text[start..];
    let (species, rest) = rest.split_once(" was caught on ")?;
    let date: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '.').collect();
    let place = rest
        .split_once("around ")
        .map(|(_, p)| p.trim().trim_end_matches('.').trim().to_string())
        .filter(|p| !p.is_empty());
    Some(Caught { species: species.trim().to_string(), date, place })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: f32, text: &str) -> Line {
        Line { l: 0.06, t, r: 0.9, b: t + 0.02, text: text.into() }
    }

    #[test]
    fn caught_caption() {
        let c = read_caught(&[
            line(0.93, "This Machamp was caught on 14/11/2026"),
            line(0.95, "around Březnice, Zlínský kraj, Czechia."),
        ])
        .unwrap();
        assert_eq!(c.species, "Machamp");
        assert_eq!(c.date, "14/11/2026");
        assert_eq!(c.place.as_deref(), Some("Březnice, Zlínský kraj, Czechia"));
    }

    #[test]
    fn synthetic_bar() {
        // 200 px wide, bar from x=20: 120 px filled, 60 px grey → 10/15.
        let (w, h) = (200usize, 40usize);
        let mut buf = vec![255u8; w * h * 4];
        for y in 25..30 {
            for x in 20..200 {
                let p = (y * w + x) * 4;
                let c = if x < 140 { [242, 166, 74] } else { [226, 226, 224] };
                buf[p..p + 3].copy_from_slice(&c);
            }
        }
        let label = Line { l: 0.1, t: 0.3, r: 0.3, b: 0.55, text: "Attack".into() };
        assert_eq!(read_bar(&buf, w, h, w * 4, 4, &label).map(|b| b.iv), Some(10));
    }
}

/// The favourite ★ at the top right of a detail page, next to the CP: `Some(true)` when it is
/// filled (yellow), `Some(false)` when only the white outline is there, `None` when it can't be
/// told (no CP on screen, a pop-up over it…). Measured on real frames: an unfilled star has 0%
/// yellow pixels on every background (sand, sky, water) and a 9–17% white outline.
pub fn read_favorite(buf: &[u8], width: usize, height: usize, stride: usize, ps: usize, lines: &[Line]) -> Option<bool> {
    if buf.len() < height * stride || ps < 3 {
        return None;
    }
    let cp = lines.iter().find(|l| {
        l.t < 0.2 && {
            let c: String = l.text.to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
            c.starts_with("CP") && c[2..].chars().next().is_some_and(|d| d.is_ascii_digit())
        }
    })?;
    let cy = (cp.cy() * height as f32) as isize;
    let half = (0.04 * width as f32) as isize;
    let (x0, x1) = ((0.862 * width as f32) as usize, (0.934 * width as f32) as usize);
    let (y0, y1) = ((cy - half).max(0) as usize, ((cy + half) as usize).min(height - 1));
    let (mut yellow, mut white, mut total) = (0u32, 0u32, 0u32);
    for y in y0..=y1 {
        for x in x0..x1.min(width) {
            let i = y * stride + x * ps;
            let (r, g, b) = (buf[i] as i32, buf[i + 1] as i32, buf[i + 2] as i32);
            total += 1;
            if r > 200 && g > 140 && b < 110 && r - b > 110 {
                yellow += 1;
            } else if r > 215 && g > 215 && b > 215 {
                white += 1;
            }
        }
    }
    if total == 0 {
        return None;
    }
    let (y, w) = (yellow as f32 / total as f32, white as f32 / total as f32);
    if y >= 0.08 && y + w >= 0.12 {
        Some(true)
    } else if y < 0.02 && w >= 0.05 {
        Some(false)
    } else {
        None
    }
}
