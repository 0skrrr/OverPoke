//! Nearest-neighbour screen classifier over thumbnails.
//!
//! Templates are built offline from labelled screenshots (`overpoke-tools build`) and
//! embedded into the binary. Classifying one frame = ~150 distance computations over
//! 936 bytes, i.e. microseconds.

use crate::thumb::{Thumb, THUMB_LEN, TW};

/// Rows of the thumbnail that hold the screen's header (tabs, titles). They identify a screen far
/// better than the content below, so they count extra in the classifier distance.
const HEADER_ROWS: usize = 6;
const HEADER_WEIGHT: u32 = 4;

fn distance(a: &Thumb, b: &Thumb) -> u32 {
    let split = HEADER_ROWS * TW * 3;
    let d = |x: &[u8], y: &[u8]| -> u32 { x.iter().zip(y).map(|(p, q)| (*p as i32 - *q as i32).unsigned_abs()).sum() };
    let total = d(&a[..split], &b[..split]) * HEADER_WEIGHT + d(&a[split..], &b[split..]);
    total / (split as u32 * HEADER_WEIGHT + (THUMB_LEN - split) as u32)
}

const MAGIC: &[u8; 4] = b"OPT1";

pub struct Classifier {
    pub labels: Vec<String>,
    templates: Vec<(u16, Thumb)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prediction {
    /// Index into `labels`, or `None` when nothing is close enough.
    pub label: Option<u16>,
    /// Distance to the nearest template.
    pub distance: u32,
}

impl Classifier {
    pub fn new(labels: Vec<String>, templates: Vec<(u16, Thumb)>) -> Self {
        Self { labels, templates }
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    /// Nearest neighbour. `max_distance` rejects frames that don't look like any known screen
    /// (other apps, animations).
    pub fn classify(&self, t: &Thumb, max_distance: u32) -> Prediction {
        self.classify_excluding(t, max_distance, usize::MAX)
    }

    /// Same as [`classify`] but ignores template `skip` (for leave-one-out evaluation).
    pub fn classify_excluding(&self, t: &Thumb, max_distance: u32, skip: usize) -> Prediction {
        let mut best = (u32::MAX, None);
        for (i, (label, tpl)) in self.templates.iter().enumerate() {
            if i == skip {
                continue;
            }
            let d = distance(t, tpl);
            if d < best.0 {
                best = (d, Some(*label));
            }
        }
        Prediction { label: if best.0 <= max_distance { best.1 } else { None }, distance: best.0 }
    }

    pub fn template(&self, i: usize) -> (u16, &Thumb) {
        let (l, t) = &self.templates[i];
        (*l, t)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.labels.len() as u16).to_le_bytes());
        for l in &self.labels {
            out.push(l.len() as u8);
            out.extend_from_slice(l.as_bytes());
        }
        out.extend_from_slice(&(self.templates.len() as u32).to_le_bytes());
        for (label, t) in &self.templates {
            out.extend_from_slice(&label.to_le_bytes());
            out.extend_from_slice(t);
        }
        out
    }

    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        let mut p = 0usize;
        let mut take = |n: usize| {
            let s = b.get(p..p + n);
            p += n;
            s
        };
        if take(4)? != MAGIC {
            return None;
        }
        let n_labels = u16::from_le_bytes(take(2)?.try_into().ok()?) as usize;
        let mut labels = Vec::with_capacity(n_labels);
        for _ in 0..n_labels {
            let len = take(1)?[0] as usize;
            labels.push(String::from_utf8(take(len)?.to_vec()).ok()?);
        }
        let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let mut templates = Vec::with_capacity(n);
        for _ in 0..n {
            let label = u16::from_le_bytes(take(2)?.try_into().ok()?);
            let mut t = [0u8; THUMB_LEN];
            t.copy_from_slice(take(THUMB_LEN)?);
            templates.push((label, t));
        }
        Some(Self { labels, templates })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_nearest() {
        let a = [10u8; THUMB_LEN];
        let b = [200u8; THUMB_LEN];
        let c = Classifier::new(vec!["dark".into(), "light".into()], vec![(0, a), (1, b)]);
        let c = Classifier::from_bytes(&c.to_bytes()).unwrap();
        assert_eq!(c.classify(&[20u8; THUMB_LEN], 50).label, Some(0));
        assert_eq!(c.classify(&[190u8; THUMB_LEN], 50).label, Some(1));
        assert_eq!(c.classify(&[100u8; THUMB_LEN], 50).label, None);
    }
}
