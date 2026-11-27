package app.overpoke.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import android.os.Build

enum class Tab(val label: String, val glyph: String) {
    Collection("Collection", "◉"),
    Dex("Dex", "▤"),
    Raids("Battle", "⚔"),
    Trainer("Trainer", "☺"),
    Capture("Capture", "●"),
}

@Composable
fun OverPokeApp() {
    val ctx = LocalContext.current
    val dark = isSystemInDarkTheme()
    val colors = when {
        Build.VERSION.SDK_INT >= 31 && dark -> dynamicDarkColorScheme(ctx)
        Build.VERSION.SDK_INT >= 31 -> dynamicLightColorScheme(ctx)
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colorScheme = colors) {
        var tab by rememberSaveable { mutableStateOf(Tab.Dex) }
        var openSpecies by rememberSaveable { mutableStateOf<String?>(null) }
        BackHandler(enabled = openSpecies != null) { openSpecies = null }

        Scaffold(
            bottomBar = {
                NavigationBar {
                    Tab.entries.forEach { t ->
                        NavigationBarItem(
                            selected = tab == t,
                            onClick = { tab = t; openSpecies = null },
                            icon = { Text(t.glyph, style = MaterialTheme.typography.titleLarge) },
                            label = { Text(t.label) },
                        )
                    }
                }
            },
        ) { pad ->
            val m = Modifier.padding(pad)
            when {
                openSpecies != null -> SpeciesScreen(openSpecies!!, m) { openSpecies = it }
                tab == Tab.Collection -> CollectionScreen(m)
                tab == Tab.Dex -> DexScreen(m) { openSpecies = it }
                tab == Tab.Raids -> BattleScreen(m)
                tab == Tab.Trainer -> TrainerScreen(m)
                else -> CaptureScreen(m)
            }
        }
    }
}
