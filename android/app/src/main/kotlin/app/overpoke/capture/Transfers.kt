package app.overpoke.capture

import app.overpoke.core.NativeCore
import app.overpoke.data.TransferWatch
import app.overpoke.data.optIntOrNull
import app.overpoke.data.optStringOrNull
import java.nio.ByteBuffer

/** Transfer-related additions to a tracker scan (shared by the capture service and the debug harness). */
object Transfers {
    fun enrich(facts: org.json.JSONArray, text: String, buf: ByteBuffer, w: Int, h: Int, rowStride: Int, pixelStride: Int, currentRowId: Long?) {
        val list = (0 until facts.length()).map { facts.getJSONObject(it) }
        // Multi-select storage: which cards are selected (card tint).
        if (list.any { it.getString("kind") == "selectMode" }) {
            val sel = org.json.JSONArray(NativeCore.gridSelection(text, buf, w, h, rowStride, pixelStride))
            val entries = (0 until sel.length()).map { sel.getJSONArray(it) }
            val byCp = entries.filter { it.isNull(2) }.map { it.getInt(0) to it.getBoolean(1) }.toMutableList()
            val byName = entries.filter { !it.isNull(2) }.associate { it.getString(2) to it.getBoolean(1) }
            for (f in list.filter { it.getString("kind") == "gridCard" }) {
                // A card whose CP scrolled off the top is known by its OverPoke name.
                if (f.getInt("cp") == 0) { byName[f.getString("name")]?.let { f.put("selected", it) }; continue }
                val k = byCp.indexOfFirst { it.first == f.getInt("cp") }
                if (k >= 0) f.put("selected", byCp.removeAt(k).second)
            }
        }
        list.firstOrNull { it.getString("kind") == "transferConfirm" }?.let { t ->
            TransferWatch.onConfirm(t.optIntOrNull("count"), t.optStringOrNull("name"), currentRowId, System.currentTimeMillis())
        }
    }
}
