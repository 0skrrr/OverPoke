package app.overpoke.ui

import android.content.Context
import android.content.ContentValues
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Card
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.TextButton
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import kotlinx.coroutines.launch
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

private data class Member(
    val cp: Int, val card: String?, val nickname: String?, val id: Long?, val species: String?, val gone: Boolean,
    val greatRank: Int?, val ultraRank: Int?, val ivPct: Int?,
)
private data class Party(
    val name: String, val league: String?, val lastSeen: Long, val members: List<Member>,
    val custom: Boolean, val note: String?, val pinned: Boolean,
)

/**
 * Battle parties as saved in the game (read from Battle → Party) plus the user's own ones made
 * here, checked against storage, and suggested teams from the user's own Pokémon. Planning
 * before a battle only: nothing here is used while a battle runs.
 */
@Composable
fun PartiesScreen(modifier: Modifier) {
    val ctx = LocalContext.current
    // Bumped after every change, so the lists reload from the database.
    var version by remember { mutableStateOf(0) }
    val parties = remember(version) { loadParties(ctx) }
    val (owned, rows) = remember(version) { ownedJson(ctx) }
    var filter by rememberSaveable { mutableStateOf<String?>(null) }
    var editing by remember { mutableStateOf<Party?>(null) }
    var creating by remember { mutableStateOf<Triple<String, String?, List<Long>>?>(null) }
    var deleting by remember { mutableStateOf<Party?>(null) }
    var clearing by remember { mutableStateOf(false) }
    var matchupPick by rememberSaveable { mutableStateOf<String?>(null) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val shown = parties.filter { p ->
        when (filter) { null -> true; "other" -> p.league !in setOf("great", "ultra", "master"); else -> p.league == filter }
    }
    LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp), state = list, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item(key = "head") {
            Row(Modifier.padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Battle parties", Modifier.weight(1f), style = MaterialTheme.typography.headlineSmall)
                OutlinedButton(onClick = { creating = Triple("", filter?.takeIf { it != "other" } ?: "great", emptyList()) }) { Text("+ New party") }
            }
            Text(
                "Your parties as saved in the game (open Battle → Party to update them), your own parties made here, and teams OverPoke suggests from your own Pokémon.",
                style = MaterialTheme.typography.bodySmall,
            )
            if (parties.isNotEmpty()) FlowRow(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val counts = parties.groupingBy { p -> p.league?.takeIf { it in setOf("great", "ultra", "master") } ?: "other" }.eachCount()
                FilterChip(filter == null, { filter = null }, { Text("All ${parties.size}") })
                for ((k, t) in listOf("great" to "Great", "ultra" to "Ultra", "master" to "Master", "other" to "Other")) {
                    counts[k]?.let { n -> FilterChip(filter == k, { filter = if (filter == k) null else k }, { Text("$t $n") }) }
                }
            }
        }
        if (parties.isEmpty()) item(key = "empty") {
            Section("No parties yet") {
                Text("Open Battle → Party in Pokémon GO and scroll through your parties once, or make one here with “+ New party”.", style = MaterialTheme.typography.bodySmall)
            }
        } else if (shown.isEmpty()) item(key = "none") {
            Text("No parties in this league.", style = MaterialTheme.typography.bodySmall)
        }
        for (p in shown) item(key = "p" + p.name) {
            PartyCard(
                ctx, p, rows,
                onChanged = { version++ },
                onEdit = { editing = p },
                onDelete = { deleting = p },
                onDuplicate = { creating = Triple(p.name + " (copy)", p.league, p.members.mapNotNull { it.id }) },
                onMatchups = {
                    matchupPick = p.name
                    // Header, then one item per shown party, then the matchup planner.
                    scope.launch { list.animateScrollToItem(1 + shown.size) }
                },
            )
        }
        item(key = "matchups") { MatchupPlanner(ctx, parties, owned, matchupPick) { matchupPick = it } }
        for ((league, title) in LEAGUES.take(3)) item(key = "s$league") {
            Suggestion(ctx, league, title, owned, rows) { name, ids -> creating = Triple(name, league, ids) }
        }
        if (parties.isNotEmpty()) item(key = "clear") {
            TextButton(onClick = { clearing = true }, Modifier.fillMaxWidth().padding(bottom = 16.dp)) {
                Text("Remove all parties…", color = MaterialTheme.colorScheme.error)
            }
        }
    }
    editing?.let { p ->
        PartyEditor(ctx, p.name, p.league, p.members.mapNotNull { it.id }, p.custom, existing = parties.map { it.name } - p.name, isNew = false, onDismiss = { editing = null }) { name, league, ids ->
            savePartyEdit(ctx, p, name, league, ids)
            editing = null
            version++
        }
    }
    creating?.let { (name, league, ids) ->
        PartyEditor(ctx, name, league, ids, custom = true, existing = parties.map { it.name }, isNew = true, onDismiss = { creating = null }) { n, l, picked ->
            createParty(ctx, n, l, picked)
            creating = null
            version++
        }
    }
    deleting?.let { p ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text("Remove “${p.name}”?") },
            text = {
                Text(
                    if (p.custom) "This party was made in OverPoke. Your Pokémon stay as they are."
                    else "Only OverPoke's copy is removed: the party stays in the game, and comes back here if you open it in Battle → Party again.",
                )
            },
            confirmButton = { TextButton(onClick = { deleteParty(ctx, p.name); deleting = null; version++ }) { Text("Remove") } },
            dismissButton = { TextButton(onClick = { deleting = null }) { Text("Cancel") } },
        )
    }
    if (clearing) AlertDialog(
        onDismissRequest = { clearing = false },
        title = { Text("Remove all ${parties.size} parties?") },
        text = { Text("Parties read from the game come back when you open Battle → Party again. Parties made here are gone for good.") },
        confirmButton = { TextButton(onClick = { parties.forEach { deleteParty(ctx, it.name) }; clearing = false; version++ }) { Text("Remove all") } },
        dismissButton = { TextButton(onClick = { clearing = false }) { Text("Cancel") } },
    )
}

