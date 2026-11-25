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
        // JSONObject.optString turns JSON null into the text "null", so check explicitly.
        val weight = scan.str("weight")
        val height = scan.str("height")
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
            // Never overwrite a known fingerprint with "unknown" (e.g. appraisal panel covers it).
            weight?.let { put("weight", it) }
            height?.let { put("height", it) }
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
            if (!scan.isNull("caughtDate")) put("caught_at", scan.getString("caughtDate"))
            if (!scan.isNull("caughtPlace")) put("caught_place", scan.getString("caughtPlace"))
            put("last_seen", now)
            putNull("gone_at")
        }

        db.beginTransaction()
        try {
            val existing = findExisting(db, species, weight, height, scan.optInt("cp"), scan.optInt("hpMax"))
                ?: scan.str("nickname")?.let { nick ->
                    // A nicknamed card seen in the storage grid (species unknown until now).
                    Fuzzy.findByNickname(db, nick, scan.optInt("cp"), unknownSpeciesOnly = true)?.let { it to scan.optInt("cp") }
                }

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
            val appraised = if (!scan.isNull("appraisal")) " (appraised)" else ""
            if (exact) "$name ${iv.getInt(0)}/${iv.getInt(1)}/${iv.getInt(2)} $range$appraised" else "$name $range"
        }
    }

    private fun org.json.JSONObject.str(key: String): String? = if (isNull(key)) null else optString(key)

    /**
     * Same Pokémon = same species with the same weight and height. When the weight/height is
     * hidden (appraisal panel open), fall back to same species + CP + max HP seen recently.
     */
    private fun findExisting(
        db: android.database.sqlite.SQLiteDatabase, species: String, weight: String?, height: String?, cp: Int, hpMax: Int,
    ): Pair<Long, Int>? {
        val one = { sql: String, args: Array<String> ->
            db.rawQuery(sql, args).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }
        }
        if (weight != null && height != null) {
            one("SELECT id, cp FROM pokemon WHERE species_id = ? AND weight = ? AND height = ?", arrayOf(species, weight, height))
                ?.let { return it }
        }
        // A card first seen in the storage grid (species + CP, no fingerprint yet): upgrade it.
        one("SELECT id, cp FROM pokemon WHERE species_id = ? AND cp = ? AND weight IS NULL AND gone_at IS NULL LIMIT 1", arrayOf(species, cp.toString()))
            ?.let { return it }
        val recent = System.currentTimeMillis() - RECENT_MS
        return one(
            "SELECT id, cp FROM pokemon WHERE species_id = ? AND cp = ? AND hp = ? AND last_seen > ? " +
                "AND (? = '' OR weight IS NULL OR weight = ?) ORDER BY last_seen DESC LIMIT 1",
            arrayOf(species, cp.toString(), hpMax.toString(), recent.toString(), weight ?: "", weight ?: ""),
        )
    }

    private const val RECENT_MS = 10 * 60 * 1000L

    private fun event(db: android.database.sqlite.SQLiteDatabase, id: Long, at: Long, kind: String, detail: String) {
        db.insert("pokemon_event", null, ContentValues().apply {
            put("pokemon_id", id); put("at", at); put("kind", kind); put("detail", detail)
        })
    }
}
