package app.overpoke.ui

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.overpoke.core.NativeCore
import app.overpoke.data.Db
import org.json.JSONArray
import org.json.JSONObject

private val LEAGUES = listOf("great" to "Great League", "ultra" to "Ultra League", "master" to "Master League", "raids" to "Gyms & Raids", "max" to "Power Spots")
private val CAPS = mapOf("great" to 1500, "ultra" to 2500)

private data class Member(val cp: Int, val card: String?, val nickname: String?, val id: Long?, val species: String?, val gone: Boolean, val greatRank: Int?, val ultraRank: Int?)
private data class Party(val name: String, val league: String?, val lastSeen: Long, val members: List<Member>)

/**
 * Battle parties as saved in the game (read from Battle → Party), checked against storage, and
 * suggested teams from the user's own Pokémon. Planning before a battle only: nothing here is
 * used while a battle runs.
 */
@Composable
fun PartiesScreen(modifier: Modifier) {
    val ctx = LocalContext.current
    val parties = remember { loadParties(ctx) }
    val (owned, rows) = remember { ownedJson(ctx) }
    LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            Text("Battle parties", Modifier.padding(top = 8.dp), style = MaterialTheme.typography.headlineSmall)
            Text(
                "Your parties as saved in the game (open Battle → Party to update them), and teams OverPoke suggests from your own Pokémon.",
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (parties.isEmpty()) item {
            Section("No parties yet") { Text("Open Battle → Party in Pokémon GO and scroll through your parties once.", style = MaterialTheme.typography.bodySmall) }
        }
        for (p in parties) item(key = "p" + p.name) { PartyCard(p) }
        for ((league, title) in LEAGUES.take(3)) item(key = "s$league") { Suggestion(ctx, league, title, owned, rows) }
    }
}

@Composable
private fun PartyCard(p: Party) {
    val title = LEAGUES.firstOrNull { it.first == p.league }?.second ?: "League unknown"
    Section("${p.name} · $title") {
        val cap = CAPS[p.league]
        for (m in p.members) {
            val name = m.species?.let { Dex.all.firstOrNull { d -> d.id == it }?.name } ?: "?"
            val rank = when (p.league) { "great" -> m.greatRank; "ultra" -> m.ultraRank; else -> null }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("$name  CP ${m.cp}", fontWeight = FontWeight.SemiBold)
                    Text(m.nickname ?: m.card ?: "", style = MaterialTheme.typography.bodySmall)
                }
                rank?.let { Text("rank #$it", style = MaterialTheme.typography.bodySmall) }
            }
            val warn = when {
                m.id == null -> "Not identified yet: open this Pokémon once."
                m.gone -> "⚠ Not in your storage any more."
                cap != null && m.cp > cap -> "⚠ Above the ${cap} CP cap."
                cap != null && m.cp < cap * 0.9 -> "Can be powered up (CP ${m.cp} of $cap)."
                else -> null
            }
            warn?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error.takeIf { _ -> it.startsWith("⚠") } ?: MaterialTheme.colorScheme.onSurfaceVariant) }
        }
        Text("Last seen ${java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.SHORT, java.text.DateFormat.SHORT).format(java.util.Date(p.lastSeen))}", style = MaterialTheme.typography.labelSmall)
    }
}