@Composable
private fun PartyCard(
    ctx: Context, p: Party, rows: Map<Long, Row6>,
    onChanged: () -> Unit, onEdit: () -> Unit, onDelete: () -> Unit, onDuplicate: () -> Unit, onMatchups: () -> Unit,
) {
    val title = LEAGUES.firstOrNull { it.first == p.league }?.second ?: "League unknown"
    var menu by remember { mutableStateOf(false) }
    var noteOpen by remember { mutableStateOf(false) }
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text((if (p.pinned) "★ " else "") + p.name, style = MaterialTheme.typography.titleMedium)
                    Text(
                        "$title · ${if (p.custom) "made in OverPoke" else "from the game"} · CP ${p.members.sumOf { it.cp }} total",
                        style = MaterialTheme.typography.labelSmall,
                    )
                }
                Box {
                    TextButton(onClick = { menu = true }) { Text("⋮", style = MaterialTheme.typography.titleLarge) }
                    DropdownMenu(menu, { menu = false }) {
                        DropdownMenuItem({ Text(if (p.pinned) "Unpin" else "Pin to top") }, { menu = false; setPinned(ctx, p.name, !p.pinned); onChanged() })
                        DropdownMenuItem({ Text(if (p.custom) "Edit party" else "Change league") }, { menu = false; onEdit() })
                        DropdownMenuItem({ Text(if (p.note.isNullOrBlank()) "Add a note" else "Edit note") }, { menu = false; noteOpen = true })
                        DropdownMenuItem({ Text("Duplicate as my own party") }, { menu = false; onDuplicate() })
                        DropdownMenuItem({ Text("Remove", color = MaterialTheme.colorScheme.error) }, { menu = false; onDelete() })
                    }
                }
            }
            p.note?.takeIf { it.isNotBlank() }?.let { Text("📝 $it", style = MaterialTheme.typography.bodySmall) }
            val cap = CAPS[p.league]
            for (m in p.members) {
                val sp = m.species?.let { s -> Dex.all.firstOrNull { d -> d.id == s } }
                val rank = when (p.league) { "great" -> m.greatRank; "ultra" -> m.ultraRank; else -> null }
                Row(Modifier.padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("${sp?.name ?: "?"}  CP ${m.cp}", fontWeight = FontWeight.SemiBold)
                        val sub = listOfNotNull(m.nickname ?: m.card, m.ivPct?.let { "IV $it%" }).joinToString(" · ")
                        if (sub.isNotEmpty()) Text(sub, style = MaterialTheme.typography.bodySmall)
                    }
                    sp?.let { Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { it.types.forEach { t -> TypePill(t) } } }
                    rank?.let { Text("  #$it", style = MaterialTheme.typography.bodySmall) }
                }
                val warn = when {
                    m.id == null -> "Not identified yet: open this Pokémon once."
                    m.gone -> "⚠ Not in your storage any more."
                    cap != null && m.cp > cap -> "⚠ Above the $cap CP cap."
                    cap != null && m.cp < cap * 0.9 -> "Can be powered up (CP ${m.cp} of $cap)."
                    else -> null
                }
                warn?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = if (it.startsWith("⚠")) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant) }
            }
            if (p.members.size < 3) Text("Only ${p.members.size} of 3 Pokémon.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            sharedWeaknesses(p.members.mapNotNull { m -> m.species?.let { s -> Dex.all.firstOrNull { it.id == s }?.types } })?.let {
                Text(it, style = MaterialTheme.typography.bodySmall)
            }
            Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val known = p.members.filter { it.id != null && it.species != null }
                if (known.isNotEmpty()) OutlinedButton(onClick = {
                    copySearch(ctx, JSONArray(known.map { m -> JSONObject().put("id", m.id).put("cp", m.cp).put("speciesName", Dex.all.firstOrNull { it.id == m.species }?.name ?: m.species) }), rows)
                }) { Text("Copy search") }
                if (known.isNotEmpty()) OutlinedButton(onClick = onMatchups) { Text("Matchups") }
            }
            Text(
                (if (p.custom) "Made " else "Last seen ") + java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.SHORT, java.text.DateFormat.SHORT).format(java.util.Date(p.lastSeen)),
                style = MaterialTheme.typography.labelSmall,
            )
        }
    }
    if (noteOpen) {
        var text by remember { mutableStateOf(p.note.orEmpty()) }
        AlertDialog(
            onDismissRequest = { noteOpen = false },
            title = { Text("Note for ${p.name}") },
            text = { OutlinedTextField(text, { text = it.take(300) }, Modifier.fillMaxWidth(), placeholder = { Text("e.g. lead Medicham, safe swap Registeel") }) },
            confirmButton = { TextButton(onClick = { setNote(ctx, p.name, text.trim()); noteOpen = false; onChanged() }) { Text("Save") } },
            dismissButton = { TextButton(onClick = { noteOpen = false }) { Text("Cancel") } },
        )
    }
}

