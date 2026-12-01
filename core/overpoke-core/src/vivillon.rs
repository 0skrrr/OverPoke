//! Vivillon patterns. Scatterbug and Spewpa already carry the pattern their Vivillon will have:
//! the game shows it as a small wing icon in a speech bubble above the Evolve button. OverPoke
//! reads that icon's colours (a fingerprint) and compares it with icons it learned from the
//! user's own Scatterbugs, which the user names after their pattern ("Modern", "Icy Snow").

use crate::detail::Line;

/// All Vivillon patterns with the two-letter code used in OverPoke names.
pub const PATTERNS: [(&str, &str); 20] = [
    ("Archipelago", "AR"),
    ("Continental", "CO"),
    ("Elegant", "EL"),
    ("Fancy", "FA"),
    ("Garden", "GA"),
    ("High Plains", "HP"),
    ("Icy Snow", "IS"),
    ("Jungle", "JU"),
    ("Marine", "MA"),
    ("Meadow", "ME"),
    ("Modern", "MO"),
    ("Monsoon", "MS"),
    ("Ocean", "OC"),
    ("Poke Ball", "PB"),
    ("Polar", "PO"),
    ("River", "RI"),
    ("Sandstorm", "SA"),
    ("Savanna", "SV"),
    ("Sun", "SU"),
    ("Tundra", "TU"),
];

/// Species whose detail page shows the pattern bubble.
pub fn shows_pattern(species_id: &str) -> bool {
    matches!(species_id, "scatterbug" | "spewpa")
}

fn letters(s: &str) -> String {
    // OCR reads a capital I as a lower-case l ("lcy Snow") and é as e.
    s.chars()
        .filter(|c| c.is_alphabetic())
        .map(|c| match c {
            'é' | 'É' => 'e',
            c => c.to_ascii_lowercase(),
        })
        .map(|c| if c == 'l' { 'i' } else { c })
        .collect()
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push(
                (prev[j] + usize::from(ca != cb))
                    .min(prev[j + 1] + 1)
                    .min(cur[j] + 1),
            );
        }
        prev = cur;
    }
    prev[b.len()]
}

/// The pattern a nickname names ("Icy Snow", "lcy Snow", "HighPlains"), if any. One misread
/// letter is forgiven in names of six letters or more.
pub fn pattern_by_name(nickname: &str) -> Option<usize> {
    let n = letters(nickname);
    if n.is_empty() {
        return None;
    }
    PATTERNS.iter().position(|(name, _)| {
        let p = letters(name);
        p == n || (p.len() >= 6 && distance(&p, &n) <= 1)
    })
}

/// Index of a two-letter code.
pub fn by_code(code: &str) -> Option<usize> {
    PATTERNS
        .iter()
        .position(|(_, c)| c.eq_ignore_ascii_case(code))
}

/// Number of bins in a fingerprint: two colour histograms. Each tells some patterns apart that
/// the other can't (by red/green/blue level: Jungle vs Monsoon; by hue per half: Sun vs Ocean).
pub const BINS: usize = RGB + 2 * HALF;

/// Colour fingerprint of the pattern icon above the Evolve button: the share of the icon's
/// pixels in each colour bin, per half. `None` without an Evolve button or speech bubble.
///
/// Measured on 720-wide frames: the bubble's centre sits 0.034 W left of the "EVOLVE" label and
/// 0.044 W above its middle (the page can be shifted sideways mid-swipe, or down by a tag row); the wing icon has a radius of 0.025 W inside a white bubble of
/// 0.036 W. The centre is refined by looking for the white rim, so an OCR box that's a few
/// pixels off doesn't matter.
pub fn fingerprint(
    buf: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    ps: usize,
    lines: &[Line],
) -> Option<[f32; BINS]> {
    if buf.len() < height * stride || ps < 3 || width == 0 {
        return None;
    }
    let evolve = lines
        .iter()
        .find(|l| l.cx() < 0.6 && l.text.trim().eq_ignore_ascii_case("EVOLVE"))?;
    let w = width as f32;
    let px = |x: isize, y: isize| -> Option<(i32, i32, i32)> {
        if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
            return None;
        }
        let i = y as usize * stride + x as usize * ps;
        Some((buf[i] as i32, buf[i + 1] as i32, buf[i + 2] as i32))
    };
    let white = |c: (i32, i32, i32)| c.0 > 225 && c.1 > 225 && c.2 > 225;
    // Share of white pixels on the rim between the icon and the bubble's edge.
    let rim = |cx: isize, cy: isize| -> f32 {
        let (r0, r1) = (0.028 * w, 0.034 * w);
        let (mut n, mut hit) = (0u32, 0u32);
        let step = ((w / 360.0) as isize).max(1);
        let lim = r1.ceil() as isize;
        let mut dy = -lim;
        while dy <= lim {
            let mut dx = -lim;
            while dx <= lim {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d >= r0 && d <= r1 {
                    if let Some(c) = px(cx + dx, cy + dy) {
                        n += 1;
                        hit += u32::from(white(c));
                    }
                }
                dx += step;
            }
            dy += step;
        }
        if n == 0 {
            0.0
        } else {
            hit as f32 / n as f32
        }
    };
    let (ex, ey) = ((evolve.l * w - 0.034 * w) as isize, (evolve.cy() * height as f32 - 0.044 * w) as isize);
    let reach = (0.015 * w) as isize;
    let step = ((w / 720.0) as isize).max(1);
    let mut best = (0.0f32, ex, ey);
    let mut y = ey - reach;
    while y <= ey + reach {
        let mut x = ex - reach;
        while x <= ex + reach {
            let s = rim(x, y);
            if s > best.0 {
                best = (s, x, y);
            }
            x += step;
        }
        y += step;
    }
    // No white bubble there: no pattern icon (a different page, or the bubble is covered).
    if best.0 < 0.6 {
        return None;
    }
    let (_, cx, cy) = best;
    let r = 0.024 * w;
    let lim = r.ceil() as isize;
    let mut hist = [0f32; BINS];
    let mut n = [0f32; 2];
    for dy in -lim..=lim {
        for dx in -lim..=lim {
            if ((dx * dx + dy * dy) as f32).sqrt() > r {
                continue;
            }
            if let Some(c) = px(cx + dx, cy + dy) {
                // Upper and lower wings separately: Ocean (yellow above, blue below) and Sun
                // (salmon and yellow all round) have much the same colours overall.
                let half = usize::from(dy >= 0);
                hist[RGB + half * HALF + colour_bin(c)] += 1.0;
                n[half] += 1.0;
                hist[((c.0 >> 6) * 16 + (c.1 >> 6) * 4 + (c.2 >> 6)) as usize] += 1.0;
            }
        }
    }
    if n[0] == 0.0 || n[1] == 0.0 {
        return None;
    }
    let all = n[0] + n[1];
    hist.iter_mut().enumerate().for_each(|(i, v)| *v /= if i < RGB { all } else { 2.0 * n[(i - RGB) / HALF] });
    Some(hist)
}