@Composable
private fun Suggestion(ctx: Context, league: String, title: String, owned: String, rows: Map<Long, Row6>) = Section("Suggested $title team") {
    var ready by androidx.compose.runtime.saveable.rememberSaveable(league) { androidx.compose.runtime.mutableStateOf(true) }
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        androidx.compose.material3.FilterChip(ready, { ready = true }, { Text("Ready now") })
        androidx.compose.material3.FilterChip(!ready, { ready = false }, { Text("With power-ups") })
    }
    val picks = remember(league, owned, ready) { JSONArray(NativeCore.leagueTeam(league, owned, 3, ready)) }
    if (picks.length() == 0) {
        Text(if (ready) "None of your Pokémon with known IVs is ready for this league." else "No Pokémon with known IVs fit this league yet.", style = MaterialTheme.typography.bodySmall)
        return@Section
    }
    for (i in 0 until picks.length()) {
        val p = picks.getJSONObject(i)
        Row(Modifier.fillMaxWidth().padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("${i + 1}.", Modifier.width(24.dp), fontWeight = FontWeight.SemiBold)
            Column(Modifier.weight(1f)) {
                Text("${p.getString("speciesName")}  CP ${p.getInt("cp")}", fontWeight = FontWeight.SemiBold)
                val types = p.getJSONArray("types").let { t -> (0 until t.length()).joinToString(" / ") { t.getString(it) } }
                val up = if (!(ready && league == "master") && p.getInt("targetCp") > p.getInt("cp")) " · power up to CP ${p.getInt("targetCp")} (level ${p.getDouble("level")})" else ""
                Text("$types$up", style = MaterialTheme.typography.bodySmall)
            }
            if (league != "master") Text("rank #${p.getInt("rank")}", style = MaterialTheme.typography.bodySmall)
        }
    }
    Button(onClick = { copySearch(ctx, picks, rows) }, Modifier.fillMaxWidth()) { Text("Copy search for these ${picks.length()}") }
    Text(
        if (ready && league == "master") "Your strongest by CP right now, one per family, mixing types. Moves and the current meta aren't considered."
        else "Ranked by the stats each one reaches at the league's CP cap with its own IVs, one per family, mixing types. Moves and the current meta aren't considered.",
        style = MaterialTheme.typography.bodySmall,
    )
}

private fun loadParties(ctx: Context): List<Party> {
    val db = Db.get(ctx).readableDatabase
    val members = mutableMapOf<String, MutableList<Member>>()
    db.rawQuery(
        """SELECT m.party, m.cp, m.card_name, m.pokemon_id, p.species_id, p.gone_at IS NOT NULL, p.great_rank, p.ultra_rank, p.nickname
           FROM battle_party_member m LEFT JOIN pokemon p ON p.id = m.pokemon_id ORDER BY m.party, m.slot""",
        null,
    ).use { c ->
        while (c.moveToNext()) members.getOrPut(c.getString(0)) { mutableListOf() } += Member(
            c.getInt(1), c.getString(2), c.getString(8), if (c.isNull(3)) null else c.getLong(3), c.getString(4), c.getInt(5) == 1,
            if (c.isNull(6)) null else c.getInt(6), if (c.isNull(7)) null else c.getInt(7),
        )
    }
    return db.rawQuery("SELECT name, league, last_seen FROM battle_party", null).use { c ->
        buildList { while (c.moveToNext()) add(Party(c.getString(0), c.getString(1), c.getLong(2), members[c.getString(0)].orEmpty())) }
    }.sortedWith(compareBy({ LEAGUES.indexOfFirst { l -> l.first == it.league }.let { i -> if (i < 0) 99 else i } }, { it.name }))
}

private fun ownedJson(ctx: Context): Pair<String, Map<Long, Row6>> {
    val db = Db.get(ctx).readableDatabase
    val out = JSONArray()
    val rows = mutableMapOf<Long, Row6>()
    db.rawQuery(
        "SELECT id, species_id, cp, iv_atk, iv_def, iv_sta, nickname, suggested_name FROM pokemon WHERE gone_at IS NULL AND iv_exact = 1 AND iv_atk IS NOT NULL AND cp > 0",
        null,
    ).use { c ->
        while (c.moveToNext()) {
            out.put(JSONObject().apply {
                put("id", c.getLong(0)); put("species", c.getString(1)); put("cp", c.getInt(2))
                put("iv", JSONArray(listOf(c.getInt(3), c.getInt(4), c.getInt(5))))
            })
            rows[c.getLong(0)] = Row6(c.getLong(0), c.getString(6), c.getString(7))
        }
    }
    return out.toString() to rows
}
