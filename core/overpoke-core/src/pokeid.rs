//! OverPoke Pokémon ID: 3 characters of Crockford base32 (no I, L, O, U).
//! See docs/design/naming-and-id.md.

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// 32³ IDs.
pub const MAX_ID: u16 = 32 * 32 * 32 - 1;

pub fn encode(id: u16) -> Option<[char; 3]> {
    if id > MAX_ID {
        return None;
    }
    let c = |v: u16| ALPHABET[(v & 31) as usize] as char;
    Some([c(id >> 10), c(id >> 5), c(id)])
}

/// Decode, tolerating OCR look-alikes (O→0, I/L→1) and lowercase.
pub fn decode(s: &str) -> Option<u16> {
    let mut v: u16 = 0;
    let mut n = 0;
    for ch in s.chars() {
        let ch = match ch.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            'U' => 'V',
            c => c,
        };
        let d = ALPHABET.iter().position(|&a| a as char == ch)? as u16;
        v = (v << 5) | d;
        n += 1;
    }
    (n == 3).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all() {
        for id in 0..=MAX_ID {
            let s: String = encode(id).unwrap().iter().collect();
            assert_eq!(decode(&s), Some(id));
        }
    }

    #[test]
    fn ocr_lookalikes() {
        assert_eq!(decode("K7O"), decode("K70"));
        assert_eq!(decode("kl1"), decode("K11"));
        assert_eq!(decode("K7"), None);
    }
}
