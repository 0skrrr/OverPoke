package app.overpoke.data

import android.content.ContentValues
import android.content.Context
import org.json.JSONObject

/**
 * Saves a detail-page scan (JSON from the Rust core) into the local database.
 *
 * Identity until OverPoke IDs are in nicknames: species + weight + height. Weight and height are
 * fixed per individual Pokémon and shown with two decimals, so collisions are very unlikely.
 */
object PokemonStore {

    /** Returns a short human summary for the overlay bubble. */
    fun save(ctx: Context, scan: JSONObject): String {
        val db = Db.get(ctx).writableDatabase
        val now = System.currentTimeMillis()
        val species = scan.getString("speciesId")
        val weight = scan.optString("weight", "")
        val height = scan.optString("height", "")
        val ivs = scan.getJSONArray("ivs")
        val exact = scan.getInt("candidates") == 1
        val best = if (ivs.length() > 0) ivs.getJSONObject(0) else null

        val cv = ContentValues().apply {
            put("species_id", species)
            put("nickname", scan.optString("nickname").takeIf { scan.has("nickname") && !scan.isNull("nickname") })
            put("cp", scan.optInt("cp"))
            if (!scan.isNull("hpMax")) put("hp", scan.getInt("hpMax"))
            put("lucky", scan.optBoolean("lucky"))
            put("shadow", scan.optBoolean("shadow"))
            put("purified", scan.optBoolean("purified"))
            put("weight", weight)
            put("height", height)
            put("iv_exact", exact)
            put("iv_candidates", scan.getInt("candidates"))
            if (scan.getInt("candidates") > 0) {
                put("iv_min_pct", scan.getDouble("minPercent"))
                put("iv_max_pct", scan.getDouble("maxPercent"))
            }
            if (best != null) {
                val iv = best.getJSONArray("iv")
                put("level", best.getDouble("level"))
                put("iv_atk", iv.getInt(0)); put("iv_def", iv.getInt(1)); put("iv_sta", iv.getInt(2))
            }
            val moves = scan.getJSONArray("moves")
            if (moves.length() > 0) put("fast_move", moves.getString(0))
            if (moves.length() > 1) put("charged_move1", moves.getString(1))
            if (moves.length() > 2) put("charged_move2", moves.getString(2))
            put("last_seen", now)
            putNull("gone_at")
        }

        db.beginTransaction()
        try {
            val existing = db.rawQuery(
                "SELECT id, cp FROM pokemon WHERE species_id = ? AND weight = ? AND height = ?",
                arrayOf(species, weight, height),
            ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }

            val id = if (existing == null) {
                cv.put("first_seen", now)
                db.insertOrThrow("pokemon", null, cv).also { event(db, it, now, "first_seen", "CP ${scan.optInt("cp")}") }
            } else {
                db.update("pokemon", cv, "id = ?", arrayOf(existing.first.toString()))
                if (existing.second != scan.optInt("cp")) event(db, existing.first, now, "cp_changed", "${existing.second} → ${scan.optInt("cp")}")
                existing.first
            }
            db.delete("pokemon_tag", "pokemon_id = ?", arrayOf(id.toString()))
            val tags = scan.getJSONArray("tags")
            for (i in 0 until tags.length()) {
                db.insertWithOnConflict("pokemon_tag", null, ContentValues().apply {
                    put("pokemon_id", id); put("tag", tags.getString(i))
                }, android.database.sqlite.SQLiteDatabase.CONFLICT_IGNORE)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }

        val name = scan.optString("speciesName")
        return if (best == null) name else {
            val iv = best.getJSONArray("iv")
            val range = if (exact) "%.0f%%".format(best.getDouble("percent"))
            else "%.0f–%.0f%% (%d options)".format(scan.getDouble("minPercent"), scan.getDouble("maxPercent"), scan.getInt("candidates"))
            if (exact) "$name ${iv.getInt(0)}/${iv.getInt(1)}/${iv.getInt(2)} $range" else "$name $range"
        }
    }

    private fun event(db: android.database.sqlite.SQLiteDatabase, id: Long, at: Long, kind: String, detail: String) {
        db.insert("pokemon_event", null, ContentValues().apply {
            put("pokemon_id", id); put("at", at); put("kind", kind); put("detail", detail)
        })
    }
}
