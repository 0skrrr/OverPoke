package app.overpoke.data

import android.content.ContentValues
import android.content.Context
import app.overpoke.capture.Prefs
import app.overpoke.core.NativeCore
import org.json.JSONObject

/**
 * Saves a detail-page scan (JSON from the Rust core) into the local database.
 *
 * Identity until OverPoke IDs are in nicknames: species + weight + height. Weight and height are
 * fixed per individual Pokémon and shown with two decimals, so collisions are very unlikely.
 */
object PokemonStore {

    /**
     * Result of saving a scan: a summary for the bubble, plus the suggested nickname when the IVs
     * are exact. `alreadyNamed` = the Pokémon already carries its OverPoke name.
     */
    data class Saved(
        val summary: String,
        val suggestion: String? = null,
        val purposeName: String? = null,
        val alreadyNamed: Boolean = false,
        val rowId: Long = -1,
        val speciesId: String = "",
        val speciesName: String = "",
        val weight: String? = null,
    )

    fun save(ctx: Context, scan: JSONObject): Saved {
        appContext = ctx.applicationContext
        val db = Db.get(ctx).writableDatabase
        val now = System.currentTimeMillis()
        val species = scan.getString("speciesId")
        // JSONObject.optString turns JSON null into the text "null", so check explicitly.
        val weight = scan.str("weight")
        val height = scan.str("height")
        val ivs = scan.getJSONArray("ivs")
        // One solution left is exact, unless it contradicts the IVs in the Pokémon's own verified
        // name (then a number on the page was misread and the one solution is wrong).
        val exact = scan.getInt("candidates") == 1 && !scan.optBoolean("nameIvsRejected")
        val best = if (ivs.length() > 0) ivs.getJSONObject(0) else null

        val cv = ContentValues().apply {
            put("species_id", species)
            put("nickname", scan.optString("nickname").takeIf { scan.has("nickname") && !scan.isNull("nickname") })
            // No CP when a big Pokémon is drawn over it: keep the stored one.
            if (!scan.isNull("cp")) put("cp", scan.getInt("cp"))
            if (!scan.isNull("hpMax")) put("hp", scan.getInt("hpMax"))
            put("lucky", scan.optBoolean("lucky"))
            // ★ read from pixels; null = couldn't tell (keep what's known).
            if (scan.has("favorite") && !scan.isNull("favorite")) put("favorite", scan.getBoolean("favorite"))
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

        var scannedOid = if (scan.isNull("oid")) null else scan.getInt("oid")
        // The user changed the purpose letters by hand ("XX…" → "QQ…"): trust it only if that ID's
        // saved Pokémon has exactly the IVs the name says.
        val edited = scan.optBoolean("purposeEdited") && scannedOid != null && run {
            val iv = scan.optJSONArray("namedIv") ?: return@run false
            db.rawQuery(
                "SELECT 1 FROM pokemon WHERE oid = ? AND iv_exact = 1 AND iv_atk = ? AND iv_def = ? AND iv_sta = ?",
                arrayOf(scannedOid.toString(), iv.getInt(0).toString(), iv.getInt(1).toString(), iv.getInt(2).toString()),
            ).use { it.moveToFirst() }
        }
        if (scan.optBoolean("purposeEdited") && !edited) scannedOid = null
        var suggestion: Pair<String, String>? = null
        var alreadyNamed = false
        var rowId = -1L
        var kept: Triple<Int, Int, Int>? = null
        var patternLabel: String? = null
        db.beginTransaction()
        try {
            // An OverPoke nickname identifies the Pokémon exactly (if the species agrees).
            // The name's ID says one Pokémon, but sizes never change: when the weight and height
            // are exactly another saved one's, or both differ from what this one has, the name was
            // pasted onto the wrong Pokémon (the clipboard still held the previous one's name).
            // The size decides, and that Pokémon's own name is offered.
            val byName = scannedOid?.let { byOid(db, it, species) }
            var sizeOwner: Pair<Long, Int>? = null
            // With the appraisal open only the weight may show: that weight exactly another's (to
            // the gram, heights not contradicting) is enough.
            val wrongName = byName != null && weight != null && run {
                sizeOwner = db.rawQuery(
                    "SELECT id, cp FROM pokemon WHERE id != ? AND species_id = ? AND weight = ? AND (height = ? OR height IS NULL OR ? = '') AND gone_at IS NULL LIMIT 1",
                    arrayOf(byName.first.toString(), species, weight, height ?: "", height ?: ""),
                ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }
                sizeOwner != null || height != null && db.rawQuery(
                    "SELECT 1 FROM pokemon WHERE id = ? AND weight IS NOT NULL AND height IS NOT NULL AND weight != ? AND height != ?",
                    arrayOf(byName.first.toString(), weight, height),
                ).use { it.moveToFirst() }
            }
            if (wrongName) {
                app.overpoke.capture.ActivityLog.add("${scan.optString("speciesName")} carries another Pokémon's name (${scan.optString("nickname")}): its own name is offered")
                scannedOid = null
            }
            val existing = (if (wrongName) sizeOwner else byName)
                ?: findExisting(db, species, weight, height, scan.optInt("cp"), scan.optInt("hpMax"))
                ?: scan.str("nickname")?.takeIf { !scan.isNull("cp") }?.let { nick ->
                    // A nicknamed card seen in the storage grid (species unknown until now).
                    Fuzzy.findByNickname(db, nick, scan.optInt("cp"), unknownSpeciesOnly = true)?.let { it to scan.optInt("cp") }
                }
                // Same species, same exact IVs and same CP: the same Pokémon, even when its name and
                // size couldn't be read (a frame caught mid-swipe between two Pokémon mixes them).
                ?: best?.takeIf { exact && !scan.isNull("cp") }?.getJSONArray("iv")?.let { iv ->
                    // With the types hidden (appraisal) a regional form can't be told apart: a
                    // sibling form (Wooper / Paldean Wooper) with the same CP and IVs is the same one.
                    val ids = if (scan.optBoolean("typesRead")) listOf(species) else forms(species)
                    db.rawQuery(
                        """SELECT id, cp FROM pokemon WHERE species_id IN (${ids.joinToString { "?" }})
                             AND cp = ? AND iv_exact = 1 AND iv_atk = ? AND iv_def = ? AND iv_sta = ? AND gone_at IS NULL
                           ORDER BY species_id = ? DESC LIMIT 1""",
                        (ids + listOf(scan.getInt("cp").toString(), iv.getInt(0).toString(), iv.getInt(1).toString(), iv.getInt(2).toString(), species)).toTypedArray(),
                    ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }
                }
                // Same CP and the identical weight (to the gram): the same Pokémon, even if this
                // frame got its species wrong (a frame mixing two Pokémon).
                ?: weight?.takeIf { !scan.isNull("cp") && scan.getInt("cp") > 0 }?.let { w ->
                    db.rawQuery(
                        "SELECT id, cp FROM pokemon WHERE cp = ? AND weight = ? AND (height IS NULL OR ? IS NULL OR height = ?) AND gone_at IS NULL ORDER BY oid IS NULL LIMIT 1",
                        arrayOf(scan.getInt("cp").toString(), w, height, height),
                    ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }
                }
                // A Pokémon named by the user (not an OverPoke name) that was marked transferred by
                // mistake: the same species, name and CP (and weight, if both known) brings it back.
                ?: scan.str("nickname")?.takeIf { scannedOid == null && !scan.isNull("cp") && scan.getInt("cp") > 0 }?.let { nick ->
                    db.rawQuery(
                        """SELECT id, cp FROM pokemon WHERE species_id = ? AND nickname = ? AND cp = ? AND gone_at IS NOT NULL
                             AND (weight IS NULL OR ? = '' OR weight = ?) ORDER BY gone_at DESC LIMIT 1""",
                        arrayOf(species, nick, scan.getInt("cp").toString(), weight ?: "", weight ?: ""),
                    ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }
                }

            // A species read with its types hidden never replaces one read with them visible, and
            // a page that doesn't show all its types never changes a Pokémon into another species.
            if (existing != null && !scan.optBoolean("typesRead")) {
                val stored = db.rawQuery("SELECT species_id FROM pokemon WHERE id = ?", arrayOf(existing.first.toString()))
                    .use { c -> if (c.moveToFirst()) c.getString(0) else null }
                if (stored != null && stored != species && stored != UNKNOWN_SPECIES) cv.remove("species_id")
            }

            // Exact IVs (appraisal / OverPoke name) are never replaced by a vaguer reading.
            if (existing != null && !exact) {
                kept = db.rawQuery("SELECT iv_atk, iv_def, iv_sta FROM pokemon WHERE id = ? AND iv_exact = 1", arrayOf(existing.first.toString()))
                    .use { c -> if (c.moveToFirst()) Triple(c.getInt(0), c.getInt(1), c.getInt(2)) else null }
                if (kept != null) listOf("iv_exact", "iv_candidates", "iv_min_pct", "iv_max_pct", "level", "iv_atk", "iv_def", "iv_sta").forEach(cv::remove)
            }
            // What was saved before this page: to see whether the user renamed it since.
            val prev = existing?.let { e ->
                db.rawQuery("SELECT nickname, purpose, purpose_locked FROM pokemon WHERE id = ?", arrayOf(e.first.toString()))
                    .use { c -> if (c.moveToFirst()) Triple(c.getString(0), c.getString(1), c.getInt(2) == 1) else null }
            }
            val id = if (existing == null) {
                cv.put("first_seen", now)
                if (!cv.containsKey("cp")) cv.put("cp", 0)  // unknown until the CP is readable (grid, another look)
                db.insertOrThrow("pokemon", null, cv).also { event(db, it, now, "first_seen", "CP ${scan.optInt("cp")}") }
            } else {
                db.update("pokemon", cv, "id = ?", arrayOf(existing.first.toString()))
                if (!scan.isNull("cp") && existing.second != scan.optInt("cp")) event(db, existing.first, now, "cp_changed", "${existing.second} → ${scan.optInt("cp")}")
                existing.first
            }
            // The tag band was on screen: it's the full set, so tags no longer shown were removed.
            if (scan.optBoolean("tagsRead", true)) {
                val tags = scan.getJSONArray("tags").let { t -> List(t.length()) { TagSync.canonical(db, t.getString(it)) } }
                    .filterNot(TagSync::isSizeBadge).distinct()
                val before = db.rawQuery("SELECT tag FROM pokemon_tag WHERE pokemon_id = ?", arrayOf(id.toString()))
                    .use { c -> buildSet { while (c.moveToNext()) add(c.getString(0)) } }
                db.delete("pokemon_tag", "pokemon_id = ?", arrayOf(id.toString()))
                for (t in tags) {
                    db.insertWithOnConflict("pokemon_tag", null, ContentValues().apply {
                        put("pokemon_id", id); put("tag", t)
                    }, android.database.sqlite.SQLiteDatabase.CONFLICT_IGNORE)
                }
                val gone = before - tags.toSet()
                val added = tags.toSet() - before
                if (existing != null && (gone.isNotEmpty() || added.isNotEmpty())) {
                    app.overpoke.capture.ActivityLog.add(
                        "${scan.optString("speciesName")} CP${scan.optInt("cp")} tags: " +
                            (added.map { "+$it" } + gone.map { "−$it" }).joinToString(" "),
                    )
                }
            }
            rowId = id
            rememberStatus(db, id, scan)
            val patternBefore = storedPattern(db, id)
            val pattern = applyPattern(db, id, scan, now)
            if (pattern != null) patternLabel = Vivillon.label(pattern)
            // With the types readable the form is certain. Entries of a sibling form with the same
            // fingerprint (weight, height and CP all equal), made this week while the types were hidden (appraisal:
            // "Raichu" vs Alolan Raichu), were this Pokémon read as the wrong form: remove them.
            if (scan.optBoolean("typesRead") && weight != null && height != null && !scan.isNull("cp")) {
                val siblings = forms(species).filter { it != species }
                val stray = db.rawQuery(
                    """SELECT id FROM pokemon WHERE id != ? AND weight = ? AND height = ? AND cp = ?
                         AND species_id IN (${siblings.joinToString { "?" }}) AND oid IS NULL AND first_seen > ?""",
                    (listOf(id.toString(), weight, height, scan.optInt("cp").toString()) + siblings + (now - 7 * 86_400_000L).toString()).toTypedArray(),
                ).use { c -> buildList { while (c.moveToNext()) add(c.getLong(0)) } }
                for (sid in stray) {
                    db.delete("pokemon_tag", "pokemon_id = ?", arrayOf(sid.toString()))
                    db.delete("pokemon_event", "pokemon_id = ?", arrayOf(sid.toString()))
                    db.delete("pokemon", "id = ?", arrayOf(sid.toString()))
                }
                if (stray.isNotEmpty()) app.overpoke.capture.ActivityLog.add("${scan.optString("speciesName")}: removed ${stray.size} copy read as the wrong form")
            }
            // The user's own purpose: a bare "QQ" typed as the name, or a valid OverPoke name with
            // another purpose that's new on the Pokémon (they pasted or typed it since). Their
            // purpose wins from now on. An unchanged name never overrides a purpose they picked.
            val nickNow = scan.str("nickname")
            val bare = nickNow?.trim()?.uppercase()?.takeIf { it.length == 2 && it[0] == it[1] && it.take(1) in PURPOSE_NAMES }?.take(1)
            val renamed = nickNow != null && prev?.first?.let { Fuzzy.nameKey(it) != Fuzzy.nameKey(nickNow) } != false
            val strictLetter = scan.str("namedPurpose").takeIf { !edited && scannedOid != null }
            // A purpose that came from the user's own edit: the name on the Pokémon is their latest
            // word, even when OverPoke didn't see it change. One OverPoke chose itself: only a new
            // name changes it (an old name after a rule change is offered the new one instead).
            val chosen = bare ?: strictLetter?.takeIf { prev?.second != null && it != prev.second && (renamed || prev.third) }
            if (chosen != null && (prev?.second != chosen || prev.third != true)) {
                db.update("pokemon", ContentValues().apply {
                    put("purpose", chosen); put("purpose_locked", 1)
                    if (bare == null) put("suggested_name", canonicalName(nickNow!!))
                }, "id = ?", arrayOf(id.toString()))
                app.overpoke.capture.ActivityLog.add("${scan.optString("speciesName")}: purpose changed by hand to $chosen$chosen, kept")
                // Just "QQ": make the full name with that purpose, so it joins the naming system.
                if (bare != null && kept != null) rebuildName(db, id)
            }
            if (edited && !wrongName) {
                // Their purpose wins from now on, and their name is the name (never copied over).
                val letter = scan.getString("namedPurpose")
                val nick = canonicalName(scan.optString("nickname"))
                val before = db.rawQuery("SELECT purpose, purpose_locked FROM pokemon WHERE id = ?", arrayOf(id.toString()))
                    .use { c -> if (c.moveToFirst()) c.getString(0) to (c.getInt(1) == 1) else null }
                db.update("pokemon", ContentValues().apply {
                    put("purpose", letter); put("purpose_locked", 1); put("suggested_name", nick)
                }, "id = ?", arrayOf(id.toString()))
                alreadyNamed = true
                suggestion = nick to "your choice $letter$letter"
                if (before != (letter to true)) app.overpoke.capture.ActivityLog.add("${scan.optString("speciesName")}: purpose changed by hand to $letter$letter, kept")
            } else if (exact && best != null) {
                val oid = ensureOid(db, id, scannedOid)
                suggestion = suggest(db, id, oid, best, scan)
                // Named = exactly its current OverPoke name is on it (an older ending, like a
                // shiny S since untagged or another pattern, gets the new name offered).
                alreadyNamed = scannedOid == oid && scan.str("namedPurpose") == purposeOf(db, id) &&
                    scan.str("nickname")?.let { Fuzzy.nameKey(it) == Fuzzy.nameKey(suggestion!!.first) } == true
            } else if (kept != null) {
                // Its verified OverPoke name carries other IVs than saved: the name came from an
                // appraisal, the saved ones from a misread page. The name's are put back.
                val savedFit = scan.optJSONArray("fittingIvs")?.let { f ->
                    (0 until f.length()).any { i -> f.getJSONArray(i).let { Triple(it.getInt(0), it.getInt(1), it.getInt(2)) } == kept }
                } == true
                val nameIv = scan.optJSONArray("namedIv")?.takeIf { scannedOid != null && !edited && !savedFit && it.length() == 3 }
                val ownOid = db.rawQuery("SELECT oid FROM pokemon WHERE id = ?", arrayOf(id.toString())).use { c -> if (c.moveToFirst() && !c.isNull(0)) c.getInt(0) else null }
                if (nameIv != null && ownOid == scannedOid && Triple(nameIv.getInt(0), nameIv.getInt(1), nameIv.getInt(2)) != kept) {
                    db.update("pokemon", ContentValues().apply {
                        put("iv_atk", nameIv.getInt(0)); put("iv_def", nameIv.getInt(1)); put("iv_sta", nameIv.getInt(2))
                    }, "id = ?", arrayOf(id.toString()))
                    app.overpoke.capture.ActivityLog.add("${scan.optString("speciesName")}: IVs from its name ${nameIv.getInt(0)}/${nameIv.getInt(1)}/${nameIv.getInt(2)} put back (a misread had replaced them)")
                    kept = Triple(nameIv.getInt(0), nameIv.getInt(1), nameIv.getInt(2))
                    rebuildName(db, id)
                }
                // A pattern read (or learned) since the name was made: make it again.
                if (pattern != patternBefore) rebuildName(db, id)
                // IVs known from before (no appraisal this time): still offer its saved name if
                // it isn't on the Pokémon yet, e.g. back from a gym where it couldn't be renamed.
                db.rawQuery("SELECT suggested_name, purpose FROM pokemon WHERE id = ? AND oid IS NOT NULL", arrayOf(id.toString())).use { c ->
                    if (c.moveToFirst() && !c.isNull(0)) {
                        val want = c.getString(0)
                        val nick = scan.str("nickname")
                        if (nick != null && Fuzzy.nameKey(nick) == Fuzzy.nameKey(want)) alreadyNamed = true
                        else suggestion = want to (PURPOSE_NAMES[c.getString(1)] ?: "")
                    }
                }
            }
            // Its normal page is showing, so it's not defending a gym (any more).
            db.update("pokemon", ContentValues().apply { putNull("in_gym_since") }, "id = ? AND in_gym_since IS NOT NULL", arrayOf(id.toString()))
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }

        val name = scan.optString("speciesName") + (patternLabel?.let { " $it" } ?: "")
        val summary = if (kept != null) {
            val (a, d, st) = kept!!
            "$name $a/$d/$st ${((a + d + st) * 100 + 22) / 45}% (exact, kept)"
        } else if (best == null) name else {
            val iv = best.getJSONArray("iv")
            val range = if (exact) "%.0f%%".format(best.getDouble("percent"))
            else "%.0f–%.0f%% (%d options)".format(scan.getDouble("minPercent"), scan.getDouble("maxPercent"), scan.getInt("candidates"))
            val appraised = if (!scan.isNull("appraisal")) " (appraised)" else ""
            if (exact) "$name ${iv.getInt(0)}/${iv.getInt(1)}/${iv.getInt(2)} $range$appraised" else "$name $range"
        }
        return Saved(summary, suggestion?.first, suggestion?.second, alreadyNamed, rowId, species, name, weight)
    }

    /**
     * Extra details from a scrolled-down page of a Pokémon identified moments ago: moves and the
     * catch caption. Only called when nothing on screen contradicts the remembered species.
     */
    fun saveScrolled(ctx: Context, rowId: Long, s: JSONObject): Boolean {
        val cv = ContentValues().apply {
            val moves = s.getJSONArray("moves")
            if (moves.length() > 0) put("fast_move", moves.getString(0))
            if (moves.length() > 1) put("charged_move1", moves.getString(1))
            if (moves.length() > 2) put("charged_move2", moves.getString(2))
            s.str("caughtDate")?.let { put("caught_at", it) }
            s.str("caughtPlace")?.let { put("caught_place", it) }
            put("last_seen", System.currentTimeMillis())
        }
        return Db.get(ctx).writableDatabase.update("pokemon", cv, "id = ?", arrayOf(rowId.toString())) > 0
    }

    /** A saved Pokémon by its OverPoke ID: (row id, species id, display name for the bubble). */
    fun findByOid(ctx: Context, oid: Int): Pair<Long, String>? =
        Db.get(ctx).readableDatabase.rawQuery(
            "SELECT id, species_id FROM pokemon WHERE oid = ? AND gone_at IS NULL", arrayOf(oid.toString()),
        ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getString(1) else null }

    /** A saved Pokémon of one of these species with exactly this weight and height (unique per individual). */
    fun findByFingerprint(ctx: Context, species: List<String>, weight: String, height: String): Pair<Long, String>? {
        if (species.isEmpty()) return null
        val marks = species.joinToString(",") { "?" }
        return Db.get(ctx).readableDatabase.rawQuery(
            "SELECT id, species_id FROM pokemon WHERE species_id IN ($marks) AND weight = ? AND height = ? AND gone_at IS NULL",
            (species + listOf(weight, height)).toTypedArray(),
        ).use { c -> if (c.count == 1 && c.moveToFirst()) c.getLong(0) to c.getString(1) else null }
    }

    fun touch(ctx: Context, rowId: Long) {
        Db.get(ctx).writableDatabase.update("pokemon", ContentValues().apply { put("last_seen", System.currentTimeMillis()) }, "id = ?", arrayOf(rowId.toString()))
    }

    /** Suggested name with the user's current thresholds; stores it and its purpose on the row. */
    private fun buildName(
        db: android.database.sqlite.SQLiteDatabase, id: Long, oid: Int, a: Int, d: Int, s: Int, great: Int, ultra: Int, flags: Int,
    ): JSONObject {
        val ctx = appContext ?: error("not initialised")
        // A purpose the user picked in OverPoke wins over the automatic one.
        val chosen = db.rawQuery("SELECT purpose FROM pokemon WHERE id = ? AND purpose_locked = 1", arrayOf(id.toString()))
            .use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: ""
        val r = JSONObject(
            NativeCore.suggestName(
                a, d, s, great, ultra, flags, oid, chosen,
                Prefs.xxBelow(ctx), Prefs.raidMin(ctx), Prefs.pvpLimit(ctx), Prefs.keepSpecial(ctx),
            ),
        )
        db.update("pokemon", ContentValues().apply {
            put("suggested_name", r.getString("name")); put("purpose", r.getString("purpose"))
        }, "id = ?", arrayOf(id.toString()))
        return r
    }

    /**
     * Rebuild the suggested names of all Pokémon with exact IVs after the thresholds changed.
     * Returns how many suggestions changed (those Pokémon need their nickname updated in the game).
     */
    fun reapplyRules(ctx: Context): Int {
        appContext = ctx.applicationContext
        val db = Db.get(ctx).writableDatabase
        var changed = 0
        db.beginTransaction()
        try {
            db.rawQuery(
                """SELECT id, oid, iv_atk, iv_def, iv_sta, COALESCE(great_rank, 0), COALESCE(ultra_rank, 0), COALESCE(flags, 0), suggested_name, species_id
                   FROM pokemon WHERE iv_exact = 1 AND oid IS NOT NULL AND gone_at IS NULL
                     AND great_rank IS NOT NULL
                     AND NOT (purpose_locked = 1 AND suggested_name = nickname)""",  // older rows lack PvP ranks: rebuilt on their next scan; names the user edited stay theirs
                null,
            ).use { c ->
                val legendary = app.overpoke.ui.Dex.all.filter { "legendary" in it.tags || "mythical" in it.tags }.map { it.id }.toSet()
                while (c.moveToNext()) {
                    // Rows saved before the legendary rule lack its flag: add it from the Pokédex.
                    var flags = c.getInt(7)
                    if (c.getString(9) in legendary) flags = flags or LEGENDARY_FLAG
                    // The only one of its Vivillon pattern may have changed (one transferred, one caught).
                    flags = (flags and PATTERN_BITS.inv()) or patternFlags(db, c.getLong(0))
                    if (flags != c.getInt(7)) db.update("pokemon", ContentValues().apply { put("flags", flags) }, "id = ?", arrayOf(c.getLong(0).toString()))
                    val r = buildName(db, c.getLong(0), c.getInt(1), c.getInt(2), c.getInt(3), c.getInt(4), c.getInt(5), c.getInt(6), flags)
                    if (r.getString("name") != c.getString(8)) changed++
                }
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        return changed
    }

    @Volatile private var appContext: Context? = null

    private val PURPOSE_NAMES = mapOf(
        "P" to "PvP", "R" to "Raid", "H" to "Hundo", "C" to "Collection", "T" to "Trade", "B" to "Buddy", "X" to "Transfer", "Q" to "Undecided",
    )

    /**
     * A Pokémon page showing the gym panel ("GO TO GYM"): it's defending a gym and can't be
     * renamed now. Identified by its OverPoke name, else the remembered page, else a nickname
     * that matches exactly one saved Pokémon. Returns its row and species name, or null.
     */
    fun markInGym(ctx: Context, oid: Int?, rememberedRow: Long?, nickname: String?): Pair<Long, String>? {
        val db = Db.get(ctx).writableDatabase
        val key = nickname?.let(Fuzzy::norm)
        val nickOf = { row: Long -> db.rawQuery("SELECT nickname FROM pokemon WHERE id = ?", arrayOf(row.toString())).use { c -> if (c.moveToFirst() && !c.isNull(0)) Fuzzy.norm(c.getString(0)) else null } }
        val id = oid?.let { o -> db.rawQuery("SELECT id FROM pokemon WHERE oid = ?", arrayOf(o.toString())).use { c -> if (c.moveToFirst()) c.getLong(0) else null } }
            ?: key?.takeIf { it.length >= 2 }?.let { k ->
                db.rawQuery("SELECT id, nickname FROM pokemon WHERE nickname IS NOT NULL AND gone_at IS NULL", null).use { c ->
                    val hits = buildList { while (c.moveToNext()) if (Fuzzy.norm(c.getString(1)) == k) add(c.getLong(0)) }
                    hits.singleOrNull()
                }
            }
            // The page open a moment ago, only if it's the same name (swiping on lands on another).
            ?: rememberedRow?.takeIf { key == null || nickOf(it) == key }
            ?: return null
        db.update("pokemon", ContentValues().apply { put("in_gym_since", System.currentTimeMillis()) }, "id = ? AND in_gym_since IS NULL", arrayOf(id.toString()))
        val species = db.rawQuery("SELECT species_id FROM pokemon WHERE id = ?", arrayOf(id.toString())).use { c -> if (c.moveToFirst()) c.getString(0) else "?" }
        return id to (app.overpoke.ui.Dex.all.firstOrNull { it.id == species }?.name ?: species)
    }

    /**
     * One-time cleanup of Pokémon saved twice because a weight/height was misread ("81" for
     * 0.81 kg) or a frame mixed two Pokémon: a copy without an OverPoke ID is merged into the
     * Pokémon it duplicates (same species and CP, and a matching or digit-dropped size, or the
     * same IVs, or the same size as a form of the same species); a copy whose size this species
     * can't have is removed. Pokémon with an OverPoke ID are never removed.
     */
    fun cleanupDuplicatesOnce(ctx: Context) {
        appContext = ctx.applicationContext  // names are made again here (they read the user's rules)
        val prefs = ctx.getSharedPreferences("overpoke", Context.MODE_PRIVATE)
        if (prefs.getInt("cleanup_version", 0) >= 4) {
            if (prefs.getInt("cleanup_version", 0) < 5) {
                mergeSameSize(Db.get(ctx).writableDatabase)
                prefs.edit().putInt("cleanup_version", 5).apply()
            }
            if (prefs.getInt("cleanup_version", 0) < 6) {
                FactsStore.removeGhostFriends(Db.get(ctx).writableDatabase)
                removeGymPageRows(Db.get(ctx).writableDatabase)
                undoTwins(Db.get(ctx).writableDatabase)
                prefs.edit().putInt("cleanup_version", 6).apply()
            }
            if (prefs.getInt("cleanup_version", 0) < 7) {
                val db = Db.get(ctx).writableDatabase
                FactsStore.removeGhostFriends(db)
                // A friend's page was once taken for the user's own: that "own name" is a friend's.
                db.execSQL("DELETE FROM trainer_stat WHERE key = 'name' AND value IN (SELECT trainer_name FROM friend WHERE gone_at IS NULL)")
                prefs.edit().putInt("cleanup_version", 7).apply()
            }
            if (prefs.getInt("cleanup_version", 0) < 8) {
                // When storage last lost Pokémon to a transfer: purpose searches count what was seen since.
                Db.get(ctx).writableDatabase.execSQL(
                    "INSERT OR IGNORE INTO counter (key, value, at) SELECT 'last_transfer', 0, MAX(gone_at) FROM pokemon WHERE gone_at IS NOT NULL HAVING MAX(gone_at) IS NOT NULL",
                )
                prefs.edit().putInt("cleanup_version", 8).apply()
            }
            if (prefs.getInt("cleanup_version", 0) < 9) {
                // The user confirmed (27 Nov 2026): the Pokémon not seen since the transfer of 26 Nov
                // 08:08 are gone. Any seen since then is left alone.
                val db = Db.get(ctx).writableDatabase
                db.execSQL(
                    """UPDATE pokemon SET gone_at = ? WHERE gone_at IS NULL AND id IN (384,383,411,400,404,409,635,341,441,478,13,784,789,859,363,182,972,1210,994,1045)
                       AND last_seen < (SELECT at FROM counter WHERE key = 'last_transfer')""",
                    arrayOf<Any>(System.currentTimeMillis()),
                )
                prefs.edit().putInt("cleanup_version", 9).apply()
            }
            return
        }
        if (prefs.getInt("cleanup_version", 0) < 4) {
            TagSync.tidyStoredNames(Db.get(ctx).writableDatabase)
            if (prefs.getInt("cleanup_version", 0) >= 3) { prefs.edit().putInt("cleanup_version", 4).apply(); return }
        }
        if (prefs.getInt("cleanup_version", 0) >= 3) return
        val db = Db.get(ctx).writableDatabase
        data class R(val id: Long, val species: String, val cp: Int, val w: String?, val h: String?, val oid: Int?, val iv: String?)
        val rows = db.rawQuery(
            "SELECT id, species_id, cp, weight, height, oid, CASE WHEN iv_atk IS NULL THEN NULL ELSE iv_atk || '/' || iv_def || '/' || iv_sta END FROM pokemon WHERE gone_at IS NULL ORDER BY id",
            null,
        ).use { c -> buildList { while (c.moveToNext()) add(R(c.getLong(0), c.getString(1), c.getInt(2), c.getString(3), c.getString(4), if (c.isNull(5)) null else c.getInt(5), c.getString(6))) } }
        val named = rows.filter { it.oid != null }
        val similar = { a: String?, b: String? -> a != null && b != null && (a == b || a.endsWith(b) || b.endsWith(a)) }
        val eq = { a: String?, b: String? -> a != null && a == b }
        val twinIn = { r: R, pool: List<R> ->
            pool.firstOrNull { n ->
                n.id != r.id && (
                    // Same species and CP, size matching (or a digit dropped) or the same IVs.
                    (n.cp == r.cp && n.species == r.species && (similar(n.w, r.w) || similar(n.h, r.h) || (n.iv != null && n.iv == r.iv))) ||
                        // Same CP and the identical weight: the same Pokémon read as another species or form.
                        (n.cp == r.cp && eq(n.w, r.w) && (eq(n.h, r.h) || n.h == null || r.h == null)) ||
                        // CP covered (0): same species with a matching weight or height.
                        (r.cp == 0 && n.species == r.species && (eq(n.w, r.w) || eq(n.h, r.h))) ||
                        // Seen only on a storage card ("Dugtrio"), and a regional form of it with
                        // the same CP is named: that's the one (Alolan Dugtrio).
                        (r.w == null && r.h == null && n.oid != null && n.cp == r.cp && n.species != r.species && n.species in forms(r.species))
                    )
            }
        }
        val gone = HashSet<Long>()
        var merged = 0
        var removed = 0
        db.beginTransaction()
        try {
            for (r in rows.filter { it.oid == null }) {
                val twin = twinIn(r, named) ?: twinIn(r, rows.filter { it.oid == null && it.id < r.id && it.id !in gone })
                val impossible = !NativeCore.sizePlausible(r.species, r.w ?: "", r.h ?: "")
                if (twin == null && !impossible) continue
                if (twin != null) db.execSQL("INSERT OR IGNORE INTO pokemon_tag (pokemon_id, tag) SELECT ?, tag FROM pokemon_tag WHERE pokemon_id = ?", arrayOf(twin.id, r.id))
                db.delete("pokemon_tag", "pokemon_id = ?", arrayOf(r.id.toString()))
                db.delete("pokemon_event", "pokemon_id = ?", arrayOf(r.id.toString()))
                db.delete("pokemon", "id = ?", arrayOf(r.id.toString()))
                gone += r.id
                if (twin != null) merged++ else removed++
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        prefs.edit().putInt("cleanup_version", 4).apply()
        if (merged + removed > 0) app.overpoke.capture.ActivityLog.add("Cleanup: $merged duplicate(s) merged, $removed misread copies removed")
    }

    /** Regional-form suffixes in species ids (not "_" in general: mr_mime ≠ mr_rime). */
    private val REGIONAL = listOf("_alolan", "_galarian", "_hisuian", "_paldean", "_aqua", "_blaze", "_combat")

    /** "raichu_alolan" → "raichu", "wooper_paldean" → "wooper", "mr_rime" → "mr_rime". */
    private fun formBase(id: String): String =
        id.removeSuffix("_shadow").let { s -> REGIONAL.firstOrNull { s.endsWith(it) }?.let { s.removeSuffix(it) } ?: s }

    /** The species and all its regional forms. */
    fun forms(id: String): List<String> = formBase(id).let { b -> listOf(b) + REGIONAL.map { b + it } }

    /** naming::flag::LEGENDARY: a legendary or mythical species. */
    private const val LEGENDARY_FLAG = 32
    private const val SHADOW_FLAG = 2
    private const val PURIFIED_FLAG = 4
    private const val STATUS_BITS = 1 or SHADOW_FLAG or PURIFIED_FLAG  // lucky, shadow, purified

    private fun storedFlags(db: android.database.sqlite.SQLiteDatabase, id: Long): Int =
        db.rawQuery("SELECT COALESCE(flags, 0) FROM pokemon WHERE id = ?", arrayOf(id.toString())).use { c -> if (c.moveToFirst()) c.getInt(0) else 0 }

    /** Lucky, shadow and purified once seen are kept: later frames may not show them. */
    private fun rememberStatus(db: android.database.sqlite.SQLiteDatabase, id: Long, scan: JSONObject) {
        val seen = (if (scan.optBoolean("lucky")) 1 else 0) or (if (scan.optBoolean("shadow")) SHADOW_FLAG else 0) or (if (scan.optBoolean("purified")) PURIFIED_FLAG else 0)
        if (seen == 0) return
        val before = storedFlags(db, id)
        var after = before or seen
        if (seen and PURIFIED_FLAG != 0) after = after and SHADOW_FLAG.inv()
        if (after != before) db.update("pokemon", ContentValues().apply { put("flags", after) }, "id = ?", arrayOf(id.toString()))
    }

    /**
     * Once: an entry without an OverPoke ID that has the exact weight of a named one of the same
     * species, and the same height (a height read without its decimal point, "47" for 0.47 m,
     * counts as the same): the same Pokémon, read twice. Its tags and CP go to the named one.
     */
    private fun mergeSameSize(db: android.database.sqlite.SQLiteDatabase) {
        val pairs = db.rawQuery(
            """SELECT k.id, x.id, x.cp FROM pokemon k JOIN pokemon x
                 ON k.species_id = x.species_id AND k.weight = x.weight AND k.id != x.id
               WHERE k.oid IS NOT NULL AND x.oid IS NULL AND k.gone_at IS NULL AND x.gone_at IS NULL
                 AND (CASE WHEN CAST(k.height AS REAL) >= 10 THEN CAST(k.height AS REAL) / 100 ELSE CAST(k.height AS REAL) END)
                   = (CASE WHEN CAST(x.height AS REAL) >= 10 THEN CAST(x.height AS REAL) / 100 ELSE CAST(x.height AS REAL) END)""",
            null,
        ).use { c -> buildList { while (c.moveToNext()) add(Triple(c.getLong(0), c.getLong(1), c.getInt(2))) } }
        for ((keep, extra, cp) in pairs) {
            db.execSQL("INSERT OR IGNORE INTO pokemon_tag (pokemon_id, tag) SELECT ?, tag FROM pokemon_tag WHERE pokemon_id = ?", arrayOf<Any>(keep, extra))
            if (cp > 0) db.execSQL("UPDATE pokemon SET cp = ? WHERE id = ? AND cp = 0", arrayOf<Any>(cp, keep))
            db.execSQL("UPDATE pokemon SET height = CAST(height AS REAL) / 100 WHERE id = ? AND CAST(height AS REAL) >= 10", arrayOf<Any>(keep))
            db.delete("pokemon_tag", "pokemon_id = ?", arrayOf(extra.toString()))
            db.delete("pokemon_event", "pokemon_id = ?", arrayOf(extra.toString()))
            db.delete("pokemon", "id = ?", arrayOf(extra.toString()))
        }
        if (pairs.isNotEmpty()) app.overpoke.capture.ActivityLog.add("${pairs.size} Pokémon read twice (same size) merged")

        undoTwins(db)
    }

    /**
     * Two named Pokémon of one species with the very same weight (and height, where both were
     * read): one of them took the other's page when a name was pasted onto the wrong Pokémon.
     * The one whose CP changed last (to the shared CP) is put back to its CP before that, its
     * size and pattern unknown until its page is read again, and its name made again.
     */
    private fun undoTwins(db: android.database.sqlite.SQLiteDatabase) {
        val twins = db.rawQuery(
            """SELECT a.id, b.id FROM pokemon a JOIN pokemon b ON a.species_id = b.species_id AND a.weight = b.weight AND a.id < b.id
                 AND (a.height = b.height OR a.height IS NULL OR b.height IS NULL)
               WHERE a.gone_at IS NULL AND b.gone_at IS NULL AND a.oid IS NOT NULL AND b.oid IS NOT NULL""",
            null,
        ).use { c -> buildList { while (c.moveToNext()) add(c.getLong(0) to c.getLong(1)) } }
        for ((a, b) in twins) {
            val last = db.rawQuery(
                "SELECT pokemon_id, detail FROM pokemon_event WHERE pokemon_id IN (?, ?) AND kind = 'cp_changed' ORDER BY at DESC LIMIT 1",
                arrayOf(a.toString(), b.toString()),
            ).use { c -> if (c.moveToFirst()) c.getLong(0) to c.getString(1) else null } ?: continue
            val (from, to) = last.second.split("→").map { it.trim().toIntOrNull() }.let { (it.getOrNull(0) ?: continue) to (it.getOrNull(1) ?: continue) }
            val cpNow = db.rawQuery("SELECT cp FROM pokemon WHERE id = ?", arrayOf(last.first.toString())).use { c -> c.moveToFirst(); c.getInt(0) }
            if (cpNow != to && cpNow != from) continue
            db.execSQL("UPDATE pokemon SET cp = ?, weight = NULL, height = NULL, pattern = NULL WHERE id = ?", arrayOf<Any>(from, last.first))
            rebuildName(db, last.first)
            app.overpoke.capture.ActivityLog.add("Pokémon #${last.first} had taken another's page (a name pasted onto the wrong one): back to CP $from")
        }
    }

    /**
     * Once: entries made from a gym defender's page read as a normal one (the appraisal intro
     * dimmed its gym panel): the CP left after time in the gym, no size, no OverPoke ID, only an
     * IV range. The Pokémon itself is saved properly when it's back from the gym.
     */
    private fun removeGymPageRows(db: android.database.sqlite.SQLiteDatabase) {
        val ids = db.rawQuery(
            """SELECT id FROM pokemon WHERE gone_at IS NULL AND oid IS NULL AND weight IS NULL AND height IS NULL
                 AND iv_exact = 0 AND iv_min_pct IS NOT NULL AND nickname IS NULL""",
            null,
        ).use { c -> buildList { while (c.moveToNext()) add(c.getLong(0)) } }
        for (id in ids) {
            db.delete("pokemon_tag", "pokemon_id = ?", arrayOf(id.toString()))
            db.delete("pokemon_event", "pokemon_id = ?", arrayOf(id.toString()))
            db.delete("pokemon", "id = ?", arrayOf(id.toString()))
        }
        if (ids.isNotEmpty()) app.overpoke.capture.ActivityLog.add("${ids.size} Pokémon read from a gym page (gym CP) removed: saved properly once back")
    }

    private fun purposeOf(db: android.database.sqlite.SQLiteDatabase, id: Long): String? =
        db.rawQuery("SELECT purpose FROM pokemon WHERE id = ?", arrayOf(id.toString())).use { c -> if (c.moveToFirst()) c.getString(0) else null }

    /**
     * An OverPoke name as it should be typed: OCR reads 0 as O (and 1 as I/L) in the ID, the
     * IVs and the check character, where those letters never occur. The info part is left as
     * read (it has letters: L lucky, pattern codes like MO).
     */
    fun canonicalName(nick: String): String {
        val t = nick.trim().replace(" ", "")
        if (t.length < 9) return t
        val fixed = t.substring(2, 9).uppercase().map { when (it) { 'O' -> '0'; 'I', 'L' -> '1'; else -> it } }.joinToString("")
        return t.substring(0, 2).uppercase() + fixed + t.substring(9)
    }
    private const val PATTERN_KEEP_FLAG = 64
    private const val PATTERN_SHIFT = 8
    private const val PATTERN_UNKNOWN = 21
    private const val PATTERN_BITS = (0x1F shl PATTERN_SHIFT) or PATTERN_KEEP_FLAG
    private val PATTERN_SPECIES = listOf("scatterbug", "spewpa")

    private fun storedPattern(db: android.database.sqlite.SQLiteDatabase, id: Long): Int? =
        db.rawQuery("SELECT pattern FROM pokemon WHERE id = ?", arrayOf(id.toString()))
            .use { c -> if (c.moveToFirst() && !c.isNull(0)) c.getInt(0) else null }

    /**
     * The Vivillon pattern of a Scatterbug/Spewpa from the icon above its Evolve button. A
     * Pokémon the user named after its pattern ("Modern") teaches OverPoke that icon. Returns the
     * row's pattern (1–20, or 21 = an icon like none learned: a pattern the user doesn't have).
     */
    private fun applyPattern(db: android.database.sqlite.SQLiteDatabase, id: Long, scan: JSONObject, now: Long): Int? {
        val stored = storedPattern(db, id)
        val fp = scan.optJSONArray("patternFp") ?: return stored
        val named = if (scan.isNull("patternNamed")) -1 else scan.optInt("patternNamed", -1)
        val learned = { only: Int? ->
            val rows = db.rawQuery(
                "SELECT pattern, fp FROM vivillon_icon" + (only?.let { " WHERE pattern = $it" } ?: ""), null,
            ).use { c -> buildList { while (c.moveToNext()) add("[${c.getInt(0)},${c.getString(1)}]") } }
            rows.joinToString(",", "[", "]")
        }
        if (named >= 0 && NativeCore.classifyPattern(fp.toString(), learned(named)) != named) {
            // Not yet recognised as its pattern: learn this icon (a few per pattern, newest kept).
            db.insert("vivillon_icon", null, ContentValues().apply {
                put("pattern", named); put("fp", fp.toString()); put("learned_at", now)
            })
            db.execSQL(
                "DELETE FROM vivillon_icon WHERE pattern = ? AND id NOT IN (SELECT id FROM vivillon_icon WHERE pattern = ? ORDER BY learned_at DESC LIMIT 3)",
                arrayOf<Any>(named, named),
            )
            app.overpoke.capture.ActivityLog.add("learned the ${Vivillon.NAMES[named]} pattern icon")
        }
        val p = if (named >= 0) named else NativeCore.classifyPattern(fp.toString(), learned(null))
        val value = when {
            p >= 0 -> p + 1
            // Unlike every learned icon: only on a still page (not one fading in), and never in
            // place of a pattern already known.
            !scan.optBoolean("stable", true) || stored in 1..20 -> return stored
            else -> PATTERN_UNKNOWN
        }
        if (value != stored) {
            db.update("pokemon", ContentValues().apply { put("pattern", value) }, "id = ?", arrayOf(id.toString()))
            // Which one of the pattern the collection keeps may have changed: rename the others.
            val others = db.rawQuery(
                "SELECT id FROM pokemon WHERE pattern IN (?, ?) AND id != ? AND gone_at IS NULL", arrayOf(value.toString(), (stored ?: -1).toString(), id.toString()),
            ).use { c -> buildList { while (c.moveToNext()) add(c.getLong(0)) } }
            others.forEach { rebuildName(db, it) }
        }
        return value
    }

    /** Pattern bits for the name, and "keep" for the only one of its pattern (or an unknown one). */
    private fun patternFlags(db: android.database.sqlite.SQLiteDatabase, id: Long): Int {
        val p = storedPattern(db, id) ?: return 0
        val marks = PATTERN_SPECIES.joinToString { "?" }
        // The collection keeps one of each pattern: a non-shiny one (a shiny is kept anyway),
        // the oldest saved first.
        val keeper = if (p == PATTERN_UNKNOWN) id else db.rawQuery(
            """SELECT id FROM pokemon WHERE pattern = ? AND gone_at IS NULL AND species_id IN ($marks)
               ORDER BY (COALESCE(flags, 0) & 8) != 0 OR EXISTS (SELECT 1 FROM pokemon_tag t WHERE t.pokemon_id = pokemon.id AND lower(t.tag) LIKE '%shiny%'), id LIMIT 1""",
            (listOf(p.toString()) + PATTERN_SPECIES).toTypedArray(),
        ).use { c -> if (c.moveToFirst()) c.getLong(0) else id }
        return (p shl PATTERN_SHIFT) or (if (keeper == id) PATTERN_KEEP_FLAG else 0)
    }

    /** Make the suggested name again from what's saved (after its pattern became known). */
    private fun rebuildName(db: android.database.sqlite.SQLiteDatabase, id: Long) {
        db.rawQuery(
            "SELECT oid, iv_atk, iv_def, iv_sta, COALESCE(great_rank, 0), COALESCE(ultra_rank, 0), COALESCE(flags, 0) FROM pokemon WHERE id = ? AND iv_exact = 1 AND oid IS NOT NULL",
            arrayOf(id.toString()),
        ).use { c ->
            if (!c.moveToFirst()) return
            val flags = (c.getInt(6) and PATTERN_BITS.inv()) or patternFlags(db, id)
            db.update("pokemon", ContentValues().apply { put("flags", flags) }, "id = ?", arrayOf(id.toString()))
            buildName(db, id, c.getInt(0), c.getInt(1), c.getInt(2), c.getInt(3), c.getInt(4), c.getInt(5), flags)
        }
    }

    /**
     * Once per rule change: rebuild suggested names so Pokémon named before it get the new
     * purpose (e.g. a 69% Mew: XX → CC). They then show under "Needs new name".
     */
    fun applyRuleUpdateOnce(ctx: Context) {
        appContext = ctx.applicationContext
        val prefs = ctx.getSharedPreferences("overpoke", Context.MODE_PRIVATE)
        if (prefs.getInt("rules_version", 0) < 1) {
            val n = reapplyRules(ctx)
            prefs.edit().putInt("rules_version", 1).apply()
            if (n > 0) app.overpoke.capture.ActivityLog.add("Legendary/mythical Pokémon are kept as CC now: $n need a new name (Collection → Needs new name)")
        }
        if (prefs.getInt("rules_version", 0) < 2) {
            adoptUndecidedNames(ctx)
            prefs.edit().putInt("rules_version", 2).apply()
        }
        if (prefs.getInt("rules_version", 0) < 3) {
            adoptEditedNames(ctx)
            prefs.edit().putInt("rules_version", 3).apply()
        }
    }

    /**
     * Once: Pokémon carrying a valid QQ name that OverPoke filed under another purpose it chose
     * itself (not one the user picked). Undecided is the user's call: QQ is kept.
     */
    /**
     * Once: a purpose the user set by editing a name, then edited again in the game (QQ → XX)
     * while OverPoke kept the first edit: the name on the Pokémon wins.
     */
    private fun adoptEditedNames(ctx: Context) {
        val db = Db.get(ctx).writableDatabase
        val rows = db.rawQuery(
            "SELECT id, nickname, oid, purpose FROM pokemon WHERE gone_at IS NULL AND purpose_locked = 1 AND oid IS NOT NULL AND nickname IS NOT NULL", null,
        ).use { c -> buildList { while (c.moveToNext()) add(listOf(c.getLong(0), c.getString(1), c.getInt(2), c.getString(3))) } }
        var n = 0
        for ((id, nick, oid, purpose) in rows) {
            val parsed = NativeCore.parseName(nick as String).takeIf { it != "null" }?.let(::JSONObject) ?: continue
            val letter = parsed.optString("purpose")
            if (parsed.optInt("oid", -1) != oid || letter == purpose) continue
            db.update("pokemon", ContentValues().apply {
                put("purpose", letter); put("suggested_name", canonicalName(nick))
            }, "id = ?", arrayOf(id.toString()))
            n++
        }
        if (n > 0) app.overpoke.capture.ActivityLog.add("$n Pokémon renamed by hand again in the game now have that purpose in OverPoke too")
    }

    private fun adoptUndecidedNames(ctx: Context) {
        val db = Db.get(ctx).writableDatabase
        val rows = db.rawQuery(
            "SELECT id, nickname, oid FROM pokemon WHERE gone_at IS NULL AND purpose_locked = 0 AND purpose != 'Q' AND oid IS NOT NULL AND nickname LIKE 'QQ%'", null,
        ).use { c -> buildList { while (c.moveToNext()) add(Triple(c.getLong(0), c.getString(1), c.getInt(2))) } }
        var n = 0
        for ((id, nick, oid) in rows) {
            val parsed = NativeCore.parseName(nick).takeIf { it != "null" }?.let(::JSONObject) ?: continue
            if (parsed.optString("purpose") != "Q" || parsed.optInt("oid", -1) != oid) continue
            db.update("pokemon", ContentValues().apply {
                put("purpose", "Q"); put("purpose_locked", 1); put("suggested_name", canonicalName(nick))
            }, "id = ?", arrayOf(id.toString()))
            n++
        }
        if (n > 0) app.overpoke.capture.ActivityLog.add("$n Pokémon named QQ… in the game are now Undecided in OverPoke too")
    }

    private fun byOid(db: android.database.sqlite.SQLiteDatabase, oid: Int, species: String): Pair<Long, Int>? =
        db.rawQuery("SELECT id, cp FROM pokemon WHERE oid = ? AND (species_id = ? OR species_id = '$UNKNOWN_SPECIES')", arrayOf(oid.toString(), species))
            .use { c -> if (c.moveToFirst()) c.getLong(0) to c.getInt(1) else null }

    /** The Pokémon's OverPoke ID: keep it, adopt the one read from its nickname, or assign the next free one. */
    private fun ensureOid(db: android.database.sqlite.SQLiteDatabase, id: Long, scanned: Int?): Int {
        db.rawQuery("SELECT oid FROM pokemon WHERE id = ?", arrayOf(id.toString())).use { c ->
            if (c.moveToFirst() && !c.isNull(0)) return c.getInt(0)
        }
        val free = { oid: Int -> db.rawQuery("SELECT 1 FROM pokemon WHERE oid = ?", arrayOf(oid.toString())).use { !it.moveToFirst() } }
        val oid = scanned?.takeIf(free)
            ?: db.rawQuery("SELECT COALESCE(MAX(oid), -1) + 1 FROM pokemon", null).use { c -> c.moveToFirst(); c.getInt(0) }
        db.update("pokemon", ContentValues().apply { put("oid", oid) }, "id = ?", arrayOf(id.toString()))
        return oid
    }

    /** Build the suggested nickname and remember it (and its purpose) on the row. */
    private fun suggest(db: android.database.sqlite.SQLiteDatabase, id: Long, oid: Int, best: JSONObject, scan: JSONObject): Pair<String, String> {
        val iv = best.getJSONArray("iv")
        val pvp = scan.optJSONObject("pvp")
        val rank = { league: String -> pvp?.optJSONObject(league)?.optInt("rank", 0) ?: 0 }
        // The appraisal panel hides the tags: then the saved ones count (else a shiny's S would
        // come and go between frames).
        val tags = if (scan.optBoolean("tagsRead", true)) scan.getJSONArray("tags").let { t -> List(t.length()) { t.getString(it).lowercase() } }
        else db.rawQuery("SELECT tag FROM pokemon_tag WHERE pokemon_id = ?", arrayOf(id.toString())).use { c -> buildList { while (c.moveToNext()) add(c.getString(0).lowercase()) } }
        var flags = 0
        if (scan.optBoolean("lucky")) flags = flags or 1
        if (scan.optBoolean("shadow")) flags = flags or 2
        if (scan.optBoolean("purified")) flags = flags or 4
        if (tags.any { "shiny" in it }) flags = flags or 8
        if (tags.any { "event" in it }) flags = flags or 16
        // Legendary / mythical by the Pokédex (not the user's own "Legendary" tag).
        if (scan.optBoolean("legendary")) flags = flags or LEGENDARY_FLAG
        // Lucky / shadow / purified seen on an earlier frame (the appraisal panel hides the PURIFY
        // button and the costs they're read from).
        flags = flags or (storedFlags(db, id) and STATUS_BITS)
        if (flags and PURIFIED_FLAG != 0) flags = flags and SHADOW_FLAG.inv()
        flags = flags or patternFlags(db, id)
        db.update("pokemon", ContentValues().apply {
            put("great_rank", rank("great")); put("ultra_rank", rank("ultra")); put("flags", flags)
        }, "id = ?", arrayOf(id.toString()))
        val s = buildName(db, id, oid, iv.getInt(0), iv.getInt(1), iv.getInt(2), rank("great"), rank("ultra"), flags)
        return s.getString("name") to s.getString("purposeName")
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
        // The height misread or unreadable: same species and CP plus the same weight (to the gram).
        // Never the height alone: small Pokémon share heights (two Scatterbugs CP 196 at 0.31 m).
        if (cp > 0 && weight != null) {
            one(
                "SELECT id, cp FROM pokemon WHERE species_id = ? AND cp = ? AND gone_at IS NULL AND weight = ? ORDER BY oid IS NULL LIMIT 1",
                arrayOf(species, cp.toString(), weight),
            )?.let { return it }
        }
        // A card first seen in the storage grid (species + CP, no fingerprint yet): upgrade it.
        // (Any regional form: a storage card only says "Dugtrio", the page says Alolan.)
        val fs = forms(species)
        one(
            "SELECT id, cp FROM pokemon WHERE species_id IN (${fs.joinToString { "?" }}) AND cp = ? AND weight IS NULL AND gone_at IS NULL LIMIT 1",
            (fs + cp.toString()).toTypedArray(),
        )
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
