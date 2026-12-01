package app.overpoke.ui

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.overpoke.MainActivity
import app.overpoke.capture.CaptureService
import app.overpoke.capture.Prefs
import app.overpoke.capture.UnknownFrames
import app.overpoke.capture.AuditFrames
import androidx.compose.material3.Switch
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import app.overpoke.core.NativeCore
import app.overpoke.data.Db

private data class OwnedRow(
    val species: String, val speciesId: String, val dex: Int, val nickname: String?, val cp: Int,
    val ivA: Int?, val ivD: Int?, val ivS: Int?, val exact: Boolean, val level: Double?,
    val lucky: Boolean, val shadow: Boolean, val tags: String?, val options: Int, val minPct: Int?, val maxPct: Int?,
    val suggested: String?, val purpose: String?, val lastSeen: Long, val favorite: Boolean, val inGym: Boolean,
) {
    val pct: Int? get() = if (ivA != null && exact) ((ivA + ivD!! + ivS!!) * 100 + 22) / 45 else maxPct
    val tagList: List<String> get() = tags?.split(" · ").orEmpty()
    val named: Boolean get() = suggested != null && nickname != null &&
        app.overpoke.data.Fuzzy.nameKey(nickname) == app.overpoke.data.Fuzzy.nameKey(suggested)
}

private enum class SortBy(val label: String) { Recent("Recent"), Iv("IV %"), Cp("CP"), Name("Name"), Dex("Dex #"), Purpose("Purpose") }

private val PURPOSES = listOf("P" to "PP", "R" to "RR", "H" to "HH", "C" to "CC", "X" to "XX", "Q" to "QQ", "T" to "TT", "B" to "BB")

