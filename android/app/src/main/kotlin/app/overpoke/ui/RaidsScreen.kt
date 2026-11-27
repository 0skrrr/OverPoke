package app.overpoke.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** Battle tab: saved parties with suggested teams, and the raid helper. */
@Composable
fun BattleScreen(modifier: Modifier) {
    var raids by rememberSaveable { mutableStateOf(false) }
    androidx.compose.foundation.layout.Column(modifier) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            androidx.compose.material3.FilterChip(!raids, { raids = false }, { Text("Parties") })
            androidx.compose.material3.FilterChip(raids, { raids = true }, { Text("Raids") })
        }
        if (raids) RaidsScreen(Modifier) else PartiesScreen(Modifier)
    }
}

/** Raid helper: pick the boss, get the best 6 of your own Pokémon and a search that selects them. */
@Composable
fun RaidsScreen(modifier: Modifier) {
    var boss by rememberSaveable { mutableStateOf<String?>(null) }
    var q by rememberSaveable { mutableStateOf("") }
    val b = boss
    if (b != null) {
        val row = remember(b) { Dex.all.firstOrNull { it.id == b } }
        LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            item {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Raid boss: ${row?.name ?: b}", Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
                    TextButton(onClick = { boss = null }) { Text("Change") }
                }
                row?.let { Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { it.types.forEach { t -> TypePill(t) } } }
            }
            item { RaidPlanner(b, row?.tags?.any { it == "legendary" || it == "mythical" } == true) }
        }
        return
    }
    // Without a search: the usual raid bosses (legendaries, mythicals, ultra beasts, megas).
    val rows = remember(q) {
        if (q.isBlank()) Dex.all.filter { s -> "shadow" !in s.tags && s.tags.any { it in setOf("legendary", "mythical", "ultrabeast", "mega") } }
        else Dex.search(q).filter { "shadow" !in it.tags }.take(60)
    }
    LazyColumn(modifier.fillMaxSize().padding(horizontal = 12.dp)) {
        item {
            Text("Raid helper", Modifier.padding(top = 8.dp), style = MaterialTheme.typography.headlineSmall)
            Text(
                "Pick the raid boss. OverPoke ranks your own saved Pokémon and copies a search that shows exactly the best 6 in the party picker.",
                style = MaterialTheme.typography.bodySmall,
            )
            OutlinedTextField(q, { q = it }, Modifier.fillMaxWidth().padding(vertical = 8.dp), placeholder = { Text("Boss name (any Pokémon)") }, singleLine = true)
            if (q.isBlank()) Text("Legendary, mythical, ultra beast and mega bosses", style = MaterialTheme.typography.labelLarge)
        }
        items(rows, key = { it.id }) { s ->
            Row(Modifier.fillMaxWidth().clickable { boss = s.id }.padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(s.name, Modifier.weight(1f), fontWeight = FontWeight.SemiBold)
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { s.types.forEach { TypePill(it) } }
            }
            HorizontalDivider()
        }
    }
}
