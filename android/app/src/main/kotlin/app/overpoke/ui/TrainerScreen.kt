package app.overpoke.ui

import android.database.Cursor
import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import app.overpoke.data.Db

private data class Ctr(val key: String, val value: Int, val max: Int?)

private enum class TrainerTab(val label: String) {
    Overview("Overview"), Friends("Friends"), Gifts("Gifts"), Items("Items"), Eggs("Eggs"), Gyms("Gym badges"), Medals("Medals"), Buddies("Buddies")
}

private fun <T> Cursor.rows(map: Cursor.() -> T): List<T> = use { buildList { while (moveToNext()) add(map()) } }

private fun ago(ms: Long?): String =
    if (ms == null || ms == 0L) "—" else DateUtils.getRelativeTimeSpanString(ms, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString()

@Composable
fun TrainerScreen(modifier: Modifier) {
    var tab by rememberSaveable { mutableStateOf(TrainerTab.Overview) }
    Column(modifier.fillMaxSize()) {
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            TrainerTab.entries.forEach { t -> FilterChip(tab == t, { tab = t }, { Text(t.label) }) }
        }
        when (tab) {
            TrainerTab.Overview -> Overview()
            TrainerTab.Friends -> Friends()
            TrainerTab.Gifts -> Gifts()
            TrainerTab.Items -> Items()
            TrainerTab.Eggs -> Eggs()
            TrainerTab.Gyms -> Gyms()
            TrainerTab.Medals -> Medals()
            TrainerTab.Buddies -> Buddies()
        }
    }
}

@Composable
private fun Overview() {
    val db = Db.get(LocalContext.current).readableDatabase
    val counters = remember { db.rawQuery("SELECT key, value, max FROM counter ORDER BY key", null).rows { Ctr(getString(0), getInt(1), if (isNull(2)) null else getInt(2)) } }
    val stats = remember { db.rawQuery("SELECT key, value FROM trainer_stat WHERE key NOT LIKE 'friend:%' ORDER BY key", null).rows { getString(0) to getString(1) } }
    val names = mapOf(
        "storage" to "Pokémon storage", "bag" to "Item bag", "eggs" to "Egg storage", "egg_bonus" to "Bonus egg storage",
        "friends" to "Friends", "search_results" to "Last search results",
        "distance" to "Distance walked", "caught" to "Pokémon caught", "pokestops" to "PokéStops visited",
        "total_xp" to "Total XP", "start_date" to "Playing since", "week_km" to "Walked this week",
    )
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            Text("Everything here was read from your own screen and never leaves this phone.", style = MaterialTheme.typography.bodySmall)
        }
        item {
            Section("Trainer") {
                if (stats.isEmpty()) Text("Open your profile (ME tab) once to fill this in.", style = MaterialTheme.typography.bodySmall)
                stats.forEach { (k, v) -> KV(names[k] ?: k, v) }
            }
        }
        item {
            Section("Storage & counters") {
                val main = counters.filter { !it.key.startsWith("tag:") }
                if (main.isEmpty()) Text("Open your Pokémon storage, bag and friends list once.", style = MaterialTheme.typography.bodySmall)
                main.forEach { c -> KV(names[c.key] ?: c.key, "${c.value}" + (c.max?.let { " / $it" } ?: "")) }
            }
        }
        item {
            val tags = counters.filter { it.key.startsWith("tag:") }
            if (tags.isNotEmpty()) Section("Tags") { tags.forEach { KV(it.key.removePrefix("tag:"), "${it.value}") } }
        }
    }
}

