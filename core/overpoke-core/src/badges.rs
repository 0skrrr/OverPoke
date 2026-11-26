//! Gym badge tier from the colour of the diamond frame on a gym badge page.
//!
//! Walking in from the left on rows through the badge, the first coloured pixels are the frame
//! (the gym photo is inside it). Measured on real pages (R,G,B):
//! bronze ≈ 222,148,100 (shade 194,103,58) · silver ≈ 152,187,200 · gold ≈ 235,200,70 (shade
//! 211,133,58). A badge without a level
//! has no coloured frame: the first pixels are the photo itself.

use crate::detail::Line;

/// 0 = no badge level yet, 1 bronze, 2 silver, 3 gold. Platinum's colour hasn't been seen on a
/// real page yet, so it (and anything unclear) gives `None`: keep what's stored.
pub fn gym_tier(buf: &[u8], width: usize, height: usize, stride: usize, ps: usize, lines: &[Line]) -> Option<u8> {
    if buf.len() < height * stride || ps < 3 {
        return None;
    }
    // Only on a page at rest (mid-swipe the badge isn't where the rows look).
    if !lines.iter().any(|l| l.text.to_uppercase().replace(' ', "").contains("TOTALGYMACTIVITY") && (l.cx() - 0.5).abs() < 0.04) {
        return None;
    }
    let px = |x: usize, y: usize| {
        let i = y * stride + x * ps;
        (buf[i] as i32, buf[i + 1] as i32, buf[i + 2] as i32)
    };
    let mut votes = [0u32; 4]; // none-ish, bronze, silver, gold
    let mut rows = 0;
    let step = (height / 80).max(1);
    for y in ((height as f32 * 0.10) as usize..(height as f32 * 0.42) as usize).step_by(step) {
        let x0 = (width as f32 * 0.12) as usize;
        let x1 = width / 2;
        let Some(x) = (x0..x1).find(|&x| {
            let (r, g, b) = px(x, y);
            r.max(g).max(b) - r.min(g).min(b) > 40 || r.max(g).max(b) < 170
        }) else { continue };
        rows += 1;
        let (r, g, b) = px((x + width / 180).min(width - 1), y);
        // Shaded edges: gold ≈ 211,133,58 vs bronze ≈ 194,103,58 (green tells them apart).
        let class = if (r > 200 && g > 165 && b < 120 && r - b > 100) || (r > 180 && g > 120 && b < 75) {
            3
        } else if r > 180 && (85..180).contains(&g) && b < 140 && r - g > 45 {
            1
        } else if b > r + 25 && g > r + 15 && (110..200).contains(&r) {
            2
        } else {
            0
        };
        votes[class] += 1;
    }
    if rows < 6 {
        return None;
    }
    // Near the diamond's top and bottom points the frame is thinner than a step, so some rows
    // land on the photo: the frame colour must win clearly, not take every row.
    let mut ranked: Vec<(u8, u32)> = votes[1..].iter().enumerate().map(|(i, n)| (i as u8 + 1, *n)).collect();
    ranked.sort_by_key(|x| std::cmp::Reverse(x.1));
    let ((best, n), second) = (ranked[0], ranked[1].1);
    if n >= 4 && n * 3 >= rows && n >= 3 * second.max(1) {
        Some(best)
    } else if n <= 1 {
        Some(0)
    } else {
        None
    }
}

/// Storage in multi-select mode: which cards are selected (green-tinted card background).
/// Returns `(cp, selected)` for each "CP n" line, in the order of `lines`. Measured: selected
/// ≈ 227,248,217 (green leads red by ~20, blue by ~30); unselected ≈ 250,255,248.
pub fn grid_selection(buf: &[u8], width: usize, height: usize, stride: usize, ps: usize, lines: &[Line]) -> Vec<(u32, bool, Option<String>)> {
    if buf.len() < height * stride || ps < 3 {
        return vec![];
    }
    let mut out = Vec::new();
    let tinted = |cx: isize, cy: isize| -> Option<bool> {
        let (mut gr, mut gb, mut n) = (0i64, 0i64, 0i64);
        for dy in -3..=3 {
            for dx in -3..=3 {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                    continue;
                }
                let i = y as usize * stride + x as usize * ps;
                let (r, g, b) = (buf[i] as i64, buf[i + 1] as i64, buf[i + 2] as i64);
                gr += g - r;
                gb += g - b;
                n += 1;
            }
        }
        (n > 0).then(|| gr / n >= 15 && gb / n >= 22)
    };
    // Cards whose CP scrolled off the top: the card background just below the name, left of the
    // bar under it. (Above the name is often already the search header: those cards read as
    // unselected.) A name behind the TAG / TRANSFER buttons can't be told: the buttons are green.
    let buttons = lines.iter().filter(|l| crate::screens::is_select_button(&l.text)).map(|l| l.t).fold(1.0f32, f32::min);
    let cards = crate::screens::storage_grid(lines);
    for (name, l) in crate::screens::name_only_cards(lines, &cards.iter().filter(|f| matches!(f, crate::screens::Fact::GridCard { cp, .. } if *cp > 0)).cloned().collect::<Vec<_>>()) {
        if l.b > buttons - 0.03 {
            continue;
        }
        // A merged line holds several names: this name's share of it.
        let words: Vec<&str> = l.text.split_whitespace().collect();
        let k = words.iter().position(|w| w.contains(name.as_str())).unwrap_or(0) as f32;
        let cx = l.l + (l.r - l.l) * (k + 0.5) / words.len().max(1) as f32;
        let x = ((cx - 0.11) * width as f32) as isize;
        let y = (l.b * height as f32 + 0.012 * width as f32) as isize;
        if let Some(sel) = tinted(x, y) {
            out.push((0, sel, Some(name)));
        }
    }
    for l in lines.iter().filter(|l| l.t > 0.17) {
        let compact: String = l.text.to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
        let Some(cp) = compact.strip_prefix("CP").and_then(|r| r.parse::<u32>().ok()) else { continue };
        // A small patch of card background just left of the "CP" text.
        let cx = ((l.l - 0.03) * width as f32) as isize;
        let cy = (l.cy() * height as f32) as isize;
        let (mut gr, mut gb, mut n) = (0i64, 0i64, 0i64);
        for dy in -3..=3 {
            for dx in -3..=3 {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                    continue;
                }
                let i = y as usize * stride + x as usize * ps;
                let (r, g, b) = (buf[i] as i64, buf[i + 1] as i64, buf[i + 2] as i64);
                gr += g - r;
                gb += g - b;
                n += 1;
            }
        }
        if n > 0 {
            out.push((cp, gr / n >= 15 && gb / n >= 22, None));
        }
    }
    out
}
