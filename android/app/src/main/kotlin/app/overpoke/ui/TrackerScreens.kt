package app.overpoke.ui

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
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
    val species: String, val nickname: String?, val cp: Int, val iv: String?, val percent: Int?,
    val exact: Boolean, val level: Double?, val lucky: Boolean, val tags: String?,
    val options: Int, val minPct: Int?, val maxPct: Int?, val suggested: String?,
)

@Composable
fun CollectionScreen(modifier: Modifier) {
    val ctx = LocalContext.current
    val names = remember { Dex.all.associate { it.id to it.name } }
    val rows = remember {
        Db.get(ctx).readableDatabase.rawQuery(
            """SELECT p.species_id, p.nickname, p.cp, p.iv_atk, p.iv_def, p.iv_sta, p.iv_exact, p.level, p.lucky,
                      (SELECT group_concat(tag, ' · ') FROM pokemon_tag t WHERE t.pokemon_id = p.id),
                      p.iv_candidates, p.iv_min_pct, p.iv_max_pct, p.suggested_name
               FROM pokemon p WHERE p.gone_at IS NULL ORDER BY p.last_seen DESC""",
            null,
        ).use { c ->
            buildList {
                while (c.moveToNext()) {
                    val hasIv = !c.isNull(3)
                    add(
                        OwnedRow(
                            names[c.getString(0)] ?: if (c.getString(0) == "?") "species unknown" else c.getString(0),
                            c.getString(1), c.getInt(2),
                            if (hasIv) "${c.getInt(3)}/${c.getInt(4)}/${c.getInt(5)}" else null,
                            if (hasIv) ((c.getInt(3) + c.getInt(4) + c.getInt(5)) * 100 / 45) else null,
                            c.getInt(6) == 1, if (c.isNull(7)) null else c.getDouble(7), c.getInt(8) == 1, c.getString(9),
                            c.getInt(10), if (c.isNull(11)) null else Math.round(c.getDouble(11)).toInt(),
                            if (c.isNull(12)) null else Math.round(c.getDouble(12)).toInt(),
                            c.getString(13),
                        ),
                    )
                }
            }
        }
    }
    if (rows.isEmpty()) {
        Empty(modifier, "No Pokémon saved yet", "Start Capture and open Pokémon GO. Every Pokémon whose details you open is saved here automatically.")
        return
    }
    LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp)) {
        item { Text("${rows.size} Pokémon saved", Modifier.padding(vertical = 8.dp), style = MaterialTheme.typography.labelLarge) }
        items(rows) { r ->
            Row(Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
                Column(Modifier.weight(1f)) {
                    Text((r.nickname ?: r.species) + if (r.lucky) "  ✦lucky" else "", fontWeight = FontWeight.SemiBold)
                    Text(
                        r.species + (r.level?.takeIf { r.exact }?.let { " · L$it" } ?: "") + (r.tags?.let { " · $it" } ?: ""),
                        style = MaterialTheme.typography.bodySmall,
                    )
                    r.suggested?.takeIf { it != r.nickname }?.let { name ->
                        Text(
                            "Name: $name  (tap to copy)",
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
                    Text("CP ${r.cp}", fontWeight = FontWeight.SemiBold)
                    val ivText = when {
                        r.exact && r.iv != null -> "${r.iv}  ${r.percent}%"
                        r.minPct != null -> "${r.minPct}–${r.maxPct}% · ${r.options} options"
                        else -> "IVs: open its details"
                    }
                    ivText?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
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
            } else launcher.launch(MainActivity.captureIntent(activity))
        }, Modifier.fillMaxWidth()) { Text(if (Settings.canDrawOverlays(ctx)) "Start OverPoke" else "Allow overlay first") }
        OutlinedButton(onClick = { MainActivity.stopCapture(activity) }, Modifier.fillMaxWidth()) { Text("Stop") }

        Section("Activity") {
            val log = remember { app.overpoke.capture.ActivityLog.recent(30) }
            if (log.isEmpty()) Text("Nothing read yet in this session.", style = MaterialTheme.typography.bodySmall)
            log.forEach { Text(it, style = MaterialTheme.typography.bodySmall) }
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
                Text("Keep shiny / lucky / shadow / event as CC (collection)", Modifier.weight(1f))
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
