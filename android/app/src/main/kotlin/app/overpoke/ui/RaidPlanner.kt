package app.overpoke.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.overpoke.capture.Prefs
import app.overpoke.core.NativeCore
import app.overpoke.data.Db
import org.json.JSONArray
import org.json.JSONObject

internal data class Row6(val id: Long, val nickname: String?, val suggested: String?)

/**
 * "Raid boss: best counters from my Pokémon". Pre-battle planning only (like any raid-counter
 * site): it never acts during a battle. The search it copies selects exactly these Pokémon in
 * the game's party picker.
 */
@Composable
fun RaidPlanner(bossId: String, legendary: Boolean) = Section("Raid boss: my best counters") {
    val ctx = LocalContext.current
    var tier by rememberSaveable(bossId) { mutableStateOf(if (legendary) 5 else 3) }
    var useWeather by rememberSaveable(bossId) { mutableStateOf(true) }
    val weather = remember { Prefs.boostedTypes(ctx) }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf(1 to "Tier 1", 3 to "Tier 3", 5 to "Tier 5", 6 to "Mega", 7 to "Legendary mega").forEach { (t, n) ->
            FilterChip(tier == t, { tier = t }, { Text(n) })
        }
        if (weather.isNotEmpty()) FilterChip(useWeather, { useWeather = !useWeather }, { Text("Weather: $weather") })
    }
    val (picks, rows) = remember(bossId, tier, useWeather) { compute(ctx, bossId, tier, if (useWeather) weather else "") }
    if (picks.length() == 0) {
        Text("No saved Pokémon to rank yet. Scroll your storage and open some Pokémon first.", style = MaterialTheme.typography.bodySmall)
        return@Section
    }
    for (i in 0 until picks.length()) {
        val p = picks.getJSONObject(i)
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("${i + 1}.", Modifier.width(24.dp), fontWeight = FontWeight.SemiBold)
            Column(Modifier.weight(1f)) {
                Text("${p.getString("speciesName")}  CP ${p.getInt("cp")}", fontWeight = FontWeight.SemiBold)
                Text(
                    "${p.getString("fast")} / ${p.getString("charged")}" +
                        (if (p.getBoolean("assumedMoves")) " (assumed moves)" else "") +
                        (if (p.getBoolean("assumedStats")) " · IVs unknown" else ""),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Text("%.1f DPS".format(p.getDouble("dps")), style = MaterialTheme.typography.bodySmall)
        }
    }
    Spacer(Modifier.padding(4.dp))
    Button(onClick = { copySearch(ctx, picks, rows) }, Modifier.fillMaxWidth()) { Text("Copy search for these ${picks.length()}") }
    Text(
        "Paste it into the search bar when picking your raid party: it shows exactly these Pokémon.",
        style = MaterialTheme.typography.bodySmall,
    )
}

private fun compute(ctx: Context, bossId: String, tier: Int, weather: String): Pair<JSONArray, Map<Long, Row6>> {
    val db = Db.get(ctx).readableDatabase
    val owned = JSONArray()
    val rows = mutableMapOf<Long, Row6>()
    db.rawQuery(
        """SELECT id, species_id, cp, iv_atk, iv_def, iv_sta, iv_exact, level, fast_move, charged_move1, charged_move2, shadow,
                  nickname, suggested_name
           FROM pokemon WHERE gone_at IS NULL AND species_id != '?' AND cp IS NOT NULL""",
        null,
    ).use { c ->
        while (c.moveToNext()) {
            val exact = c.getInt(6) == 1 && !c.isNull(3)
            owned.put(JSONObject().apply {
                put("id", c.getLong(0)); put("species", c.getString(1)); put("cp", c.getInt(2))
                if (exact) put("iv", JSONArray(listOf(c.getInt(3), c.getInt(4), c.getInt(5)))) else put("iv", JSONObject.NULL)
                if (exact && !c.isNull(7)) put("level", c.getDouble(7)) else put("level", JSONObject.NULL)
                put("fast", if (c.isNull(8)) JSONObject.NULL else c.getString(8))
                put("charged", JSONArray(listOfNotNull(c.getString(9), c.getString(10))))
                put("shadow", c.getInt(11) == 1)
            })
            rows[c.getLong(0)] = Row6(c.getLong(0), c.getString(12), c.getString(13))
        }
    }
    return JSONArray(NativeCore.raidCounters(bossId, tier, weather, owned.toString(), 6)) to rows
}

/**
 * In-game search that selects exactly these Pokémon: an OverPoke-named Pokémon by its name
 * prefix (purpose + ID, unique), others by species and CP, joined with "," (OR).
 */
internal fun copySearch(ctx: Context, picks: JSONArray, rows: Map<Long, Row6>) {
    val parts = (0 until picks.length()).map { i ->
        val p = picks.getJSONObject(i)
        val row = rows[p.getLong("id")]
        val named = row?.suggested?.takeIf { s -> row.nickname?.let { app.overpoke.data.Fuzzy.norm(it) == app.overpoke.data.Fuzzy.norm(s) } == true }
        named?.take(5) ?: (p.getString("speciesName").substringBefore(" (").lowercase() + "&cp" + p.getInt("cp"))
    }
    val search = parts.distinct().joinToString(",")
    ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("OverPoke search", search))
    Toast.makeText(ctx, "Copied: $search", Toast.LENGTH_LONG).show()
}
