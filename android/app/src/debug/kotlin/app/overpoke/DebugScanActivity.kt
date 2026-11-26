package app.overpoke

import android.app.Activity
import android.graphics.BitmapFactory
import android.os.Bundle
import android.util.Log
import app.overpoke.capture.Ocr
import app.overpoke.core.NativeCore
import app.overpoke.data.FactsStore
import app.overpoke.data.PokemonStore
import org.json.JSONObject
import java.io.File

/**
 * Debug-only: run the full scan pipeline (ML Kit OCR → Rust parser → database) on screenshots in
 * the app's private files dir (copy them in with run-as), e.g.
 *   adb shell am start -n app.overpoke/.DebugScanActivity --es dir scans
 * Results are logged under the tag "OverPokeScan".
 */
class DebugScanActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val dir = File(filesDir, intent.getStringExtra("dir") ?: "scans")
        Thread {
            val ocr = Ocr()
            // Like the capture service's short-term memory: the species of the last page read.
            var lastSpecies = ""
            dir.listFiles()?.sortedBy { it.name.substringAfter("__") }?.forEach { f ->
                if (f.name.endsWith(".txt") && "__" in f.name) {
                    // Pre-recorded OCR text of a tracker screen ("<label>__name.txt").
                    val label = f.name.substringBefore("__")
                    val facts = org.json.JSONArray(NativeCore.scanFacts(label, f.readText()))
                    Log.i("OverPokeScan", "${f.name}: ${FactsStore.save(this, facts)} facts " + facts.toString().take(4000))
                    return@forEach
                }
                if (f.name.endsWith(".txt")) {
                    // Pre-recorded OCR text of a detail page (tests/fixtures): parse + save only.
                    val json = NativeCore.scanDetail(f.readText())
                    val r = if (json == "null") "UNREADABLE" else PokemonStore.save(this, JSONObject(json))
                        .let { "${it.summary} | name=${it.suggestion} (${it.purposeName}) named=${it.alreadyNamed}" }
                    Log.i("OverPokeScan", "${f.name}: $r")
                    return@forEach
                }
                val bmp = BitmapFactory.decodeFile(f.path) ?: return@forEach
                // Match the capture service: frames arrive at 2/3 resolution (audit frames already are).
                val scaled = if (bmp.width <= 720) bmp else android.graphics.Bitmap.createScaledBitmap(bmp, bmp.width * 2 / 3, bmp.height * 2 / 3, true)
                val t0 = System.nanoTime()
                val lines = ocr.read(scaled)
                // Files named "<label>__name.png" are tracker screens; others are detail pages.
                val label = f.name.substringBefore("__", "")
                val summary: String
                if (label == "name") {
                    summary = "names: " + lines.lines().filter { it.isNotBlank() }.joinToString(" | ") { l ->
                        val t = l.substringAfter('\t'); "$t → ${NativeCore.parseName(t)}"
                    }
                } else if (label == "encounter") {
                    summary = "encounter: " + NativeCore.scanEncounter(lines, "wild", "normal,rock")
                } else if (label.isNotEmpty()) {
                    // Same as the capture service: the text can overrule the guessed screen.
                    val real = NativeCore.contentLabel(lines).ifEmpty { label }
                    val facts = org.json.JSONArray(NativeCore.scanFacts(real, lines))
                    if (real == "friend_profile") app.overpoke.capture.FriendLevel.fill(ocr, scaled, lines, facts)
                    val pxb = java.nio.ByteBuffer.allocateDirect(scaled.byteCount).also { scaled.copyPixelsToBuffer(it) }
                    app.overpoke.capture.Transfers.enrich(facts, lines, pxb, scaled.width, scaled.height, scaled.rowBytes, 4, null)
                    if (real == "gym_detail") {
                        val px = java.nio.ByteBuffer.allocateDirect(scaled.byteCount).also { scaled.copyPixelsToBuffer(it) }
                        val tier = NativeCore.gymTier(lines, px, scaled.width, scaled.height, scaled.rowBytes, 4)
                        for (i in 0 until facts.length()) facts.getJSONObject(i).takeIf { it.getString("kind") == "gymBadge" }?.put("tier", tier)
                    }
                    summary = "$label: ${FactsStore.save(this, facts)} facts " + facts.toString().take(4000)
                } else {
                    val px = java.nio.ByteBuffer.allocateDirect(scaled.byteCount).also { scaled.copyPixelsToBuffer(it) }
                    val json = NativeCore.scanScreen(lines, px, scaled.width, scaled.height, scaled.rowBytes, 4, lastSpecies)
                    summary = if (json == "null") "UNREADABLE" else PokemonStore.save(this, JSONObject(json)).let {
                        if (it.speciesId.isNotEmpty()) lastSpecies = it.speciesId
                        "${it.summary} | name=${it.suggestion} (${it.purposeName}) named=${it.alreadyNamed} | memory=$lastSpecies"
                    }
                }
                val ms = (System.nanoTime() - t0) / 1_000_000
                Log.i("OverPokeScan", "${f.name}: $summary  (${ms} ms)")
                Log.d("OverPokeScan", "OCR ${f.name}:\n$lines")
            }
            ocr.close()
            Log.i("OverPokeScan", "DONE")
            runOnUiThread { finish() }
        }.start()
    }
}