@Composable
fun CollectionScreen(modifier: Modifier) {
    val ctx = LocalContext.current
    val dex = remember { Dex.all.associateBy { it.id } }
    val all = remember {
        Db.get(ctx).readableDatabase.rawQuery(
            """SELECT p.species_id, p.nickname, p.cp, p.iv_atk, p.iv_def, p.iv_sta, p.iv_exact, p.level, p.lucky, p.shadow,
                      (SELECT group_concat(tag, ' · ') FROM pokemon_tag t WHERE t.pokemon_id = p.id),
                      p.iv_candidates, p.iv_min_pct, p.iv_max_pct, p.suggested_name, p.purpose, p.last_seen, p.favorite, p.in_gym_since IS NOT NULL
               FROM pokemon p WHERE p.gone_at IS NULL""",
            null,
        ).use { c ->
            buildList {
                while (c.moveToNext()) {
                    val id = c.getString(0)
                    val row = dex[id]
                    add(
                        OwnedRow(
                            row?.name ?: if (id == "?") "species unknown" else id, id, row?.dex ?: 9999,
                            c.getString(1), c.getInt(2),
                            if (c.isNull(3)) null else c.getInt(3), if (c.isNull(4)) null else c.getInt(4), if (c.isNull(5)) null else c.getInt(5),
                            c.getInt(6) == 1, if (c.isNull(7)) null else c.getDouble(7), c.getInt(8) == 1, c.getInt(9) == 1,
                            c.getString(10), c.getInt(11),
                            if (c.isNull(12)) null else Math.round(c.getDouble(12)).toInt(),
                            if (c.isNull(13)) null else Math.round(c.getDouble(13)).toInt(),
                            c.getString(14), c.getString(15), c.getLong(16), c.getInt(17) == 1, c.getInt(18) == 1,
                        ),
                    )
                }
            }
        }
    }
    if (all.isEmpty()) {
        Empty(modifier, "No Pokémon saved yet", "Start Capture and open Pokémon GO. Scroll your storage and open Pokémon: everything is saved here automatically.")
        return
    }
    var q by rememberSaveable { mutableStateOf("") }
    var sort by rememberSaveable { mutableStateOf(SortBy.Recent) }
    var desc by rememberSaveable { mutableStateOf(true) }
    var purposes by rememberSaveable { mutableStateOf(setOf<String>()) }
    var onlyExact by rememberSaveable { mutableStateOf(false) }
    var toRename by rememberSaveable { mutableStateOf(false) }
    var onlyLucky by rememberSaveable { mutableStateOf(false) }
    var onlyFav by rememberSaveable { mutableStateOf(false) }
    var onlyGym by rememberSaveable { mutableStateOf(false) }
    var onlyShadow by rememberSaveable { mutableStateOf(false) }
    var unknownSp by rememberSaveable { mutableStateOf(false) }
    var tagSel by rememberSaveable { mutableStateOf<String?>(null) }
    // Tags in the game's own order (as last seen on a tag list), then any others A–Z.
    val allTags = remember {
        val order = Db.get(ctx).readableDatabase.rawQuery("SELECT tag FROM tag_list WHERE pos IS NOT NULL ORDER BY pos", null)
            .use { c -> buildList { while (c.moveToNext()) add(c.getString(0)) } }
        val used = all.flatMap { it.tagList }.toSet()
        order.filter { it in used } + (used - order.toSet()).sorted()
    }

    val rows = remember(q, sort, desc, purposes, onlyExact, toRename, onlyLucky, onlyShadow, unknownSp, tagSel, onlyFav, onlyGym) {
        val t = q.trim().lowercase()
        all.asSequence()
            .filter { r ->
                t.isEmpty() || listOfNotNull(r.species, r.nickname, r.suggested, r.tags, "cp${r.cp}").any { it.lowercase().contains(t) }
            }
            .filter { purposes.isEmpty() || it.purpose in purposes }
            .filter { !onlyExact || it.exact }
            .filter { !toRename || (it.suggested != null && !it.named) }
            .filter { !onlyLucky || it.lucky }
            .filter { !onlyFav || it.favorite }
            .filter { !onlyGym || it.inGym }
            .filter { !onlyShadow || it.shadow }
            .filter { !unknownSp || it.speciesId == "?" }
            .filter { tagSel == null || tagSel in it.tagList }
            .sortedWith(
                when (sort) {
                    SortBy.Recent -> compareBy { it.lastSeen }
                    SortBy.Iv -> compareBy<OwnedRow> { it.pct ?: -1 }.thenBy { it.cp }
                    SortBy.Cp -> compareBy { it.cp }
                    SortBy.Name -> compareBy { (it.nickname ?: it.species).lowercase() }
                    SortBy.Dex -> compareBy<OwnedRow> { it.dex }.thenBy { it.cp }
                    SortBy.Purpose -> compareBy<OwnedRow> { it.purpose ?: "z" }.thenBy { -(it.pct ?: -1) }
                },
            )
            .toList()
            .let { if (desc) it.reversed() else it }
    }

    LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp)) {
        item {
            androidx.compose.material3.OutlinedTextField(
                q, { q = it }, Modifier.fillMaxWidth().padding(top = 8.dp),
                placeholder = { Text("Search name, nickname, tag, cp123") }, singleLine = true,
            )
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SortBy.entries.forEach { s ->
                    androidx.compose.material3.FilterChip(sort == s, {
                        if (sort == s) desc = !desc else { sort = s; desc = s != SortBy.Name && s != SortBy.Dex && s != SortBy.Purpose }
                    }, { Text(s.label + if (sort == s) (if (desc) " ↓" else " ↑") else "") })
                }
            }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PURPOSES.forEach { (letter, label) ->
                    androidx.compose.material3.FilterChip(letter in purposes, {
                        purposes = if (letter in purposes) purposes - letter else purposes + letter
                    }, { Text(label) })
                }
            }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                androidx.compose.material3.FilterChip(onlyFav, { onlyFav = !onlyFav }, { Text("★ Favourite") })
                androidx.compose.material3.FilterChip(onlyGym, { onlyGym = !onlyGym }, { Text("🛡 In a gym") })
                androidx.compose.material3.FilterChip(onlyExact, { onlyExact = !onlyExact }, { Text("Exact IVs") })
                androidx.compose.material3.FilterChip(toRename, { toRename = !toRename }, { Text("Needs new name") })
                androidx.compose.material3.FilterChip(onlyLucky, { onlyLucky = !onlyLucky }, { Text("Lucky") })
                androidx.compose.material3.FilterChip(onlyShadow, { onlyShadow = !onlyShadow }, { Text("Shadow") })
                androidx.compose.material3.FilterChip(unknownSp, { unknownSp = !unknownSp }, { Text("Species unknown") })
            }
            if (allTags.isNotEmpty()) {
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    allTags.forEach { t ->
                        androidx.compose.material3.FilterChip(tagSel == t, { tagSel = if (tagSel == t) null else t }, { Text("#$t") })
                    }
                }
            }
            Text("${rows.size} of ${all.size} Pokémon", Modifier.padding(vertical = 6.dp), style = MaterialTheme.typography.labelLarge)
        }
        items(rows) { r ->
            Row(Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
                Column(Modifier.weight(1f)) {
                    Text((if (r.favorite) "★ " else "") + (r.nickname ?: r.species) + (if (r.lucky) "  ✦lucky" else "") + if (r.inGym) "  🛡" else "", fontWeight = FontWeight.SemiBold)
                    Text(
                        r.species + (r.level?.takeIf { r.exact }?.let { " · L$it" } ?: "") + (r.tags?.let { " · $it" } ?: ""),
                        style = MaterialTheme.typography.bodySmall,
                    )
                    r.suggested?.takeIf { !r.named }?.let { name ->
                        Text(
                            if (r.inGym) "Name: $name  (rename when it's back from the gym)" else "Name: $name  (tap to copy)",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.clickable {
                                ctx.getSystemService(android.content.ClipboardManager::class.java)
                                    .setPrimaryClip(android.content.ClipData.newPlainText("OverPoke nickname", name))
                                android.widget.Toast.makeText(ctx, "Copied $name", android.widget.Toast.LENGTH_SHORT).show()
                            },
                        )
                    }
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(if (r.cp > 0) "CP ${r.cp}" else "CP ?", fontWeight = FontWeight.SemiBold)
                    val ivText = when {
                        r.exact && r.ivA != null -> "${r.ivA}/${r.ivD}/${r.ivS}  ${r.pct}%"
                        r.minPct != null -> "${r.minPct}–${r.maxPct}% · ${r.options} options"
                        else -> "IVs: open its details"
                    }
                    Text(ivText, style = MaterialTheme.typography.bodySmall)
                }
            }
            HorizontalDivider()
        }
    }
}

