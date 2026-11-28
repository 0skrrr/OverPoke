package app.overpoke.ui

import android.content.Context
import androidx.compose.foundation.clickable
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
        item(key = "matchups") { MatchupPlanner(ctx, parties, owned) }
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
private fun Suggestion(ctx: Context, league: String, title: String, owned: String, rows: Map<Long, Row6>) = Section("Suggested $title teams") {
    var ready by androidx.compose.runtime.saveable.rememberSaveable(league) { androidx.compose.runtime.mutableStateOf(true) }
    var count by androidx.compose.runtime.saveable.rememberSaveable(league) { androidx.compose.runtime.mutableStateOf(1) }
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        androidx.compose.material3.FilterChip(ready, { ready = true }, { Text("Ready now") })
        androidx.compose.material3.FilterChip(!ready, { ready = false }, { Text("With power-ups") })
    }
    val teams = remember(league, owned, ready, count) { suggestedTeams(league, owned, ready, count) }
    if (teams.isEmpty()) {
        Text(if (ready) "None of your Pokémon with known IVs is ready for this league." else "No Pokémon with known IVs fit this league yet.", style = MaterialTheme.typography.bodySmall)
        return@Section
    }
    teams.forEachIndexed { n, picks ->
        if (teams.size > 1 || count > 1) Text("Team ${n + 1}", Modifier.padding(top = 6.dp), style = MaterialTheme.typography.titleSmall)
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
        Button(onClick = { copySearch(ctx, picks, rows) }, Modifier.fillMaxWidth()) { Text("Copy search for team ${n + 1}") }
    }
    if (teams.size == count) {
        androidx.compose.material3.OutlinedButton(onClick = { count++ }, Modifier.fillMaxWidth()) { Text("+ Add another team") }
    } else {
        Text("Not enough Pokémon left for another team.", style = MaterialTheme.typography.bodySmall)
    }
    Text(
        if (ready && league == "master") "Your strongest by CP right now, one per family, mixing types. Each further team uses Pokémon not in an earlier one."
        else "Ranked by the stats each one reaches at the league's CP cap with its own IVs, one per family, mixing types. Each further team uses Pokémon not in an earlier one. Moves and the current meta aren't considered.",
        style = MaterialTheme.typography.bodySmall,
    )
}

/** Up to `count` teams of 3, each from the Pokémon not used by an earlier team. */
private fun suggestedTeams(league: String, owned: String, ready: Boolean, count: Int): List<JSONArray> {
    val all = JSONArray(owned)
    val used = mutableSetOf<Long>()
    val out = mutableListOf<JSONArray>()
    for (n in 0 until count) {
        val left = JSONArray((0 until all.length()).map { all.getJSONObject(it) }.filter { it.getLong("id") !in used })
        val picks = JSONArray(NativeCore.leagueTeam(league, left.toString(), 3, ready))
        if (picks.length() == 0) break
        for (i in 0 until picks.length()) used += picks.getJSONObject(i).getLong("id")
        out += picks
    }
    return out
}

/**
 * "Who battles who": my 3 against up to 3 opponents, each of mine rated 1-v-1 against each of
 * theirs, and the best pairing. Planning before a battle (e.g. a Rocket line-up, or a friend's
 * team you know): nothing here reads or reacts to a battle in progress.
 */
