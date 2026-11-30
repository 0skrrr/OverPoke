package app.overpoke.data

import android.content.ContentValues
import android.database.sqlite.SQLiteDatabase
import app.overpoke.capture.ActivityLog
import app.overpoke.core.NativeCore
import org.json.JSONArray

/**
 * Notices Pokémon leaving in a trade. The trade screen shows the user's offered Pokémon on the
 * lower card, by its nickname: an OverPoke name says exactly which one. Once the screen says
 * "CONFIRMED" the trade is going through, and that Pokémon is marked gone. A trade cancelled
 * after that costs nothing: the Pokémon is seen again in storage and comes back (see
 * FactsStore.namedGridCard). The Pokémon received is saved when its page is opened, as usual.
 */
object TradeWatch {
    private var lastOid: Int? = null

    fun onTradeScreen(db: SQLiteDatabase, ocr: String, now: Long) {
        if (!ocr.uppercase().contains("CONFIRMED")) return
        // Only the lower half: the user's own card (the friend's card shows a species name).
        val mine = ocr.lineSequence().filter { line ->
            line.substringBefore('\t').split(' ').getOrNull(1)?.toFloatOrNull()?.let { it > 0.55f } == true
        }.joinToString("\n")
        val names = runCatching { JSONArray(NativeCore.findNames(mine)) }.getOrNull() ?: return
        if (names.length() != 1) return
        val oid = names.getJSONObject(0).getInt("oid")
        if (oid == lastOid) return
        val row = db.rawQuery("SELECT id, COALESCE(nickname, species_id), cp FROM pokemon WHERE oid = ? AND gone_at IS NULL", arrayOf(oid.toString()))
            .use { c -> if (c.moveToFirst()) Triple(c.getLong(0), c.getString(1), c.getInt(2)) else null } ?: return
        lastOid = oid
        db.update("pokemon", ContentValues().apply { put("gone_at", now) }, "id = ?", arrayOf(row.first.toString()))
        db.insert("pokemon_event", null, ContentValues().apply {
            put("pokemon_id", row.first); put("at", now); put("kind", "traded"); put("detail", "")
        })
        ActivityLog.add("Traded away: ${row.second} CP${row.third}")
    }
}
