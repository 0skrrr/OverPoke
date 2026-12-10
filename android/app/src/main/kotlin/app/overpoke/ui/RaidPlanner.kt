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
import androidx.compose.material3.OutlinedButton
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
fun RaidPlanner(bossId: String, tags: List<String>) = Section("Raid boss: my best counters") {
    val legendary = tags.any { it == "legendary" || it == "mythical" || it == "ultrabeast" }
    val defaultTier = when {
        "mega" in tags && legendary -> 7
        "mega" in tags -> 6
        legendary -> 5
        else -> 3
    }
    val ctx = LocalContext.current
    var tier by rememberSaveable(bossId) { mutableStateOf(defaultTier) }
    var useWeather by rememberSaveable(bossId) { mutableStateOf(true) }
    var partyCount by rememberSaveable(bossId) { mutableStateOf(1) }
    val weather = remember { Prefs.boostedTypes(ctx) }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf(1 to "Tier 1", 3 to "Tier 3", 5 to "Tier 5", 6 to "Mega", 7 to "Legendary mega").forEach { (t, n) ->
            FilterChip(tier == t, { tier = t }, { Text(n) })
        }
        if (weather.isNotEmpty()) FilterChip(useWeather, { useWeather = !useWeather }, { Text("Weather: $weather") })
    }
    val (owned, rows) = remember { ownedBattleJson(ctx) }
    val w = if (useWeather) weather else ""
    // Each further party: the best 6 of the Pokémon not already in an earlier one.
    val parties = remember(bossId, tier, w, partyCount, owned) {
        val used = mutableSetOf<Long>()
        val out = mutableListOf<JSONArray>()
        for (n in 0 until partyCount) {
            val left = JSONArray((0 until owned.length()).map { owned.getJSONObject(it) }.filter { it.getLong("id") !in used })
            val picks = JSONArray(NativeCore.raidCounters(bossId, tier, w, left.toString(), 6))
            if (picks.length() == 0) break
            for (i in 0 until picks.length()) used += picks.getJSONObject(i).getLong("id")
            out += picks
        }
        out.toList()
    }
    if (parties.isEmpty()) {
        Text("No saved Pokémon to rank yet. Scroll your storage and open some Pokémon first.", style = MaterialTheme.typography.bodySmall)
        return@Section
    }
    parties.forEachIndexed { n, picks ->
        val list = (0 until picks.length()).map { picks.getJSONObject(it) }
        val share = list.sumOf { it.getDouble("share") }
        val secs = list.sumOf { it.getDouble("seconds") } + (list.size - 1)
        Text(
            "Party ${n + 1}: ${pct(share)} of the boss per run (~${clock(secs)})",
            Modifier.padding(top = 8.dp), style = MaterialTheme.typography.titleSmall,
        )
        list.forEachIndexed { i, p ->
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
                Column(horizontalAlignment = Alignment.End) {
                    Text(pct(p.getDouble("share")), fontWeight = FontWeight.SemiBold)
                    Text("%.1f DPS · %d s".format(p.getDouble("dps"), p.getDouble("seconds").toInt()), style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        Button(onClick = { copySearch(ctx, picks, rows) }, Modifier.fillMaxWidth()) { Text("Copy search for party ${n + 1}") }
    }
    if (parties.size == partyCount) {
        OutlinedButton(onClick = { partyCount++ }, Modifier.fillMaxWidth()) { Text("+ Add another party") }
    } else {
        Text("Not enough saved Pokémon left for another party.", style = MaterialTheme.typography.bodySmall)
    }
    Text("Paste a search into the search bar when picking your raid party: it shows exactly those Pokémon.", style = MaterialTheme.typography.bodySmall)
    val outlook = remember(parties, tier) {
        val arr = JSONArray(parties.map { picks ->
            JSONArray((0 until picks.length()).map { i -> picks.getJSONObject(i).let { p -> JSONObject().put("tdo", p.getDouble("tdo")).put("seconds", p.getDouble("seconds")) } })
        })
        JSONObject(NativeCore.raidOutlook(tier, arr.toString()))
    }
    Spacer(Modifier.padding(4.dp))
    RaidOutlook(outlook, parties.size)
}

@Composable
private fun RaidOutlook(o: JSONObject, parties: Int) {
    Text(if (parties > 1) "Expected result (parties 1–$parties in turn, revived and repeated)" else "Expected result (party revived and repeated)", style = MaterialTheme.typography.titleSmall)
    val limit = o.getDouble("timeLimit")
    KV("Boss HP", "%,d".format(o.getInt("bossHp")))
    KV("Alone before the ${clock(limit)} timer", pct(o.getDouble("soloShare")) + " (%.1f runs)".format(o.getDouble("runsInTime")))
    if (!o.isNull("runsToWin")) {
        KV("Runs to take it down", "${o.getInt("runsToWin")} (~${clock(o.getDouble("secondsToWin"))})")
        KV("Revives that takes", o.getInt("revives").toString())
    }
    val trainers = o.getInt("trainers")
    KV("Trainers like you needed", if (trainers <= 1) "1: you can solo it" else trainers.toString())
    Text(
        "Estimate from average boss attacks (no dodging), 15 s lost per rejoin. Friendship and other trainers add damage.",
        style = MaterialTheme.typography.bodySmall,
    )
}

private fun pct(share: Double) = "%.1f%%".format(share * 100)

private fun clock(secs: Double): String = secs.toInt().let { "%d:%02d".format(it / 60, it % 60) }

/**
 * My saved Pokémon as the battle maths needs them (species, CP, IVs when exact, level, moves,
 * shadow), plus the name rows used for searches.
 */
internal fun ownedBattleJson(ctx: Context): Pair<JSONArray, Map<Long, Row6>> {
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
    return owned to rows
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