@Composable
private fun Friends() {
    val db = Db.get(LocalContext.current).readableDatabase
    val rows = remember {
        db.rawQuery(
            "SELECT trainer_name, nickname, level, status, gift_waiting, last_gift_received, last_gift_sent, friends_since FROM friend WHERE gone_at IS NULL ORDER BY trainer_name COLLATE NOCASE",
            null,
        ).rows { listOf(getString(0), getString(1), if (isNull(2)) null else getInt(2).toString(), getString(3), getInt(4).toString(), if (isNull(5)) null else getLong(5).toString(), if (isNull(6)) null else getLong(6).toString(), getString(7)) }
    }
    if (rows.isEmpty()) {
        Hint("Open your friends list and scroll through it once. Opening gifts and sending gifts is recorded automatically.")
        return
    }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        item { Text("${rows.size} friends", style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(vertical = 8.dp)) }
        items(rows.size) { i ->
            val r = rows[i]
            Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                Row {
                    Text(r[0]!!, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    if (r[4] == "1") Text("🎁 gift waiting", style = MaterialTheme.typography.labelMedium)
                }
                Text(
                    listOfNotNull(r[1]?.let { "“$it”" }, r[2]?.let { "Level $it" }, r[3]).joinToString(" · "),
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    "Received ${ago(r[5]?.toLong())} · Sent ${ago(r[6]?.toLong())} · Seen since ${r[7] ?: "—"}",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Gifts() {
    val db = Db.get(LocalContext.current).readableDatabase
    val rows = remember {
        db.rawQuery(
            "SELECT g.direction, g.at, f.trainer_name, g.stop_name, g.place FROM gift g LEFT JOIN friend f ON f.id = g.friend_id ORDER BY g.at DESC LIMIT 300",
            null,
        ).rows { listOf(getString(0), getLong(1).toString(), getString(2), getString(3), getString(4)) }
    }
    if (rows.isEmpty()) { Hint("Gifts you open and send will appear here, with their postcards."); return }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        items(rows.size) { i ->
            val r = rows[i]
            Column(Modifier.padding(vertical = 8.dp)) {
                Text((if (r[0] == "received") "From " else "To ") + (r[2] ?: "?"), fontWeight = FontWeight.SemiBold)
                Text(listOfNotNull(r[3], r[4], ago(r[1]?.toLong())).joinToString(" · "), style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Items() {
    val db = Db.get(LocalContext.current).readableDatabase
    val rows = remember {
        db.rawQuery(
            "SELECT item, count, MAX(at) FROM item_count GROUP BY item ORDER BY item", null,
        ).rows { Triple(getString(0), getInt(1), getLong(2)) }
    }
    if (rows.isEmpty()) { Hint("Scroll through your item bag once to record your items."); return }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        items(rows.size) { i ->
            val (name, count, at) = rows[i]
            Row(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                Column(Modifier.weight(1f)) {
                    Text(name)
                    Text("seen ${ago(at)}", style = MaterialTheme.typography.bodySmall)
                }
                Text("×$count", fontWeight = FontWeight.SemiBold)
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Eggs() {
    val db = Db.get(LocalContext.current).readableDatabase
    val rows = remember {
        db.rawQuery("SELECT km, walked, received_place, received_date FROM egg WHERE gone_at IS NULL ORDER BY km, walked DESC", null)
            .rows { listOf(getInt(0).toString(), getDouble(1).toString(), getString(2), getString(3)) }
    }
    if (rows.isEmpty()) { Hint("Open your eggs once. Opening an egg shows where it came from."); return }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        items(rows.size) { i ->
            val r = rows[i]
            Column(Modifier.padding(vertical = 8.dp)) {
                // Rounded up to 0.1 km, so a nearly hatched egg never reads as less than it is.
                val walked = kotlin.math.ceil((r[1]?.toDouble() ?: 0.0) * 10 - 1e-9) / 10
                Text("${r[0]} km egg · %.1f km walked".format(walked), fontWeight = FontWeight.SemiBold)
                if (r[2] != null) Text("Received in ${r[2]}" + (r[3]?.let { " on $it" } ?: ""), style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

private val TIERS = listOf("No badge", "Bronze", "Silver", "Gold", "Platinum")

@Composable
private fun Gyms() {
    val db = Db.get(LocalContext.current).readableDatabase
    // Gyms with a Pokémon of yours first, then by badge level.
    val rows = remember {
        db.rawQuery(
            """SELECT name, tier, victories, time_defended, treats, defending, defending_at, truncated, last_seen
               FROM gym_badge ORDER BY defending IS NULL, tier IS NULL, tier DESC, name COLLATE NOCASE""",
            null,
        ).rows {
            listOf(getString(0), if (isNull(1)) null else getInt(1).toString(), if (isNull(2)) null else getInt(2).toString(), getString(3),
                if (isNull(4)) null else getInt(4).toString(), getString(5), if (isNull(6)) null else getLong(6).toString(), getInt(7).toString(), getLong(8).toString())
        }
    }
    // Today tab → "Pokémon in Gyms".
    val defending = remember {
        db.rawQuery("SELECT value, at FROM trainer_stat WHERE key = 'gym_defenders'", null).rows { getString(0) to getLong(1) }.firstOrNull()
    }
    if (rows.isEmpty() && defending == null) { Hint("Open Profile → Gym badges and tap through your badges once."); return }
    val byTier = rows.groupingBy { it[1]?.toInt() }.eachCount()
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        defending?.let { (list, at) ->
            item {
                Column(Modifier.padding(top = 8.dp)) {
                    Text("🛡 Defending now (Today tab, ${ago(at)})", fontWeight = FontWeight.SemiBold)
                    Text(list, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        item {
            Text(
                "${rows.size} gyms · " + (3 downTo 1).mapNotNull { t -> byTier[t]?.let { "$it ${TIERS[t].lowercase()}" } }.joinToString(" · "),
                style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(vertical = 8.dp),
            )
        }
        items(rows.size) { i ->
            val r = rows[i]
            Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                Row {
                    Text(r[0]!! + if (r[7] == "1") "…" else "", fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    Text(r[1]?.toInt()?.let { TIERS.getOrNull(it) } ?: "—", style = MaterialTheme.typography.labelLarge)
                }
                r[5]?.let { Text("🛡 Your Pokémon is defending here: $it (seen ${ago(r[6]?.toLong())})", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary) }
                val nums = listOfNotNull(r[2]?.let { "$it victories" }, r[3]?.let { "defended $it" }, r[4]?.let { "$it treats" })
                Text((nums + "seen ${ago(r[8]?.toLong())}").joinToString(" · "), style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Medals() {
    val db = Db.get(LocalContext.current).readableDatabase
    // Closest to their next goal first; completed medals last.
    val rows = remember {
        db.rawQuery(
            """SELECT m.name, m.progress, m.goal, m.last_seen,
                      (SELECT s.progress FROM medal_snapshot s WHERE s.name = m.name ORDER BY s.at ASC LIMIT 1),
                      (SELECT MIN(s.at) FROM medal_snapshot s WHERE s.name = m.name)
               FROM medal m ORDER BY m.goal IS NULL, CAST(m.progress AS REAL) / m.goal DESC""",
            null,
        ).rows { listOf(getString(0), getDouble(1).toString(), if (isNull(2)) null else getInt(2).toString(), getLong(3).toString(), if (isNull(4)) null else getDouble(4).toString(), if (isNull(5)) null else getLong(5).toString()) }
    }
    if (rows.isEmpty()) { Hint("Open Profile → Medals and tap through your medals once."); return }
    fun fmt(v: Double) = if (v % 1.0 == 0.0) "%,d".format(v.toLong()) else "%,.1f".format(v)
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        item { Text("${rows.size} medals", style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(vertical = 8.dp)) }
        items(rows.size) { i ->
            val r = rows[i]
            val progress = r[1]!!.toDouble()
            val goal = r[2]?.toDouble()
            Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                Row {
                    Text(r[0]!!, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    Text(if (goal == null) "${fmt(progress)} ✓ complete" else "${fmt(progress)} / ${fmt(goal)}", style = MaterialTheme.typography.labelLarge)
                }
                if (goal != null) {
                    androidx.compose.material3.LinearProgressIndicator(
                        progress = { (progress / goal).toFloat().coerceIn(0f, 1f) },
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                    )
                }
                // Gained since first seen, once there's history.
                val first = r[4]?.toDouble()
                val gained = if (first != null && progress > first) " · +${fmt(progress - first)} since ${ago(r[5]?.toLong())}" else ""
                Text("seen ${ago(r[3]?.toLong())}$gained", style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Buddies() {
    val db = Db.get(LocalContext.current).readableDatabase
    val rows = remember {
        db.rawQuery(
            """SELECT species, days, last_together, caught_date, caught_place, walk_km, treats, play, battles, snapshots, new_places, routes
               FROM buddy_history ORDER BY days IS NULL, days DESC""",
            null,
        ).rows { List(12) { i -> if (isNull(i)) null else getString(i) } }
    }
    if (rows.isEmpty()) { Hint("Open Profile → Buddy History and look at your buddies once (scroll down for the activities)."); return }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        item { Text("${rows.size} buddies", style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(vertical = 8.dp)) }
        items(rows.size) { i ->
            val r = rows[i]
            Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                Row {
                    Text(r[0]!!, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    r[1]?.let { Text("$it days together", style = MaterialTheme.typography.labelLarge) }
                }
                r[2]?.let { Text("Last time together: $it", style = MaterialTheme.typography.bodySmall) }
                if (r[3] != null || r[4] != null) Text("Caught " + listOfNotNull(r[3], r[4]).joinToString(" · "), style = MaterialTheme.typography.bodySmall)
                val acts = listOfNotNull(
                    r[5]?.let { "$it km walked" }, r[6]?.let { "$it treats" }, r[7]?.let { "$it play" }, r[8]?.let { "$it battles" },
                    r[9]?.let { "$it snapshots" }, r[10]?.let { "$it new places" }, r[11]?.let { "$it routes" },
                )
                if (acts.isNotEmpty()) Text(acts.joinToString(" · "), style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Hint(text: String) {
    Text(text, Modifier.padding(24.dp), style = MaterialTheme.typography.bodyMedium)
}