@Composable
fun CaptureScreen(modifier: Modifier) {
    val ctx = LocalContext.current
    val activity = ctx as ComponentActivity
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val data = r.data
        if (r.resultCode == Activity.RESULT_OK && data != null) {
            CaptureService.start(ctx, r.resultCode, data)
            activity.moveTaskToBack(true)
        }
    }
    Column(modifier.fillMaxSize().padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Screen reading", style = MaterialTheme.typography.headlineSmall)
        Text("When Android asks what to share, choose “A single app” → Pokémon GO. OverPoke then only ever sees the game.")
        Button(onClick = {
            if (!Settings.canDrawOverlays(ctx)) {
                ctx.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${ctx.packageName}")))
            } else {
                // A capture that's still running would record Android's "share" picker: stop it first.
                MainActivity.stopCapture(activity)
                launcher.launch(MainActivity.captureIntent(activity))
            }
        }, Modifier.fillMaxWidth()) { Text(if (Settings.canDrawOverlays(ctx)) "Start OverPoke" else "Allow overlay first") }
        OutlinedButton(onClick = { MainActivity.stopCapture(activity) }, Modifier.fillMaxWidth()) { Text("Stop") }
        androidx.compose.material3.TextButton(onClick = {
            Thread {
                val msg = runCatching { app.overpoke.data.Db.get(ctx).exportCopy(ctx) }
                    .fold({ "Saved a copy: Android/data/app.overpoke/files/export/overpoke.db" }, { "Export failed: ${it.message}" })
                activity.runOnUiThread { android.widget.Toast.makeText(ctx, msg, android.widget.Toast.LENGTH_LONG).show() }
            }.start()
        }, Modifier.fillMaxWidth()) { Text("Export a copy of the database") }

        Section("Activity") {
            val log = remember { app.overpoke.capture.ActivityLog.recent(30) }
            if (log.isEmpty()) Text("Nothing read yet in this session.", style = MaterialTheme.typography.bodySmall)
            log.forEach { Text(it, style = MaterialTheme.typography.bodySmall) }
        }

        Section("Battles") {
            var live by remember { mutableStateOf(Prefs.battleOverlay(ctx)) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Live matchups in the bubble during battles: your 3 ranked against the current opponent", Modifier.weight(1f))
                Switch(live, { live = it; Prefs.setBattleOverlay(ctx, it) })
            }
            Text(
                "Live battle help isn't named in Pokémon GO's rules, but it is the riskiest kind of help OverPoke gives. Turn it off to keep to planning before battles only.",
                style = MaterialTheme.typography.bodySmall,
            )
        }

        Section("Nicknames") {
            var copy by remember { mutableStateOf(Prefs.copyNames(ctx)) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Copy a nickname OverPoke can read when a Pokémon's IVs are exact", Modifier.weight(1f))
                Switch(copy, { copy = it; Prefs.setCopyNames(ctx, it) })
            }
            HorizontalDivider(Modifier.padding(vertical = 6.dp))
            Text("Automatic purpose", fontWeight = FontWeight.SemiBold)
            var xx by remember { mutableStateOf(Prefs.xxBelow(ctx).toString()) }
            var raid by remember { mutableStateOf(Prefs.raidMin(ctx).toString()) }
            var pvp by remember { mutableStateOf(Prefs.pvpLimit(ctx).toString()) }
            var keep by remember { mutableStateOf(Prefs.keepSpecial(ctx)) }
            var applied by remember { mutableStateOf<String?>(null) }
            fun save() = Prefs.setRules(ctx, xx.toIntOrNull() ?: 90, raid.toIntOrNull() ?: 91, pvp.toIntOrNull() ?: 50, keep)
            RuleField("XX (trade/transfer away) when IV is below", xx, "%") { xx = it; save() }
            RuleField("RR (raid) when IV is at least", raid, "%") { raid = it; save() }
            RuleField("PP (PvP) when Great/Ultra rank is at most", pvp, "") { pvp = it; save() }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Keep shiny / lucky / event (and shadows 80%+) as CC (collection)", Modifier.weight(1f))
                Switch(keep, { keep = it; save() })
            }
            OutlinedButton(onClick = {
                save()
                val n = app.overpoke.data.PokemonStore.reapplyRules(ctx)
                applied = if (n == 0) "No saved names changed." else "$n saved names changed: open those Pokémon to copy their new name."
            }) { Text("Apply to Pokémon already named") }
            applied?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
            Text(
                "Order: hundo → PvP rank → raid IV → special (if kept) → below the XX limit → otherwise QQ (undecided).",
                style = MaterialTheme.typography.bodySmall,
            )
            HorizontalDivider(Modifier.padding(vertical = 6.dp))
            Text(
                "Paste it as the nickname in the game. Example: RRCWQFDET93L = Raid (search \"RR\" in the game finds all raid keepers), ID CWQ, IVs 15/13/14 (hex F=15 … A=10), check letter T, 93%, Lucky. Search PP PvP · RR raid · HH hundo · CC collection · XX transfer · QQ undecided.",
                style = MaterialTheme.typography.bodySmall,
            )
        }

        Section("Learning mode") {
            var on by remember { mutableStateOf(Prefs.saveUnknown(ctx)) }
            var n by remember { mutableStateOf(UnknownFrames.count(ctx)) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Save screens OverPoke doesn't recognise yet", Modifier.weight(1f))
                Switch(on, { on = it; Prefs.setSaveUnknown(ctx, it) })
            }
            Text("$n saved on this phone (used only to teach OverPoke new screens).", style = MaterialTheme.typography.bodySmall)
            OutlinedButton(onClick = { UnknownFrames.clear(ctx); n = 0 }) { Text("Clear saved screens") }

            HorizontalDivider(Modifier.padding(vertical = 8.dp))
            var audit by remember { mutableStateOf(Prefs.audit(ctx)) }
            var a by remember { mutableStateOf(AuditFrames.count(ctx)) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Audit mode: save a picture every 2 s, named with the screen OverPoke thinks it is", Modifier.weight(1f))
                Switch(audit, { audit = it; Prefs.setAudit(ctx, it) })
            }
            Text(
                "$a audit pictures (max ${AuditFrames.MAX_FILES}, oldest deleted first). Uses more battery: turn off when done.",
                style = MaterialTheme.typography.bodySmall,
            )
            OutlinedButton(onClick = { AuditFrames.clear(ctx); a = 0 }) { Text("Clear audit pictures") }
        }

        Section("Play-safe guarantees") {
            listOf(
                "Never taps, swipes or types in the game. You do every action.",
                "No internet permission: nothing can leave this phone.",
                "No accessibility service, no root, no location changes.",
                "Reads only the screen you choose to share, processed on the phone.",
            ).forEach { Text("✓ $it", style = MaterialTheme.typography.bodyMedium) }
        }
        Text("Game data: ${remember { NativeCore.dataSource() }}", style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun Empty(modifier: Modifier, title: String, body: String) {
    Column(modifier.fillMaxSize().padding(32.dp), verticalArrangement = Arrangement.Center) {
        Text(title, style = MaterialTheme.typography.titleLarge)
        Spacer(Modifier.padding(4.dp))
        Text(body, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun RuleField(label: String, value: String, suffix: String, on: (String) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        androidx.compose.material3.OutlinedTextField(
            value, { on(it.filter(Char::isDigit).take(4)) }, Modifier.padding(start = 8.dp).fillMaxWidth(0.3f),
            singleLine = true, suffix = { Text(suffix) },
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Number),
        )
    }
}
