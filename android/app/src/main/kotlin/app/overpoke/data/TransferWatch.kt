package app.overpoke.data

import android.content.ContentValues
import android.database.sqlite.SQLiteDatabase
import app.overpoke.capture.ActivityLog

/**
 * Notices Pokémon being transferred, from what is on screen:
 * 1. storage in multi-select mode: which cards are selected (card tint) and who they are;
 * 2. "Do you want to transfer 8 Pokémon to the professor?" (or one by name, from its page);
 * 3. storage back in normal mode / the map with candy → done; select mode or the Pokémon's
 *    page again → cancelled. Only then are the Pokémon marked as gone (`gone_at`), and seeing
 *    one again later brings it back.
 */
object TransferWatch {
    private const val CONFIRM_WINDOW_MS = 60_000L

    /** Rows seen selected in the current multi-select session. */
    private val selected = LinkedHashSet<Long>()

    private class Pending(val ids: Set<Long>, val count: Int, val at: Long, val single: Boolean)
    private var pending: Pending? = null

    @Synchronized
    fun onCard(id: Long, isSelected: Boolean) {
        if (isSelected) selected += id else selected -= id
    }

    /** A multi-select storage frame. If a transfer was waiting, it was cancelled. */
    @Synchronized
    fun onSelectMode() {
        pending?.takeIf { !it.single }?.let {
            pending = null
            ActivityLog.add("Transfer cancelled")
        }
    }

    @Synchronized
    fun onConfirm(count: Int?, name: String?, currentRowId: Long?, now: Long) {
        pending = when {
            count != null -> Pending(selected.toSet(), count, now, single = false).also {
                ActivityLog.add("Transfer of $count Pokémon asked (${it.ids.size} identified)")
            }
            name != null && currentRowId != null -> Pending(setOf(currentRowId), 1, now, single = true).also {
                ActivityLog.add("Transfer of $name asked")
            }
            else -> null
        }
    }

    /** Storage in normal mode, or the map: a waiting transfer went through. */
    @Synchronized
    fun onDone(db: SQLiteDatabase, now: Long) {
        val p = pending
        pending = null
        selected.clear()
        if (p == null || now - p.at > CONFIRM_WINDOW_MS) return
        // Pokémon seen in storage after this moment are still there (see SpeciesSweep).
        db.insertWithOnConflict("counter", null, ContentValues().apply {
            put("key", "last_transfer"); put("value", p.count); put("at", now)
        }, SQLiteDatabase.CONFLICT_REPLACE)
        if (p.ids.isEmpty() || p.ids.size > p.count) {
            ActivityLog.add("Transferred ${p.count} Pokémon, but OverPoke couldn't tell which (${p.ids.size} seen selected): open storage to update")
            return
        }
        val names = mutableListOf<String>()
        for (id in p.ids) {
            db.update("pokemon", ContentValues().apply { put("gone_at", now) }, "id = ? AND gone_at IS NULL", arrayOf(id.toString()))
            db.insert("pokemon_event", null, ContentValues().apply {
                put("pokemon_id", id); put("at", now); put("kind", "transferred"); put("detail", "")
            })
            db.rawQuery("SELECT COALESCE(nickname, species_id), cp FROM pokemon WHERE id = ?", arrayOf(id.toString())).use { c ->
                if (c.moveToFirst()) names += "${c.getString(0)} CP${c.getInt(1)}"
            }
        }
        val missing = p.count - p.ids.size
        ActivityLog.add("Transferred: " + names.joinToString() + if (missing > 0) " (+$missing not identified)" else "")
    }

    /** Back on the Pokémon's own page after a single-transfer question: cancelled. */
    @Synchronized
    fun onDetailPage() {
        if (pending?.single == true) {
            pending = null
            ActivityLog.add("Transfer cancelled")
        }
    }

    @Synchronized
    fun waiting(): Boolean = pending != null
}
