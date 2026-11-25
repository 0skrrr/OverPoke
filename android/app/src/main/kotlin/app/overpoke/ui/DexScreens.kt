package app.overpoke.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.overpoke.core.NativeCore
import org.json.JSONArray
import org.json.JSONObject

/** One row of the species index (parsed once from the Rust core). */
data class SpeciesRow(
    val id: String, val name: String, val dex: Int, val types: List<String>,
    val atk: Int, val def: Int, val sta: Int, val tags: List<String>,
)

object Dex {
    val all: List<SpeciesRow> by lazy {
        val a = JSONArray(NativeCore.speciesIndex())
        List(a.length()) { i ->
            val r = a.getJSONArray(i)
            SpeciesRow(
                r.getString(0), r.getString(1), r.getInt(2), r.getJSONArray(3).strings(),
                r.getInt(4), r.getInt(5), r.getInt(6), r.getJSONArray(7).strings(),
            )
        }
    }

    fun search(q: String): List<SpeciesRow> {
        val t = q.trim().lowercase()
        if (t.isEmpty()) return all
        val num = t.toIntOrNull()
        return all.filter { num?.let { n -> it.dex == n } ?: (it.name.lowercase().contains(t) || it.types.any { ty -> ty == t }) }
    }
}

fun JSONArray.strings() = List(length()) { getString(it) }

val TYPE_COLORS = mapOf(
    "normal" to 0xFF9FA19F, "fighting" to 0xFFFF8000, "flying" to 0xFF81B9EF, "poison" to 0xFF9141CB,
    "ground" to 0xFF915121, "rock" to 0xFFAFA981, "bug" to 0xFF91A119, "ghost" to 0xFF704170,
    "steel" to 0xFF60A1B8, "fire" to 0xFFE62829, "water" to 0xFF2980EF, "grass" to 0xFF3FA129,
    "electric" to 0xFFFAC000, "psychic" to 0xFFEF4179, "ice" to 0xFF3DCEF3, "dragon" to 0xFF5060E1,
    "dark" to 0xFF624D4E, "fairy" to 0xFFEF70EF,
)

@Composable
fun TypePill(type: String) {
    Text(
        type.replaceFirstChar { it.uppercase() },
        color = Color.White,
        style = MaterialTheme.typography.labelMedium,
        modifier = Modifier
            .background(Color(TYPE_COLORS[type] ?: 0xFF777777), RoundedCornerShape(50))
            .padding(horizontal = 10.dp, vertical = 3.dp),
    )
}

@Composable
fun DexScreen(modifier: Modifier, open: (String) -> Unit) {
    var q by rememberSaveable { mutableStateOf("") }
    val rows = remember(q) { Dex.search(q) }
    Column(modifier.fillMaxSize().padding(horizontal = 12.dp)) {
        OutlinedTextField(
            q, { q = it }, Modifier.fillMaxWidth().padding(vertical = 8.dp),
            placeholder = { Text("Search name, dex number or type") }, singleLine = true,
        )
        Text("${rows.size} species & forms", style = MaterialTheme.typography.labelMedium)
        LazyColumn {
            items(rows, key = { it.id }) { s ->
                Row(
                    Modifier.fillMaxWidth().clickable { open(s.id) }.padding(vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("#%04d".format(s.dex), Modifier.width(64.dp), style = MaterialTheme.typography.labelLarge)
                    Column(Modifier.weight(1f)) {
                        Text(s.name, fontWeight = FontWeight.SemiBold)
                        Text("${s.atk} / ${s.def} / ${s.sta}", style = MaterialTheme.typography.bodySmall)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { s.types.forEach { TypePill(it) } }
                }
                HorizontalDivider()
            }
        }
    }
}

@Composable
fun SpeciesScreen(id: String, modifier: Modifier, open: (String) -> Unit) {
    val d = remember(id) { JSONObject(NativeCore.speciesDetail(id)) }
    LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            Spacer(Modifier.padding(4.dp))
            Text("#%04d  %s".format(d.getInt("dex"), d.getString("name")), style = MaterialTheme.typography.headlineSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { d.getJSONArray("types").strings().forEach { TypePill(it) } }
            val tags = d.getJSONArray("tags").strings()
            if (tags.isNotEmpty()) Text(tags.joinToString(" · "), style = MaterialTheme.typography.labelMedium)
        }
        item {
            Section("Stats") {
                val b = d.getJSONObject("base")
                val mc = d.getJSONObject("maxCp")
                KV("Attack / Defense / Stamina", "${b.getInt("atk")} / ${b.getInt("def")} / ${b.getInt("sta")}")
                KV("Max CP L20 · L25 · L40", "${mc.getInt("l20")} · ${mc.getInt("l25")} · ${mc.getInt("l40")}")
                KV("Max CP L50 · L51", "${mc.getInt("l50")} · ${mc.getInt("l51")}")
                KV("Buddy distance", "${d.getInt("buddyKm")} km")
                if (d.getInt("thirdMoveCost") > 0) KV("Second charged move", "%,d stardust".format(d.getInt("thirdMoveCost")))
            }
        }
        item {
            Section("Takes damage from") {
                val def = d.getJSONArray("defense")
                val byMult = List(def.length()) { def.getJSONObject(it) }.groupBy { it.getDouble("mult") }
                byMult.keys.sortedDescending().filter { it != 1.0 }.forEach { m ->
                    Text("×%.3f".format(m).trimEnd('0').trimEnd('.'), fontWeight = FontWeight.SemiBold)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        byMult.getValue(m).forEach { TypePill(it.getString("type")) }
                    }
                }
            }
        }
        item {
            Section("Best PvP IVs (rank 1)") {
                val r = d.getJSONObject("rank1")
                listOf("great" to "Great", "ultra" to "Ultra", "master" to "Master").forEach { (k, n) ->
                    val x = r.optJSONObject(k)
                    if (x == null) KV(n, "—") else {
                        val iv = x.getJSONArray("iv")
                        KV(n, "${iv.getInt(0)}/${iv.getInt(1)}/${iv.getInt(2)} · L${x.getDouble("level")} · ${x.getInt("cp")} CP")
                    }
                }
            }
        }
        item { RaidPlanner(id, d.getJSONArray("tags").strings().any { it == "legendary" || it == "mythical" }) }
        item { IvCalculator(id) }
        item { MovesSection("Fast moves", d.getJSONArray("fast"), d.getJSONArray("elite").strings()) }
        item { MovesSection("Charged moves", d.getJSONArray("charged"), d.getJSONArray("elite").strings()) }
        item {
            val evo = d.getJSONArray("evolutions").strings()
            val parent = d.getString("parent")
            if (evo.isNotEmpty() || parent.isNotEmpty()) Section("Evolution") {
                if (parent.isNotEmpty()) Text("◂ $parent", Modifier.clickable { open(parent) }.padding(4.dp))
                evo.forEach { Text("▸ $it", Modifier.clickable { open(it) }.padding(4.dp)) }
            }
            Spacer(Modifier.padding(16.dp))
        }
    }
}

