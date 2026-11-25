package app.overpoke.data

import android.database.sqlite.SQLiteDatabase

/** Tolerant text matching for OCR'd names (trainer names, nicknames). */
object Fuzzy {
    fun norm(s: String) = s.lowercase().filter { it.isLetterOrDigit() }

    /** An OverPoke name as read on screen vs as built: O/0 and I/L/1 count as the same. */
    fun nameKey(s: String) = s.uppercase().filter { it.isLetterOrDigit() }
        .map { when (it) { 'O' -> '0'; 'I', 'L' -> '1'; else -> it } }.joinToString("")

    /** Levenshtein distance, giving up early once it exceeds `limit`. */
    fun distance(a: String, b: String, limit: Int): Int {
        if (kotlin.math.abs(a.length - b.length) > limit) return limit + 1
        var prev = IntArray(b.length + 1) { it }
        for (i in 1..a.length) {
            val cur = IntArray(b.length + 1).also { it[0] = i }
            var rowMin = cur[0]
            for (j in 1..b.length) {
                cur[j] = minOf(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + if (a[i - 1] == b[j - 1]) 0 else 1)
                rowMin = minOf(rowMin, cur[j])
            }
            if (rowMin > limit) return limit + 1
            prev = cur
        }
        return prev[b.length]
    }

    /**
     * A Pokémon with the same CP whose nickname reads almost the same. Nicknames full of circled
     * digits OCR inconsistently, so compare letters/digits only and allow a few differences.
     */
    fun findByNickname(db: SQLiteDatabase, nickname: String, cp: Int, unknownSpeciesOnly: Boolean = false): Long? {
        val key = norm(nickname)
        if (key.isEmpty()) return null
        val allowed = maxOf(1, key.length / 4)
        val sql = "SELECT id, nickname FROM pokemon WHERE cp = ? AND nickname IS NOT NULL AND gone_at IS NULL" +
            if (unknownSpeciesOnly) " AND species_id = '$UNKNOWN_SPECIES'" else ""
        return db.rawQuery(sql, arrayOf(cp.toString())).use { c ->
            var best: Pair<Long, Int>? = null
            while (c.moveToNext()) {
                val d = distance(key, norm(c.getString(1)), allowed)
                if (d <= allowed && (best == null || d < best.second)) best = c.getLong(0) to d
            }
            best?.first
        }
    }
}