/** Attack types that hit at least two of the party super-effectively ("Weak together: Fire ×2"). */
private fun sharedWeaknesses(types: List<List<String>>): String? {
    if (types.size < 2) return null
    val c = typeChartJson ?: return null
    val names = c.getJSONArray("types").strings()
    val chart = c.getJSONArray("chart")
    val weak = names.mapIndexedNotNull { a, atk ->
        val row = chart.getJSONArray(a)
        val n = types.count { ts -> ts.fold(1.0) { m, t -> names.indexOf(t).takeIf { it >= 0 }?.let { m * row.getDouble(it) } ?: m } > 1.01 }
        if (n >= 2) atk to n else null
    }.sortedByDescending { it.second }
    if (weak.isEmpty()) return "No type hits two of these super-effectively."
    return "Weak together: " + weak.joinToString(", ") { (t, n) -> "${t.replaceFirstChar { it.uppercase() }} ×$n" }
}

private val typeChartJson: JSONObject? by lazy { NativeCore.typeChart().takeIf { it != "null" }?.let(::JSONObject) }

/**
 * Make or edit a party: a name, a league and 3 of my Pokémon. Parties read from the game can only
 * be renamed and given a league here (their Pokémon come from the game).
 */
@Composable
private fun PartyEditor(
    ctx: Context, name0: String, league0: String?, ids0: List<Long>, custom: Boolean, existing: List<String>, isNew: Boolean,
    onDismiss: () -> Unit, onSave: (String, String?, List<Long>) -> Unit,
) {
    var name by remember { mutableStateOf(name0) }
    var league by remember { mutableStateOf(league0) }
    var picked by remember { mutableStateOf(ids0) }
    var q by remember { mutableStateOf("") }
    val storage = remember { storageRows(ctx) }
    val byId = remember(storage) { storage.associateBy { it.id } }
    val cap = CAPS[league]
    val nameTaken = name.trim() in existing
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (isNew) "New party" else if (custom) "Edit party" else "Change league") },
        text = {
            Column(Modifier.heightIn(max = 520.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(
                    name, { name = it.take(40) }, Modifier.fillMaxWidth(), label = { Text("Name") }, singleLine = true, enabled = custom,
                    isError = nameTaken, supportingText = { if (nameTaken) Text("Another party has this name.") },
                )
                Text("League", style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for ((k, t) in LEAGUES) FilterChip(league == k, { league = k }, { Text(t) })
                }
                if (custom) {
                    Text("Pokémon (${picked.size}/3)", style = MaterialTheme.typography.labelLarge)
                    for (id in picked) {
                        val r = byId[id]
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text("${r?.speciesName ?: "?"}  CP ${r?.cp ?: "?"}", fontWeight = FontWeight.SemiBold)
                                val over = r != null && cap != null && r.cp > cap
                                Text(listOfNotNull(r?.nickname, r?.ivPct?.let { "IV $it%" }, if (over) "above the $cap cap" else null).joinToString(" · "), style = MaterialTheme.typography.bodySmall,
                                    color = if (over) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            val i = picked.indexOf(id)
                            if (i > 0) TextButton(onClick = { picked = picked.toMutableList().apply { add(i - 1, removeAt(i)) } }) { Text("↑") }
                            TextButton(onClick = { picked = picked - id }) { Text("✕") }
                        }
                    }
                    if (picked.size < 3) {
                        OutlinedTextField(q, { q = it }, Modifier.fillMaxWidth(), placeholder = { Text("Add: species or nickname") }, singleLine = true)
                        val nq = app.overpoke.data.Fuzzy.norm(q)
                        val hits = storage.asSequence()
                            .filter { it.id !in picked && (cap == null || it.cp <= cap) }
                            .filter { nq.isEmpty() || app.overpoke.data.Fuzzy.norm(it.speciesName).contains(nq) || it.nickname?.let { n -> app.overpoke.data.Fuzzy.norm(n).contains(nq) } == true }
                            .take(8).toList()
                        for (r in hits) Row(
                            Modifier.fillMaxWidth().clickable { picked = picked + r.id; q = "" }.padding(vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(Modifier.weight(1f)) {
                                Text("${r.speciesName}  CP ${r.cp}")
                                Text(listOfNotNull(r.nickname, r.ivPct?.let { "IV $it%" }).joinToString(" · "), style = MaterialTheme.typography.bodySmall)
                            }
                            Text("+", style = MaterialTheme.typography.titleMedium)
                        }
                        if (hits.isEmpty()) Text(if (cap != null) "No match under CP $cap." else "No match.", style = MaterialTheme.typography.bodySmall)
                    }
                } else {
                    Text("Its Pokémon come from the game: change them there and open Battle → Party again.", style = MaterialTheme.typography.bodySmall)
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = { onSave(name.trim(), league, picked) },
                enabled = name.isNotBlank() && !nameTaken && (!custom || picked.isNotEmpty()),
            ) { Text("Save") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

private data class StorageRow(val id: Long, val speciesName: String, val cp: Int, val nickname: String?, val ivPct: Int?)

/** Pokémon in storage for the party editor, strongest first. */
private fun storageRows(ctx: Context): List<StorageRow> {
    val names = Dex.all.associate { it.id to it.name }
    return Db.get(ctx).readableDatabase.rawQuery(
        """SELECT id, species_id, cp, nickname, CASE WHEN iv_exact = 1 AND iv_atk IS NOT NULL THEN (iv_atk + iv_def + iv_sta) * 100 / 45 END
           FROM pokemon WHERE gone_at IS NULL AND species_id != '?' AND cp > 0 ORDER BY cp DESC""",
        null,
    ).use { c ->
        buildList {
            while (c.moveToNext()) add(StorageRow(c.getLong(0), names[c.getString(1)] ?: c.getString(1), c.getInt(2), c.getString(3), if (c.isNull(4)) null else c.getInt(4)))
        }
    }
}

private fun createParty(ctx: Context, name: String, league: String?, ids: List<Long>) {
    val db = Db.get(ctx).writableDatabase
    val now = System.currentTimeMillis()
    db.beginTransaction()
    try {
        db.insert("battle_party", null, ContentValues().apply {
            put("name", name); put("league", league); put("first_seen", now); put("last_seen", now); put("custom", 1)
        })
        writeMembers(db, name, ids)
        db.setTransactionSuccessful()
    } finally {
        db.endTransaction()
    }
}

private fun writeMembers(db: android.database.sqlite.SQLiteDatabase, party: String, ids: List<Long>) {
    db.delete("battle_party_member", "party = ?", arrayOf(party))
    ids.take(3).forEachIndexed { slot, id ->
        val (cp, nick) = db.rawQuery("SELECT cp, nickname FROM pokemon WHERE id = ?", arrayOf(id.toString()))
            .use { c -> if (c.moveToFirst()) c.getInt(0) to c.getString(1) else return@forEachIndexed }
        db.insert("battle_party_member", null, ContentValues().apply {
            put("party", party); put("slot", slot); put("cp", cp); put("card_name", nick); put("pokemon_id", id)
        })
    }
}

private fun savePartyEdit(ctx: Context, p: Party, name: String, league: String?, ids: List<Long>) {
    val db = Db.get(ctx).writableDatabase
    db.beginTransaction()
    try {
        db.update("battle_party", ContentValues().apply { put("name", name); put("league", league) }, "name = ?", arrayOf(p.name))
        db.update("battle_party_member", ContentValues().apply { put("party", name) }, "party = ?", arrayOf(p.name))
        if (p.custom) writeMembers(db, name, ids)
        db.setTransactionSuccessful()
    } finally {
        db.endTransaction()
    }
}

private fun deleteParty(ctx: Context, name: String) {
    val db = Db.get(ctx).writableDatabase
    db.delete("battle_party_member", "party = ?", arrayOf(name))
    db.delete("battle_party", "name = ?", arrayOf(name))
}

private fun setPinned(ctx: Context, name: String, pinned: Boolean) {
    Db.get(ctx).writableDatabase.update("battle_party", ContentValues().apply { put("pinned", if (pinned) 1 else 0) }, "name = ?", arrayOf(name))
}

private fun setNote(ctx: Context, name: String, note: String) {
    Db.get(ctx).writableDatabase.update("battle_party", ContentValues().apply { if (note.isEmpty()) putNull("note") else put("note", note) }, "name = ?", arrayOf(name))
}

@Composable
private fun Suggestion(ctx: Context, league: String, title: String, owned: String, rows: Map<Long, Row6>, onSave: (String, List<Long>) -> Unit) = Section("Suggested $title teams") {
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
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { copySearch(ctx, picks, rows) }, Modifier.weight(1f)) { Text("Copy search") }
            OutlinedButton(onClick = {
                onSave("$title ${n + 1}", (0 until picks.length()).map { picks.getJSONObject(it).getLong("id") })
            }, Modifier.weight(1f)) { Text("Save as party") }
        }
    }
    if (teams.size == count) {
        OutlinedButton(onClick = { count++ }, Modifier.fillMaxWidth()) { Text("+ Add another team") }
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
private fun MatchupPlanner(ctx: Context, parties: List<Party>, owned: String, selected: String?, onSelect: (String) -> Unit) = Section("Matchups: who battles who") {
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
    val pick = options.indexOfFirst { it.first == selected }.coerceAtLeast(0)
    var shields by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf(1) }
    var enemies by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf(listOf<String>()) }
    var q by androidx.compose.runtime.saveable.rememberSaveable { androidx.compose.runtime.mutableStateOf("") }
    val (team, league, ids) = options[pick.coerceIn(0, options.lastIndex)]
    Text("My team", style = MaterialTheme.typography.labelLarge)
    androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEachIndexed { i, o -> FilterChip(pick == i, { onSelect(o.first) }, { Text(o.first) }) }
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
        """SELECT m.party, m.cp, m.card_name, m.pokemon_id, p.species_id, p.gone_at IS NOT NULL, p.great_rank, p.ultra_rank, p.nickname,
                  CASE WHEN p.iv_exact = 1 AND p.iv_atk IS NOT NULL THEN (p.iv_atk + p.iv_def + p.iv_sta) * 100 / 45 END
           FROM battle_party_member m LEFT JOIN pokemon p ON p.id = m.pokemon_id ORDER BY m.party, m.slot""",
        null,
    ).use { c ->
        while (c.moveToNext()) members.getOrPut(c.getString(0)) { mutableListOf() } += Member(
            c.getInt(1), c.getString(2), c.getString(8), if (c.isNull(3)) null else c.getLong(3), c.getString(4), c.getInt(5) == 1,
            if (c.isNull(6)) null else c.getInt(6), if (c.isNull(7)) null else c.getInt(7), if (c.isNull(9)) null else c.getInt(9),
        )
    }
    return db.rawQuery("SELECT name, league, last_seen, custom, note, pinned FROM battle_party", null).use { c ->
        buildList {
            while (c.moveToNext()) add(Party(c.getString(0), c.getString(1), c.getLong(2), members[c.getString(0)].orEmpty(), c.getInt(3) == 1, c.getString(4), c.getInt(5) == 1))
        }
    }.sortedWith(compareBy({ !it.pinned }, { LEAGUES.indexOfFirst { l -> l.first == it.league }.let { i -> if (i < 0) 99 else i } }, { it.name }))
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
