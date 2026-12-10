//! Pokémon types in game-master order (the order of `typeEffective.attackScalar`).

pub const TYPE_COUNT: usize = 18;
/// Marker for "no second type".
pub const NONE: u8 = u8::MAX;

pub const NAMES: [&str; TYPE_COUNT] = [
    "normal", "fighting", "flying", "poison", "ground", "rock", "bug", "ghost", "steel", "fire", "water",
    "grass", "electric", "psychic", "ice", "dragon", "dark", "fairy",
];

pub fn by_name(name: &str) -> Option<u8> {
    let n = name.trim().to_ascii_lowercase();
    let n = n.strip_prefix("pokemon_type_").unwrap_or(&n);
    NAMES.iter().position(|t| *t == n).map(|i| i as u8)
}

pub fn name(t: u8) -> &'static str {
    NAMES.get(t as usize).copied().unwrap_or("none")
}

/// Attack-type × defend-type multipliers (1.6 / 1.0 / 0.625 / 0.390625).
pub type Chart = [[f32; TYPE_COUNT]; TYPE_COUNT];

/// Effectiveness of a move type against a (possibly dual-typed) defender.
pub fn effectiveness(chart: &Chart, move_type: u8, defender: [u8; 2]) -> f32 {
    let row = &chart[move_type as usize];
    defender.iter().filter(|t| **t != NONE).map(|t| row[*t as usize]).product()
}
