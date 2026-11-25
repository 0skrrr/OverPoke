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