@Composable
private fun MatchupPlanner(ctx: Context, parties: List<Party>, owned: String) = Section("Matchups: who battles who") {
    val options = remember(parties, owned) {
        val saved = parties.filter { p -> p.members.any { it.id != null } }.map { p ->
            Triple(p.name, p.league ?: "great", p.members.mapNotNull { it.id })
        }
        val suggested = LEAGUES.take(3).mapNotNull { (lg, name) ->
            suggestedTeams(lg, owned, true, 1).firstOrNull()?.let { t -> Triple("Suggested $name", lg, (0 until t.length()).map { t.getJSONObject(it).getLong("id") }) }
        }
        saved + suggested
    }
    if (options.isEmpty()) {
        Text("Save a party in the game (Battle → Party) or get some Pokémon with known IVs first.", style = MaterialTheme.typography.bodySmall)
        return@Section
    }
    var pick by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf(0) }
    var shields by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf(1) }
    var enemies by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf(listOf<String>()) }
    var q by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf("") }
    val (team, league, ids) = options[pick.coerceIn(0, options.lastIndex)]
    Text("My team", style = MaterialTheme.typography.labelLarge)
    androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEachIndexed { i, o -> androidx.compose.material3.FilterChip(pick == i, { pick = i }, { Text(o.first) }) }
    }
    Text("Shields each", style = MaterialTheme.typography.labelLarge)
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        (0..2).forEach { n -> androidx.compose.material3.FilterChip(shields == n, { shields = n }, { Text("$n") }) }
    }
    Text("Opponents (up to 3)", style = MaterialTheme.typography.labelLarge)
    androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        enemies.forEach { id ->
            val name = Dex.all.firstOrNull { it.id == id }?.name ?: id
            androidx.compose.material3.InputChip(true, { enemies = enemies - id }, { Text(name) }, trailingIcon = { Text("✕") })
        }
    }
    if (enemies.size < 3) {
        androidx.compose.material3.OutlinedTextField(q, { q = it }, Modifier.fillMaxWidth(), placeholder = { Text("Add an opponent (name)") }, singleLine = true)
        if (q.length >= 2) for (s in Dex.search(q).filter { it.id !in enemies }.take(5)) {
            Row(Modifier.fillMaxWidth().clickable { enemies = enemies + s.id; q = "" }.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(s.name, Modifier.weight(1f))
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { s.types.forEach { TypePill(it) } }
            }
        }
    }
    if (enemies.isEmpty()) return@Section
    val result = remember(ids, league, enemies, shields) {
        val all = JSONArray(ownedBattleJson(ctx).first.let { a -> (0 until a.length()).map { a.getJSONObject(it) }.filter { it.getLong("id") in ids } })
        JSONArray(NativeCore.matchups(league, all.toString(), JSONArray(enemies).toString(), shields))
    }
    if (result.length() == 0) {
        Text("Couldn't rate these: the team's Pokémon need a known species and CP.", style = MaterialTheme.typography.bodySmall)
        return@Section
    }
    val best = bestPairing(result)
    if (best.isNotEmpty() && result.length() > 1) {
        Text("Best pairing", Modifier.padding(top = 6.dp), style = MaterialTheme.typography.titleSmall)
        for ((enemy, mine) in best) Text("vs $enemy → $mine", fontWeight = FontWeight.SemiBold)
    }
    for (e in 0 until result.length()) {
        val r = result.getJSONObject(e)
        Text(
            "vs ${r.getString("enemyName")} (CP ${r.getInt("enemyCp")}, ${r.getString("enemyMoves")})",
            Modifier.padding(top = 8.dp), style = MaterialTheme.typography.titleSmall,
        )
        val mine = r.getJSONArray("mine")
        for (i in 0 until mine.length()) {
            val m = mine.getJSONObject(i)
            val win = m.getBoolean("win")
            Row(Modifier.fillMaxWidth().padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("${i + 1}.", Modifier.width(24.dp), fontWeight = FontWeight.SemiBold)
                Column(Modifier.weight(1f)) {
                    Text(m.getString("speciesName"), fontWeight = FontWeight.SemiBold)
                    Text(m.getString("moves") + if (m.getBoolean("assumedMoves")) " (assumed moves)" else "", style = MaterialTheme.typography.bodySmall)
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(
                        if (win) "Wins · ${(m.getDouble("myHpLeft") * 100).toInt()}% HP left" else "Loses · them ${(m.getDouble("theirHpLeft") * 100).toInt()}% left",
                        color = if (win) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error,
                        style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.SemiBold,
                    )
                    Text("rating ${m.getInt("rating")}", style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
    Text(
        "1-v-1 simulation with $shields shield(s) each, $team at its current CP, opponents as 15/15/15 at the ${LEAGUES.first { it.first == league }.second} cap with their usual moves. Buffs, switches and baiting aren't modelled.",
        style = MaterialTheme.typography.bodySmall,
    )
}

/** The one-to-one assignment of my Pokémon to opponents with the highest total rating. */
private fun bestPairing(result: JSONArray): List<Pair<String, String>> {
    val enemies = (0 until result.length()).map { result.getJSONObject(it) }
    val ratings = enemies.map { e -> e.getJSONArray("mine").let { a -> (0 until a.length()).associate { a.getJSONObject(it).let { m -> m.getLong("id") to (m.getString("speciesName") to m.getInt("rating")) } } } }
    val mine = ratings.flatMap { it.keys }.distinct()
    if (mine.size < enemies.size) return emptyList()
    var best: List<Long>? = null
    var bestScore = -1
    fun go(chosen: List<Long>) {
        if (chosen.size == enemies.size) {
            val score = chosen.withIndex().sumOf { (i, id) -> ratings[i][id]?.second ?: 0 }
            if (score > bestScore) { bestScore = score; best = chosen }
            return
        }
        for (id in mine) if (id !in chosen) go(chosen + id)
    }
    go(emptyList())
    return best?.withIndex()?.map { (i, id) -> enemies[i].getString("enemyName") to (ratings[i][id]?.first ?: "?") }.orEmpty()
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