@Composable
private fun MovesSection(title: String, moves: JSONArray, elite: List<String>) = Section(title) {
    for (i in 0 until moves.length()) {
        val m = moves.getJSONObject(i)
        val pvp = m.getJSONObject("pvp")
        val pve = m.optJSONObject("pve")
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            TypePill(m.getString("type"))
            Spacer(Modifier.width(8.dp))
            Column(Modifier.weight(1f)) {
                Text(m.getString("name") + if (m.getString("id") in elite) "  ★elite" else "", fontWeight = FontWeight.SemiBold)
                val pvpLine = if (m.getBoolean("fast"))
                    "PvP ${pvp.getInt("power")} pwr · ${pvp.getInt("energy")} nrg · ${pvp.getInt("turns")} turns"
                else "PvP ${pvp.getInt("power")} pwr · ${pvp.getInt("energy")} nrg" + buffText(pvp)
                Text(pvpLine, style = MaterialTheme.typography.bodySmall)
                if (pve != null) Text(
                    "Raid ${pve.getInt("power")} pwr · ${pve.getInt("energy")} nrg · ${pve.getInt("durationMs") / 1000.0}s",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

private fun buffText(pvp: JSONObject): String {
    val chance = pvp.getDouble("buffChance")
    if (chance <= 0) return ""
    val s = pvp.getJSONArray("buffSelf"); val o = pvp.getJSONArray("buffOpp")
    val parts = buildList {
        if (s.getInt(0) != 0) add("self atk ${"%+d".format(s.getInt(0))}")
        if (s.getInt(1) != 0) add("self def ${"%+d".format(s.getInt(1))}")
        if (o.getInt(0) != 0) add("opp atk ${"%+d".format(o.getInt(0))}")
        if (o.getInt(1) != 0) add("opp def ${"%+d".format(o.getInt(1))}")
    }
    return " · ${(chance * 100).toInt()}% " + parts.joinToString(", ")
}

@Composable
private fun IvCalculator(id: String) = Section("IV calculator") {
    var cp by rememberSaveable(id) { mutableStateOf("") }
    var hp by rememberSaveable(id) { mutableStateOf("") }
    var dust by rememberSaveable(id) { mutableStateOf("") }
    var kind by rememberSaveable(id) { mutableStateOf(0) }
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        NumField("CP", cp, Modifier.weight(1f)) { cp = it }
        NumField("HP", hp, Modifier.weight(1f)) { hp = it }
        NumField("Stardust", dust, Modifier.weight(1.3f)) { dust = it }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf("Normal", "Lucky", "Shadow", "Purified").forEachIndexed { i, n ->
            FilterChip(kind == i, { kind = i }, { Text(n) })
        }
    }
    val c = cp.toIntOrNull() ?: 0
    if (c >= 10) {
        val res = remember(id, cp, hp, dust, kind) {
            JSONObject(NativeCore.ivSolve(id, c, hp.toIntOrNull() ?: 0, dust.toIntOrNull() ?: 0, 0, kind))
        }
        val cands = res.getJSONArray("candidates")
        Text("${res.getInt("total")} possible combinations", fontWeight = FontWeight.SemiBold)
        for (i in 0 until minOf(cands.length(), 15)) {
            val x = cands.getJSONObject(i)
            val iv = x.getJSONArray("iv")
            val pvp = x.getJSONObject("pvp")
            fun rk(k: String) = pvp.optJSONObject(k)?.let { "#${it.getInt("rank")}" } ?: "—"
            Text(
                "L%-4s %2d/%2d/%2d  %3.0f%%   GL %s  UL %s".format(
                    x.getDouble("level"), iv.getInt(0), iv.getInt(1), iv.getInt(2), x.getDouble("percent"), rk("great"), rk("ultra"),
                ),
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}

@Composable
private fun NumField(label: String, v: String, modifier: Modifier, on: (String) -> Unit) = OutlinedTextField(
    v, { on(it.filter(Char::isDigit).take(6)) }, modifier, label = { Text(label) }, singleLine = true,
    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
)

@Composable
fun Section(title: String, content: @Composable () -> Unit) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            content()
        }
    }
}

@Composable
fun KV(k: String, v: String) {
    Row(Modifier.fillMaxWidth()) {
        Text(k, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        Text(v, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold)
    }
}