/// Whole-icon bins: 4 levels per colour channel.
const RGB: usize = 64;

/// Bins per half: 12 hues × pale/strong, plus dark, grey and white.
const HALF: usize = 27;

/// The colour bin of a pixel. Hue matters most: the icons are pastel, so bins by brightness
/// would put most of every icon in the same "light" bin.
fn colour_bin((r, g, b): (i32, i32, i32)) -> usize {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let sat = if max == 0 { 0.0 } else { (max - min) as f32 / max as f32 };
    if sat < 0.15 {
        return 24 + if max < 90 { 0 } else if max < 190 { 1 } else { 2 };
    }
    let d = (max - min) as f32;
    let hue = if max == r {
        60.0 * (((g - b) as f32 / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) as f32 / d + 2.0)
    } else {
        60.0 * ((r - g) as f32 / d + 4.0)
    };
    ((hue / 30.0) as usize).min(11) * 2 + usize::from(sat >= 0.4)
}

/// How different two fingerprints are: 0 (same colours) … 2 (nothing in common), by whichever
/// of the two histograms tells them apart better. Fingerprints of another layout never match.
pub fn difference(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != BINS || b.len() != BINS {
        return 2.0;
    }
    let l1 = |x: &[f32], y: &[f32]| -> f32 { x.iter().zip(y).map(|(p, q)| (p - q).abs()).sum() };
    l1(&a[..RGB], &b[..RGB]).max(l1(&a[RGB..], &b[RGB..]))
}

/// A learned icon fingerprint closer than this is the same pattern.
pub const SAME_BELOW: f32 = 0.2;

/// The pattern of a fingerprint among learned ones (pattern index, fingerprint). The nearest
/// learned pattern counts only when it's close, and clearly closer than any other pattern.
/// `None` when nothing learned is close: most likely a pattern the user doesn't have yet.
pub fn classify(fp: &[f32], learned: &[(usize, Vec<f32>)]) -> Option<usize> {
    let mut best: Vec<(f32, usize)> = Vec::new();
    for (p, l) in learned {
        let d = difference(fp, l);
        match best.iter_mut().find(|(_, q)| q == p) {
            Some(e) => e.0 = e.0.min(d),
            None => best.push((d, *p)),
        }
    }
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (d, p) = *best.first()?;
    let runner_up = best.get(1).map(|b| b.0).unwrap_or(2.0);
    (d < SAME_BELOW && runner_up - d > 0.1).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(pattern_by_name("lcy Snow"), Some(6));
        assert_eq!(pattern_by_name("Icy Snow"), Some(6));
        assert_eq!(pattern_by_name("High Plains"), Some(5));
        assert_eq!(pattern_by_name("Contlnental"), Some(1));
        assert_eq!(pattern_by_name("Sun"), Some(18));
        assert_eq!(pattern_by_name("Pokéball"), Some(13));
        assert_eq!(pattern_by_name("Sunny"), None);
        assert_eq!(pattern_by_name("XX0NEDCBA80"), None);
        assert_eq!(by_code("mo"), Some(10));
        let codes: std::collections::HashSet<_> = PATTERNS.iter().map(|p| p.1).collect();
        assert_eq!(codes.len(), 20);
    }
}
