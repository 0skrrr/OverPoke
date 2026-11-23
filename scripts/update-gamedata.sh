#!/bin/sh
# Refresh core/overpoke-core/assets/gamedata.bin from public community data:
#  - PvPoke gamemaster.json (MIT): species, forms, movesets, PvP stats
#  - PokeMiners game master dump: PvE move stats, type chart, weather, costs
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../core"
TMP=$(mktemp -d)
curl -sSfL -o "$TMP/pvpoke.json" https://raw.githubusercontent.com/pvpoke/pvpoke/master/src/data/gamemaster.json
curl -sSfL -o "$TMP/pm.json" https://raw.githubusercontent.com/PokeMiners/game_masters/master/latest/latest.json
cargo run -q -p overpoke-tools --release -- import "$TMP/pvpoke.json" "$TMP/pm.json" overpoke-core/assets/gamedata.bin
rm -rf "$TMP"
