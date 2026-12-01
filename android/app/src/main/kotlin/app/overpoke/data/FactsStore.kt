package app.overpoke.data

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import org.json.JSONArray
import org.json.JSONObject

/** Saves tracker facts (from the Rust screen readers) into the local database. */
object FactsStore {

    /** Returns how many facts were saved (for the overlay bubble). */
    fun save(ctx: Context, facts: JSONArray): Int {
        if (facts.length() == 0) return 0
        val db = Db.get(ctx).writableDatabase
        val now = System.currentTimeMillis()
        val eggs = mutableListOf<JSONObject>()
        db.beginTransaction()
        try {
            // A storage search for one tag: the cards shown are the Pokémon that have it.
            val searchFact = (0 until facts.length()).map { facts.getJSONObject(it) }.firstOrNull { it.getString("kind") == "search" }
            val searchTag = searchFact?.let { TagSync.searchedTag(db, it.getString("query")) }
            searchFact?.let { TransferWatch.onSearch(it.getString("query"), it.getInt("results")) }
            val cards = mutableListOf<Long>()
            for (i in 0 until facts.length()) {
                val f = facts.getJSONObject(i)
                when (f.getString("kind")) {
                    "counter" -> counter(db, f.getString("key"), f.getInt("value"), f.optIntOrNull("max"), now)
                    "tag" -> f.getString("tag").let { t ->
                        counter(db, if (TagSync.isFavorites(t)) "favorites" else "tag:" + TagSync.canonical(db, t), f.getInt("count"), null, now)
                    }
                    "tagList" -> f.getJSONArray("tags").let { t -> TagSync.onTagList(db, List(t.length()) { t.getString(it) }, f.optBoolean("sheet"), now, f.optBoolean("end")) }
                    "tagDelete" -> TagSync.onDeleteAsked(db, f.getString("tag"), now)
                    "stat" -> {
                        db.insertWithOnConflict("trainer_stat", null, ContentValues().apply {
                            put("key", f.getString("key")); put("value", f.getString("value")); put("at", now)
                        }, SQLiteDatabase.CONFLICT_REPLACE)
                        // The user's own name: they're not their own friend.
                        if (f.getString("key") == "name") notAFriend(db, f.getString("value"))
                    }
                    "item" -> db.insertWithOnConflict("item_count", null, ContentValues().apply {
                        // One snapshot per minute is plenty for usage graphs.
                        put("at", now / 60_000 * 60_000); put("item", f.getString("name")); put("count", f.getInt("count"))
                    }, SQLiteDatabase.CONFLICT_REPLACE)
                    "friend" -> if (mayBeTrainer(f.getString("name")) && seenTwice(db, f.getString("name"), now)) friend(db, f.getString("name"), now, ContentValues().apply {
                        f.optStringOrNull("nickname")?.let { put("nickname", it) }
                        f.optStringOrNull("status")?.let(::cleanStatus)?.let { put("status", it) }
                        put("gift_waiting", f.optBoolean("giftWaiting"))
                    })
                    "friendProfile" -> if (mayBeTrainer(f.getString("name"))) {
                        val id = friend(db, f.getString("name"), now, ContentValues().apply {
                            f.optStringOrNull("nickname")?.let { put("nickname", it) }
                            f.optIntOrNull("level")?.let { put("level", it) }
                            if (!f.isNull("xp")) put("xp", f.getLong("xp"))
                        })
                        if (f.optBoolean("giftSent")) giftSent(db, id, now)
                    }
                    "giftOpened" -> giftOpened(db, f, now)
                    "gridCard" -> gridCard(db, f, now, searchTag)?.let { id ->
                        cards += id
                        if (f.has("selected")) TransferWatch.onCard(id, f.getBoolean("selected"))
                    }
                    "selectMode" -> TransferWatch.onSelectMode(f.optIntOrNull("selected"))
                    "gymBadge" -> gymBadge(db, f, now)
                    "gymName" -> gymName(db, f, now)
                    "buddy" -> buddy(db, f, now)
                    "battleParty" -> battleParty(db, f, now)
                    "medal" -> medal(db, f, now)
                    "gymDefenders" -> gymDefenders(db, f, now)
                    "egg" -> eggs += f
                    "eggDetail" -> eggDetail(db, f, now)
                }
            }
            if (eggs.isNotEmpty()) eggGrid(db, eggs, now)
            // A search for one species: once every result has been seen, saved Pokémon of that
            // species whose CP isn't among them no longer exist.
            if (searchFact != null && searchTag == null) {
                val cps = (0 until facts.length()).map { facts.getJSONObject(it) }.filter { it.getString("kind") == "gridCard" }.map { it.getInt("cp") }.filter { it > 0 }
                SpeciesSweep.onSearch(db, searchFact.getString("query"), searchFact.getInt("results"), cps, now)
                // Every card identified, also those whose name was misread (matched by CP and name).
                SpeciesSweep.onNameSearch(db, searchFact.getString("query"), searchFact.getInt("results"), cards, now)
            }
            (0 until facts.length()).map { facts.getJSONObject(it) }
                .firstOrNull { it.getString("kind") == "counter" && it.getString("key") == "storage" }
                ?.let { SpeciesSweep.onStorageCount(db, it.getInt("value"), now) }
            // Storage in normal mode (cards shown, not selecting): a waiting transfer went through.
            val kinds = (0 until facts.length()).map { facts.getJSONObject(it).getString("kind") }
            if ("gridCard" in kinds && "selectMode" !in kinds) {
                if (TransferWatch.waiting()) TransferWatch.onDone(db, now, searchFact?.let { it.getString("query") to it.getInt("results") }) else TransferWatch.onNormalMode()
            }
            if ((0 until facts.length()).any { facts.getJSONObject(it).getString("kind").startsWith("friend") }) mergeCutNames(db)
            if (searchTag != null) TagSync.onSearch(db, searchTag, searchFact.getInt("results"), cards, now)
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        return facts.length()
    }

    private fun notAFriend(db: SQLiteDatabase, name: String) {
        val n = db.delete("friend", "trainer_name = ?", arrayOf(name))
        db.delete("trainer_stat", "key LIKE ?", arrayOf("friend:$name:%"))
        if (n > 0) app.overpoke.capture.ActivityLog.add("Removed $name from friends (that's you)")
    }

    private fun counter(db: SQLiteDatabase, key: String, value: Int, max: Int?, now: Long) {
        db.insertWithOnConflict("counter", null, ContentValues().apply {
            put("key", key); put("value", value); max?.let { put("max", it) }; put("at", now)
        }, SQLiteDatabase.CONFLICT_REPLACE)
    }

    /** Upsert a friend by trainer name; returns the row id. */
    private fun friend(db: SQLiteDatabase, name: String, now: Long, cv: ContentValues): Long {
        cv.put("last_seen", now)
        cv.putNull("gone_at")
        val id = findFriend(db, name) ?: cv.getAsString("nickname")?.let { nicknameTwin(db, name, it) }
        if (id != null) {
            // Trainer names are ASCII letters/digits: a clean reading replaces a garbled one.
            val stored = db.rawQuery("SELECT trainer_name FROM friend WHERE id = ?", arrayOf(id.toString()))
                .use { c -> if (c.moveToFirst()) c.getString(0) else name }
            if (stored != name && isClean(name) && (!isClean(stored) || (name.length > stored.length && name.startsWith(stored, ignoreCase = true)))) cv.put("trainer_name", name)
            db.updateWithOnConflict("friend", cv, "id = ?", arrayOf(id.toString()), SQLiteDatabase.CONFLICT_IGNORE)
            return id
        }
        cv.put("trainer_name", name)
        cv.put("first_seen", now)
        // The "friends since" date is only known approximately: the first day OverPoke saw them.
        cv.put("friends_since", java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).format(java.util.Date(now)))
        return db.insertOrThrow("friend", null, cv)
    }

    /**
     * Trainer names are unique, but OCR misreads a character now and then ("Trainer8x" vs
     * "Trainer8×"). Exact match first, then the closest name within a small edit distance.
     */
    /** Names read in the friend list that aren't saved yet: first frame they were seen in. */
    private val unconfirmed = mutableMapOf<String, Long>()

    /**
     * A friend list row half hidden at the edge, or blurred while scrolling, reads as a name
     * nobody has ("teSmith", "Akshay2X"). A real row stays on screen for several frames: a new
     * name is saved once a later frame shows it too.
     */
    private fun seenTwice(db: SQLiteDatabase, name: String, now: Long): Boolean {
        if (findFriend(db, name) != null) return true
        val first = unconfirmed[name]
        if (first != null && now > first && now - first < 120_000) { unconfirmed.remove(name); return true }
        if (unconfirmed.size > 200) unconfirmed.clear()
        unconfirmed[name] = now
        return false
    }

    /**
     * Once: friends saved from a single frame (before names needed a second look) whose name is
     * a cut or blurred reading of another friend's: the end of it ("teSmith" for JonteSmith) or
     * the same first six letters and then different ("Raikagen" for Raikagemaru).
     */
    fun removeGhostFriends(db: SQLiteDatabase) {
        val rows = db.rawQuery(
            "SELECT id, trainer_name, last_seen - first_seen, level, nickname FROM friend WHERE gone_at IS NULL", null,
        ).use { c -> buildList { while (c.moveToNext()) add(listOf(c.getLong(0), c.getString(1), c.getLong(2), if (c.isNull(3)) null else c.getInt(3), c.getString(4))) } }
        for (r in rows) {
            val (id, name, span, level) = r
            if ((span as Long) >= 1000 || level != null) continue
            val n = (name as String).lowercase()
            val gifts = db.rawQuery("SELECT 1 FROM gift WHERE friend_id = ? LIMIT 1", arrayOf(id.toString())).use { it.moveToFirst() }
            if (gifts) continue
            val of = rows.firstOrNull { o ->
                val m = (o[1] as String).lowercase()
                o[0] != id && m != n && ((m.length > n.length && n.length >= 5 && m.endsWith(n)) || (n.length >= 6 && m.length >= 6 && m.take(6) == n.take(6) && (o[2] as Long) >= 1000) ||
                    (r[4] != null && o[4] == r[4] && n.length >= 5 && m.take(5) == n.take(5) && (o[2] as Long) >= 1000))
            } ?: continue
            db.delete("friend", "id = ?", arrayOf(id.toString()))
            app.overpoke.capture.ActivityLog.add("Friends: \"$name\" was a misreading of \"${of[1]}\", removed")
        }
    }

    /**
     * The friend a misread name belongs to, by the nickname the user gave them: same nickname and
     * the same first five letters ("kekuchir" for kekuchinski, both "20261221"). Two friends may
     * share a nickname (a date), so only one match counts.
     */
    private fun nicknameTwin(db: SQLiteDatabase, name: String, nickname: String): Long? {
        val key = Fuzzy.norm(name)
        if (key.length < 5) return null
        return db.rawQuery("SELECT id, trainer_name FROM friend WHERE nickname = ? AND gone_at IS NULL", arrayOf(nickname)).use { c ->
            buildList { while (c.moveToNext()) if (Fuzzy.norm(c.getString(1)).take(5) == key.take(5)) add(c.getLong(0)) }
        }.singleOrNull()
    }

    private fun findFriend(db: SQLiteDatabase, name: String): Long? {
        db.rawQuery("SELECT id FROM friend WHERE trainer_name = ?", arrayOf(name)).use { c ->
            if (c.moveToFirst()) return c.getLong(0)
        }
        val key = Fuzzy.norm(name)
        // Cut short at the end of the row ("Oathbre" → "Oathbreather").
        if (key.length >= 5) {
            db.rawQuery("SELECT id, trainer_name FROM friend", null).use { c ->
                while (c.moveToNext()) {
                    val other = Fuzzy.norm(c.getString(1))
                    if (other.length != key.length && (other.startsWith(key) || key.startsWith(other)) && minOf(other.length, key.length) >= 5) return c.getLong(0)
                }
            }
        }
        val allowed = if (key.length >= 8) 2 else 1
        return db.rawQuery("SELECT id, trainer_name FROM friend", null).use { c ->
            var best: Pair<Long, Int>? = null
            while (c.moveToNext()) {
                val d = Fuzzy.distance(key, Fuzzy.norm(c.getString(1)), allowed)
                if (d <= allowed && (best == null || d < best.second)) best = c.getLong(0) to d
            }
            best?.first
        }
    }

    /** Friends-list status lines; anything else is an OCR mix-up ("2+ days agd", "2+4"). */
    private fun cleanStatus(s: String): String? {
        val t = s.trim().replace(Regex("ag[do0]$"), "ago")
        return t.takeIf { Regex("(?i)^(online|today|yesterday|\\d+\\+? days? ago)$").matches(it) }
    }

    /**
     * A name read cut short ("Oathbre" for "Oathbreather") became a second friend. Fold any friend
     * whose name is the start of another's (5+ characters) into the longer one, gifts included.
     */
    private fun mergeCutNames(db: SQLiteDatabase) {
        // Saved statuses from before the check ("2+ days agd", "2+4"): fix or clear them.
        db.rawQuery("SELECT id, status FROM friend WHERE status IS NOT NULL", null).use { c ->
            while (c.moveToNext()) {
                val fixed = cleanStatus(c.getString(1))
                if (fixed != c.getString(1)) db.update("friend", ContentValues().apply { if (fixed == null) putNull("status") else put("status", fixed) }, "id = ?", arrayOf(c.getLong(0).toString()))
            }
        }
        // Lines read as friends before names were checked ("SEND GIFT", a quest): not friends.
        db.rawQuery("SELECT id, trainer_name FROM friend", null).use { c ->
            buildList { while (c.moveToNext()) if (!mayBeTrainer(c.getString(1))) add(c.getLong(0) to c.getString(1)) }
        }.forEach { (id, name) ->
            db.delete("gift", "friend_id = ?", arrayOf(id.toString()))
            db.delete("friend", "id = ?", arrayOf(id.toString()))
            app.overpoke.capture.ActivityLog.add("Friends: \"$name\" isn't a trainer name, removed")
        }
        val rows = db.rawQuery("SELECT id, trainer_name FROM friend WHERE gone_at IS NULL", null)
            .use { c -> buildList { while (c.moveToNext()) add(c.getLong(0) to c.getString(1)) } }
        for ((id, name) in rows) {
            if (name.length < 5) continue
            val longer = rows.firstOrNull { it.first != id && it.second.length > name.length && it.second.lowercase().startsWith(name.lowercase()) } ?: continue
            db.execSQL("UPDATE gift SET friend_id = ? WHERE friend_id = ?", arrayOf(longer.first, id))
            // Keep what only the cut-short row knew.
            db.execSQL(
                """UPDATE friend SET
                     nickname = COALESCE(nickname, (SELECT nickname FROM friend WHERE id = ?)),
                     level = COALESCE(level, (SELECT level FROM friend WHERE id = ?)),
                     last_gift_received = MAX(COALESCE(last_gift_received, 0), COALESCE((SELECT last_gift_received FROM friend WHERE id = ?), 0)),
                     last_gift_sent = MAX(COALESCE(last_gift_sent, 0), COALESCE((SELECT last_gift_sent FROM friend WHERE id = ?), 0))
                   WHERE id = ?""",
                arrayOf(id, id, id, id, longer.first),
            )
            db.delete("friend", "id = ?", arrayOf(id.toString()))
            db.delete("trainer_stat", "key LIKE ?", arrayOf("friend:$name:%"))
            app.overpoke.capture.ActivityLog.add("Friends: \"$name\" was \"${longer.second}\" read cut short, merged")
        }
    }

    /**
     * Today tab → "Pokémon in Gyms". The whole list: how many defend and for how long. A
     * nickname that belongs to exactly one saved Pokémon marks it as in a gym; when the whole
     * list is readable by name, Pokémon no longer in it lose the mark.
     */
    private fun gymDefenders(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val list = f.getJSONArray("defenders").let { a -> List(a.length()) { a.getJSONObject(it) } }
        val complete = f.optBoolean("complete")
        val fmt = { t: String ->
            val p = t.split(':').mapNotNull { it.toIntOrNull() }
            if (p.size == 4) "${p[0]}d ${p[1]}h" else t
        }
        if (complete) {
            counter(db, "gym_defenders", list.size, null, now)
            db.insertWithOnConflict("trainer_stat", null, ContentValues().apply {
                put("key", "gym_defenders")
                put("value", list.joinToString(" · ") { (it.optStringOrNull("name") ?: "?") + " " + fmt(it.getString("time")) })
                put("at", now)
            }, SQLiteDatabase.CONFLICT_REPLACE)
        }
        val names = list.mapNotNull { it.optStringOrNull("name") }.map(Fuzzy::nameKey)
        for (key in names.distinct()) {
            val hits = db.rawQuery("SELECT id, nickname FROM pokemon WHERE nickname IS NOT NULL AND gone_at IS NULL", null).use { c ->
                buildList { while (c.moveToNext()) if (Fuzzy.nameKey(c.getString(1)) == key) add(c.getLong(0)) }
            }
            hits.singleOrNull()?.let { id ->
                db.update("pokemon", ContentValues().apply { put("in_gym_since", now) }, "id = ? AND in_gym_since IS NULL", arrayOf(id.toString()))
            }
        }
        if (complete && names.size == list.size) {
            db.rawQuery("SELECT id, nickname FROM pokemon WHERE in_gym_since IS NOT NULL", null).use { c ->
                while (c.moveToNext()) {
                    val nick = c.getString(1)
                    if (nick == null || Fuzzy.nameKey(nick) !in names) {
                        db.update("pokemon", ContentValues().apply { putNull("in_gym_since") }, "id = ?", arrayOf(c.getLong(0).toString()))
                    }
                }
            }
        }
    }

    /** A medal page: current progress and next goal; one snapshot a day for progress over time. */
    private fun medal(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val name = f.getString("name")
        val progress = f.getDouble("progress")
        // Tapping a tier icon shows that tier as "complete" (gold coin, no goal). That must not
        // replace a higher goal still being worked towards (Kanto gold vs 148/151 platinum).
        val storedGoal = db.rawQuery("SELECT goal FROM medal WHERE name = ?", arrayOf(name))
            .use { c -> if (c.moveToFirst() && !c.isNull(0)) c.getInt(0) else null }
        val goal = f.optIntOrNull("goal") ?: storedGoal?.takeIf { progress < it }
        db.insertWithOnConflict("medal", null, ContentValues().apply {
            put("name", name); put("progress", progress); goal?.let { put("goal", it) }; put("last_seen", now)
        }, SQLiteDatabase.CONFLICT_REPLACE)
        db.insertWithOnConflict("medal_snapshot", null, ContentValues().apply {
            put("name", name); put("at", now / 86_400_000 * 86_400_000); put("progress", progress)
        }, SQLiteDatabase.CONFLICT_REPLACE)
    }

    private fun isClean(s: String) = s.length in 1..15 && s.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' }

    /** Trainer names have no spaces and at most 15 characters: "SEND GIFT" or a quest line isn't a friend. */
    private fun mayBeTrainer(s: String) = s.isNotBlank() && s.none { it.isWhitespace() } && s.length <= 18

    private fun giftSent(db: SQLiteDatabase, friendId: Long, now: Long) {
        // The toast stays visible for a few seconds: count one gift per friend per hour at most.
        val recent = db.rawQuery(
            "SELECT 1 FROM gift WHERE friend_id = ? AND direction = 'sent' AND at > ?",
            arrayOf(friendId.toString(), (now - 3_600_000).toString()),
        ).use { it.moveToFirst() }
        if (recent) return
        db.insert("gift", null, ContentValues().apply { put("friend_id", friendId); put("direction", "sent"); put("at", now) })
        db.update("friend", ContentValues().apply { put("last_gift_sent", now) }, "id = ?", arrayOf(friendId.toString()))
    }

    private fun giftOpened(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val sender = f.getString("sender")
        val stop = f.getString("stop")
        val id = friend(db, sender, now, ContentValues().apply { put("last_gift_received", now); put("gift_waiting", false) })
        val dup = db.rawQuery(
            "SELECT 1 FROM gift WHERE friend_id = ? AND direction = 'received' AND stop_name = ? AND at > ?",
            arrayOf(id.toString(), stop, (now - 600_000).toString()),
        ).use { it.moveToFirst() }
        if (dup) return
        db.insert("gift", null, ContentValues().apply {
            put("friend_id", id); put("direction", "received"); put("at", now)
            put("stop_name", stop); f.optStringOrNull("place")?.let { put("place", it) }
        })
        db.insert("postcard", null, ContentValues().apply {
            put("stop_name", stop); f.optStringOrNull("place")?.let { put("place", it) }
            put("sender", sender); put("first_seen", now)
        })
    }

    /**
     * A storage-grid card. Cards showing a species name are saved by species + CP (IVs come later,
     * when the detail page is opened). Nicknamed cards are saved by nickname + CP with the species
     * unknown, because a nickname doesn't say the species; opening the detail page fills it in.
     */
    private fun gridCard(db: SQLiteDatabase, f: JSONObject, now: Long, tag: String?): Long? {
        if (!f.isNull("oid")) return namedGridCard(db, f, now)
        f.optJSONObject("edited")?.let { e -> editedGridCard(db, f, e, now)?.let { return it } }
        val cp = f.getInt("cp").toString()
        val species = f.optStringOrNull("speciesId")
        val id = if (species != null) {
            // Two Pokémon of one species with the same CP: in a tag search, prefer the one with the tag.
            db.rawQuery(
                """SELECT id FROM pokemon p WHERE species_id IN (${PokemonStore.forms(species).joinToString { "?" }}) AND cp = ? AND gone_at IS NULL
                   ORDER BY EXISTS (SELECT 1 FROM pokemon_tag t WHERE t.pokemon_id = p.id AND t.tag = ?) DESC, weight IS NULL, species_id = ? DESC LIMIT 1""",
                (PokemonStore.forms(species) + listOf(cp, tag ?: "", species)).toTypedArray(),
            ).use { c -> if (c.moveToFirst()) c.getLong(0) else null }
        } else {
            Fuzzy.findByNickname(db, f.getString("name"), f.getInt("cp"))
                ?: Fuzzy.findByShape(db, f.getString("name"), f.getInt("cp"))
        }
        // A Pokémon so big it covers its CP on its own page (Dragonite, Alolan Exeggutor) is saved
        // with CP 0: its card, with its (long) name, is it, and tells the CP. A long name can be
        // cut short on the card ("QQ08457" for QQ08457FD60): a start that fits only one counts.
        val covered = if (id == null && species == null) {
            Fuzzy.nameKey(f.getString("name")).takeIf { it.length >= 7 }?.let { key ->
                db.rawQuery("SELECT id, nickname FROM pokemon WHERE cp = 0 AND nickname IS NOT NULL AND gone_at IS NULL", null).use { c ->
                    buildList { while (c.moveToNext()) if (Fuzzy.nameKey(c.getString(1)).startsWith(key)) add(c.getLong(0)) }
                }.singleOrNull()
            }
        } else null
        if (covered != null) {
            db.update("pokemon", ContentValues().apply { put("cp", f.getInt("cp")); put("last_seen", now) }, "id = ?", arrayOf(covered.toString()))
            return covered
        }
        return if (id != null) {
            db.update("pokemon", ContentValues().apply { put("last_seen", now) }, "id = ?", arrayOf(id.toString()))
            id
        } else if (species == null) {
            // A card showing a nickname says neither the species nor which Pokémon it is, and OCR
            // reads nicknames differently each time: creating one here made hundreds of ghosts.
            // It's added when its detail page is opened. Until then it's only counted (by its CP),
            // so the storage count can be checked (see SpeciesSweep.onStorageCount).
            if (f.getInt("cp") > 0) SpeciesSweep.unknownCard(db, f.getInt("cp"), f.getString("name"), now)
            null
        } else {
            db.insert("pokemon", null, ContentValues().apply {
                put("species_id", species ?: UNKNOWN_SPECIES)
                if (species == null) put("nickname", f.getString("name"))
                put("cp", f.getInt("cp")); put("first_seen", now); put("last_seen", now)
            })
        }
    }

    /**
     * A card showing an OverPoke name whose purpose letters the user changed by hand: it counts
     * only when a saved Pokémon has that very ID and IVs. The user's letters are kept.
     */
    private fun editedGridCard(db: SQLiteDatabase, f: JSONObject, e: JSONObject, now: Long): Long? {
        val iv = e.getJSONArray("iv")
        val row = db.rawQuery(
            // Gone ones too: one wrongly retired (renamed while a search counted it missing) comes
            // back. Never one seen leaving in a transfer, and never at a lower CP than saved: any
            // name can happen to read like an edited one (a Dialga nicknamed like a transferred Clamperl).
            """SELECT id, nickname, suggested_name, cp FROM pokemon p WHERE oid = ? AND iv_atk = ? AND iv_def = ? AND iv_sta = ?
               AND NOT EXISTS (SELECT 1 FROM pokemon_event e WHERE e.pokemon_id = p.id AND e.kind = 'transferred')""",
            arrayOf(e.getInt("oid").toString(), iv.getInt(0).toString(), iv.getInt(1).toString(), iv.getInt(2).toString()),
        ).use { c -> if (c.moveToFirst() && (f.getInt("cp") == 0 || c.getInt(3) == 0 || f.getInt("cp") >= c.getInt(3))) Triple(c.getLong(0), c.getString(1), c.getString(2)) else null } ?: return null
        val letters = Fuzzy.nameKey(f.getString("name")).take(2)
        val base = row.second ?: row.third ?: f.getString("name")
        val cv = ContentValues().apply {
            put("last_seen", now); putNull("gone_at")
            if (f.getInt("cp") > 0) put("cp", f.getInt("cp"))
            if (Fuzzy.nameKey(base).take(2) != letters || row.second == null) put("nickname", letters + base.drop(2))
        }
        db.update("pokemon", cv, "id = ?", arrayOf(row.first.toString()))
        return row.first
    }

    /** A card whose nickname is an OverPoke name: exact identity and IVs straight from the grid. */
    private fun namedGridCard(db: SQLiteDatabase, f: JSONObject, now: Long): Long? {
        val oid = f.getInt("oid")
        val iv = f.getJSONArray("iv")
        val cv = ContentValues().apply {
            // CP 0: the card's CP had scrolled off; the name alone identified it.
            if (f.getInt("cp") > 0) put("cp", f.getInt("cp"))
            put("last_seen", now); putNull("gone_at")
            put("iv_atk", iv.getInt(0)); put("iv_def", iv.getInt(1)); put("iv_sta", iv.getInt(2)); put("iv_exact", 1)
        }
        val n = db.update("pokemon", cv, "oid = ?", arrayOf(oid.toString()))
        if (n == 0) return db.insert("pokemon", null, cv.apply {
            put("oid", oid); put("species_id", UNKNOWN_SPECIES); put("nickname", f.getString("name")); put("first_seen", now)
            if (!containsKey("cp")) put("cp", 0)
        }).takeIf { it > 0 }
        // The card shows the very name OverPoke offered: the user pasted it, even if its page
        // wasn't seen afterwards. (A different name is left to the page, where edits are judged.)
        return db.rawQuery("SELECT id, nickname, suggested_name FROM pokemon WHERE oid = ?", arrayOf(oid.toString())).use { c ->
            if (!c.moveToFirst()) return@use null
            val id = c.getLong(0)
            val offered = c.getString(2)
            val card = f.getString("name")
            val stored = c.getString(1)
            if (offered != null && stored != offered && Fuzzy.nameKey(offered) == Fuzzy.nameKey(card)) {
                db.update("pokemon", ContentValues().apply { put("nickname", offered) }, "id = ?", arrayOf(id.toString()))
            } else if (stored != null && Fuzzy.nameKey(card).length == Fuzzy.nameKey(stored).length &&
                Fuzzy.nameKey(card).take(2) != Fuzzy.nameKey(stored).take(2) &&
                Fuzzy.nameKey(card).let { it[0] == it[1] && it[0] in "PRHCTBXQ" } && Fuzzy.shapeKey(card).drop(2) == Fuzzy.shapeKey(stored).drop(2)
            ) {
                // The user changed the purpose letters by hand (QQ… → XX…): their name wins.
                val fixed = stored.replaceRange(0, 2, Fuzzy.nameKey(card).take(2))
                db.update("pokemon", ContentValues().apply { put("nickname", fixed) }, "id = ?", arrayOf(id.toString()))
            }
            id
        }
    }

    /**
     * A gym name as stored: exact, then a grid name cut short with "..." (a prefix), then within
     * a few characters (OCR drops accents now and then: "svetové" / "světové").
     */
    private fun findGym(db: SQLiteDatabase, name: String): Pair<String, Boolean>? {
        val rows = db.rawQuery("SELECT name, truncated FROM gym_badge", null)
            .use { c -> buildList { while (c.moveToNext()) add(c.getString(0) to (c.getInt(1) == 1)) } }
        rows.firstOrNull { it.first == name }?.let { return it }
        val key = Fuzzy.norm(name)
        rows.firstOrNull { it.second && key.startsWith(Fuzzy.norm(it.first)) }?.let { return it }
        val allowed = maxOf(1, key.length / 12)
        return rows
            .map { it to Fuzzy.distance(key, Fuzzy.norm(it.first), allowed) }
            .filter { it.second <= allowed }
            .minByOrNull { it.second }?.first
    }

    private fun gymBadge(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val name = f.getString("name")
        val cv = ContentValues().apply {
            put("last_seen", now)
            f.optIntOrNull("victories")?.let { put("victories", it) }
            f.optStringOrNull("timeDefended")?.let { put("time_defended", it) }
            f.optIntOrNull("treats")?.let { put("treats", it) }
            // The page always shows the timer when a Pokémon of the user's is there.
            val defending = f.optStringOrNull("defending")
            if (defending != null) { put("defending", defending); put("defending_at", now) } else { putNull("defending"); putNull("defending_at") }
            f.optInt("tier", -1).takeIf { it >= 0 }?.let { put("tier", it) }
        }
        val found = findGym(db, name)
        if (found == null) {
            db.insert("gym_badge", null, cv.apply { put("name", name); put("truncated", 0) })
        } else {
            // A full name replaces a shortened grid name.
            if (found.second) cv.apply { put("name", name); put("truncated", 0) }
            db.update("gym_badge", cv, "name = ?", arrayOf(found.first))
        }
    }

    private fun gymName(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val name = f.getString("name")
        val truncated = f.optBoolean("truncated")
        val key = Fuzzy.norm(name)
        val existing = if (truncated) {
            db.rawQuery("SELECT name FROM gym_badge", null).use { c ->
                buildList { while (c.moveToNext()) add(c.getString(0)) }
            }.firstOrNull { Fuzzy.norm(it).startsWith(key) }
        } else findGym(db, name)?.first
        if (existing != null) {
            db.update("gym_badge", ContentValues().apply { put("last_seen", now) }, "name = ?", arrayOf(existing))
        } else {
            db.insertWithOnConflict("gym_badge", null, ContentValues().apply {
                put("name", name); put("truncated", truncated); put("last_seen", now)
            }, SQLiteDatabase.CONFLICT_IGNORE)
        }
    }

    /**
     * A saved battle party: each member linked to its saved Pokémon (by OverPoke name, else by CP
     * and name). A member whose name scrolled off keeps its link while the CP is the same.
     */
    private fun battleParty(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val name = f.getString("name")
        val league = f.optStringOrNull("league")
        val members = f.getJSONArray("members")
        if (members.length() != 3) return
        // A party made in OverPoke with the same name: the user's own, never overwritten.
        if (db.rawQuery("SELECT 1 FROM battle_party WHERE name = ? AND custom = 1", arrayOf(name)).use { it.moveToFirst() }) return
        db.rawQuery("SELECT 1 FROM battle_party WHERE name = ?", arrayOf(name)).use { it.moveToFirst() }.let { known ->
            if (known) db.update("battle_party", ContentValues().apply { put("last_seen", now); league?.let { put("league", it) } }, "name = ?", arrayOf(name))
            else db.insert("battle_party", null, ContentValues().apply { put("name", name); put("league", league); put("first_seen", now); put("last_seen", now) })
        }
        for (slot in 0 until 3) {
            val m = members.getJSONObject(slot)
            val cp = m.getInt("cp")
            val card = m.optStringOrNull("name")
            val before = db.rawQuery("SELECT cp, pokemon_id, card_name FROM battle_party_member WHERE party = ? AND slot = ?", arrayOf(name, slot.toString()))
                .use { c -> if (c.moveToFirst()) Triple(c.getInt(0), if (c.isNull(1)) null else c.getLong(1), c.getString(2)) else null }
            val id = if (!m.isNull("oid")) {
                db.rawQuery("SELECT id FROM pokemon WHERE oid = ?", arrayOf(m.getInt("oid").toString())).use { c -> if (c.moveToFirst()) c.getLong(0) else null }
            } else if (card != null) {
                Fuzzy.findByNickname(db, card, cp) ?: Fuzzy.findByShape(db, card, cp)
            } else null
            val keep = before != null && before.first == cp
            val pid = id ?: if (keep) before!!.second else db.rawQuery(
                "SELECT id FROM pokemon WHERE gone_at IS NULL AND cp = ?", arrayOf(cp.toString()),
            ).use { c -> if (c.count == 1 && c.moveToFirst()) c.getLong(0) else null }
            db.insertWithOnConflict("battle_party_member", null, ContentValues().apply {
                put("party", name); put("slot", slot); put("cp", cp)
                put("card_name", card ?: if (keep) before!!.third else null)
                if (pid != null) put("pokemon_id", pid) else putNull("pokemon_id")
            }, SQLiteDatabase.CONFLICT_REPLACE)
            // The game keeps parties up to date: a Pokémon in one is still in storage.
            if (pid != null) db.update("pokemon", ContentValues().apply { put("last_seen", now) }, "id = ? AND gone_at IS NULL", arrayOf(pid.toString()))
        }
    }

    private fun buddy(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val species = f.optStringOrNull("speciesName") ?: f.getString("species").lowercase().replaceFirstChar { it.uppercase() }
        val cv = ContentValues().apply {
            put("last_seen", now)
            f.optStringOrNull("speciesId")?.let { put("species_id", it) }
            f.optIntOrNull("days")?.let { put("days", it) }
            f.optStringOrNull("lastTogether")?.let { put("last_together", it) }
            f.optStringOrNull("caughtDate")?.let { put("caught_date", it) }
            f.optStringOrNull("caughtPlace")?.let { put("caught_place", it) }
            val a = f.optJSONObject("activities")
            a?.optString("walk_km")?.toDoubleOrNull()?.let { put("walk_km", it) }
            for (k in listOf("treats", "play", "battles", "snapshots", "new_places", "routes")) a?.optString(k)?.toIntOrNull()?.let { put(k, it) }
        }
        if (db.update("buddy_history", cv, "species = ?", arrayOf(species)) == 0) {
            db.insert("buddy_history", null, cv.apply { put("species", species) })
        }
    }

    /** The egg grid is a complete list: replace the current set. */
    private fun eggGrid(db: SQLiteDatabase, eggs: List<JSONObject>, now: Long) {
        // Keep "received" info for eggs that are still there (matched by distance + progress order).
        val old = db.rawQuery(
            "SELECT km, received_place, received_date FROM egg WHERE gone_at IS NULL AND received_place IS NOT NULL", null,
        ).use { c -> buildList { while (c.moveToNext()) add(Triple(c.getInt(0), c.getString(1), c.getString(2))) } }.toMutableList()
        db.update("egg", ContentValues().apply { put("gone_at", now) }, "gone_at IS NULL", null)
        for (e in eggs) {
            val km = e.getInt("km")
            val keep = old.firstOrNull { it.first == km }?.also { old.remove(it) }
            db.insert("egg", null, ContentValues().apply {
                put("km", km); put("walked", e.getDouble("walked"))
                keep?.let { put("received_place", it.second); put("received_date", it.third) }
                put("first_seen", now); put("last_seen", now)
            })
        }
    }

    private fun eggDetail(db: SQLiteDatabase, f: JSONObject, now: Long) {
        val place = f.optStringOrNull("place") ?: return
        val km = f.getInt("km")
        val id = db.rawQuery(
            "SELECT id FROM egg WHERE gone_at IS NULL AND km = ? AND (received_place IS NULL OR received_place = ?) ORDER BY received_place IS NULL LIMIT 1",
            arrayOf(km.toString(), place),
        ).use { c -> if (c.moveToFirst()) c.getLong(0) else null }
        val cv = ContentValues().apply {
            put("received_place", place); f.optStringOrNull("date")?.let { put("received_date", it) }; put("last_seen", now)
        }
        if (id != null) db.update("egg", cv, "id = ?", arrayOf(id.toString()))
        else db.insert("egg", null, cv.apply { put("km", km); put("walked", f.getDouble("walked")); put("first_seen", now) })
    }
}

/** Placeholder species for Pokémon only seen as a nicknamed storage card. */
const val UNKNOWN_SPECIES = "?"

fun JSONObject.optStringOrNull(k: String): String? = if (isNull(k)) null else optString(k)
fun JSONObject.optIntOrNull(k: String): Int? = if (isNull(k)) null else optInt(k)

/**
 * A storage search for one species ("dugtrio") lists every Pokémon of it, with the count in the
 * header. Cards are collected while scrolling; when as many as the count have been seen, a saved
 * Pokémon of that species whose CP isn't among them doesn't exist any more (transferred, evolved
 * or a stale storage reading): it's marked gone, and comes back if it's ever seen again.
 */
object SpeciesSweep {
    /** All species of the evolution families of `ids` (up through parents, down through evolutions). */
    private fun family(ids: List<String>): List<String> {
        val detail = { id: String -> runCatching { JSONObject(app.overpoke.core.NativeCore.speciesDetail(id)) }.getOrNull() }
        val roots = ids.map { id ->
            var cur = id
            repeat(4) { detail(cur)?.optString("parent")?.takeIf { it.isNotEmpty() && it != "null" }?.let { cur = it } }
            cur
        }
        val out = LinkedHashSet<String>()
        val queue = ArrayDeque(roots)
        while (queue.isNotEmpty() && out.size < 40) {
            val id = queue.removeFirst()
            if (!out.add(id)) continue
            detail(id)?.optJSONArray("evolutions")?.let { a -> for (i in 0 until a.length()) queue.add(a.getString(i)) }
        }
        return (out + ids).distinct()
    }

    private class Session(val query: String, var at: Long) { val cps = HashMap<Int, Int>() ; var seenTotal = 0 }

    private class NameSession(val prefix: String, var at: Long) { val ids = HashSet<Long>() }
    private var nameSession: NameSession? = null

    /**
     * A search for a purpose ("xx", "qq"): the game lists the Pokémon named that way. OverPoke-named
     * Pokémon saved with that name that weren't seen since the last transfer, while all the others
     * were, have left: a multi-transfer whose selection OverPoke didn't fully see. "Seen" is every
     * storage page since then (this scroll and earlier ones), so the gaps fill in as storage is
     * browsed normally: no careful sweep needed. Only exactly as many as the game lists fewer are
     * retired, and never more than OverPoke counts above the game's storage count (a Pokémon
     * renamed while OverPoke wasn't watching looks the same). One seen again comes back.
     */
    fun onNameSearch(db: SQLiteDatabase, query: String, results: Int, ids: List<Long>, now: Long) {
        val q = query.trim().uppercase()
        if (q.length != 2 || q[0] != q[1] || q[0] !in "PRHCTBXQ" || results <= 0) return
        val s = nameSession?.takeIf { it.prefix == q && now - it.at < 120_000 } ?: NameSession(q, now).also { nameSession = it }
        s.at = now
        s.ids += ids
        val since = db.rawQuery("SELECT at FROM counter WHERE key = 'last_transfer'", null).use { c -> if (c.moveToFirst()) c.getLong(0) else null }
        val expected = db.rawQuery(
            "SELECT id, oid, nickname, cp, last_seen FROM pokemon WHERE gone_at IS NULL AND oid IS NOT NULL AND nickname IS NOT NULL", null,
        ).use { c -> buildList { while (c.moveToNext()) if (Fuzzy.nameKey(c.getString(2)).startsWith(q)) add(listOf(c.getLong(0), c.getInt(1), c.getString(2), c.getInt(3), c.getLong(4))) } }
        val unseen = expected.filter { (it[0] as Long) !in s.ids && (since == null || (it[4] as Long) < since) }
        // This scroll alone saw every result, or everything but the leavers was seen since the last transfer.
        val complete = s.ids.size >= results || (since != null && unseen.size == expected.size - results)
        if (unseen.isEmpty() || !complete || unseen.size != expected.size - results) return
        val alive = db.rawQuery("SELECT COUNT(*) FROM pokemon WHERE gone_at IS NULL", null).use { c -> c.moveToFirst(); c.getInt(0) }
        val game = db.rawQuery("SELECT value FROM counter WHERE key = 'storage' AND at > ?", arrayOf((now - 3_600_000L).toString()))
            .use { c -> if (c.moveToFirst()) c.getInt(0) else null } ?: return
        if (unseen.size > alive - game) return
        nameSession = null
        for (g in unseen) db.update("pokemon", ContentValues().apply { put("gone_at", now) }, "id = ?", arrayOf(g[0].toString()))
        app.overpoke.capture.ActivityLog.add("Search \"$query\": not in storage any more: " + unseen.joinToString { "${it[2]} CP${it[3]}" })
    }
    /**
     * The game's storage count: when exactly as many saved Pokémon as OverPoke counts too many
     * haven't been seen anywhere since the last transfer, those are the ones that left (unnamed
     * ones and custom nicknames included, which no purpose search lists). One seen again comes back.
     */
    private fun unknownTable(db: SQLiteDatabase) = db.execSQL(
        "CREATE TABLE IF NOT EXISTS unknown_card (cp INTEGER PRIMARY KEY, name TEXT NOT NULL, first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, scans INTEGER NOT NULL)",
    )

    /**
     * A card that matches no saved Pokémon (a gym defender with a nickname of the user's own, never
     * opened): the game counts it in storage, so OverPoke must too. Counted once seen in two scans
     * (a misread CP rarely repeats), forgotten once a saved Pokémon has that CP.
     */
    fun unknownCard(db: SQLiteDatabase, cp: Int, name: String, now: Long) {
        // A cut-off or misread name of a saved Pokémon with this CP: not unknown.
        if (db.rawQuery("SELECT 1 FROM pokemon WHERE gone_at IS NULL AND cp = ? LIMIT 1", arrayOf(cp.toString())).use { it.moveToFirst() }) return
        unknownTable(db)
        db.execSQL(
            "UPDATE unknown_card SET scans = scans + (CASE WHEN last_seen <> ? THEN 1 ELSE 0 END), last_seen = ? WHERE cp = ?",
            arrayOf<Any>(now, now, cp),
        )
        db.execSQL("INSERT OR IGNORE INTO unknown_card (cp, name, first_seen, last_seen, scans) VALUES (?, ?, ?, ?, 1)", arrayOf<Any>(cp, name, now, now))
    }

    fun onStorageCount(db: SQLiteDatabase, game: Int, now: Long) {
        val since = db.rawQuery("SELECT at FROM counter WHERE key = 'last_transfer'", null).use { c -> if (c.moveToFirst()) c.getLong(0) else null } ?: return
        // A Pokémon first read by its species card ("Clefairy CP 250"), then named and saved again by
        // its OverPoke name: the unnamed reading, never seen after the named one appeared, is it.
        db.execSQL(
            """UPDATE pokemon SET gone_at = ? WHERE gone_at IS NULL AND oid IS NULL AND nickname IS NULL AND cp > 0 AND EXISTS (
                 SELECT 1 FROM pokemon n WHERE n.oid IS NOT NULL AND n.gone_at IS NULL AND n.species_id = pokemon.species_id
                 AND n.cp = pokemon.cp AND n.first_seen >= pokemon.last_seen - 600000)""",
            arrayOf<Any>(now),
        )
        unknownTable(db)
        val unknown = db.rawQuery(
            "SELECT COUNT(*) FROM unknown_card u WHERE scans >= 2 AND last_seen >= ? AND NOT EXISTS (SELECT 1 FROM pokemon p WHERE p.gone_at IS NULL AND p.cp = u.cp)",
            arrayOf(since.toString()),
        ).use { c -> c.moveToFirst(); c.getInt(0) }
        val alive = db.rawQuery("SELECT COUNT(*) FROM pokemon WHERE gone_at IS NULL", null).use { c -> c.moveToFirst(); c.getInt(0) }
        val surplus = alive - (game - unknown)
        if (surplus <= 0) return
        val unseen = db.rawQuery(
            "SELECT id, COALESCE(nickname, species_id), cp FROM pokemon WHERE gone_at IS NULL AND last_seen < ?", arrayOf(since.toString()),
        ).use { c -> buildList { while (c.moveToNext()) add(Triple(c.getLong(0), c.getString(1), c.getInt(2))) } }
        if (unseen.size != surplus) return
        for (g in unseen) db.update("pokemon", ContentValues().apply { put("gone_at", now) }, "id = ?", arrayOf(g.first.toString()))
        app.overpoke.capture.ActivityLog.add("Storage shows $game: not in storage any more: " + unseen.joinToString { "${it.second} CP${it.third}" })
    }

    private var session: Session? = null

    fun onSearch(db: SQLiteDatabase, query: String, results: Int, cps: List<Int>, now: Long) {
        val q = Fuzzy.norm(query)
        val ids = app.overpoke.ui.Dex.all.filter { Fuzzy.norm(it.name.substringBefore(" (")) == q }.map { it.id }
        if (ids.isEmpty() || results <= 0) return
        val s = session?.takeIf { it.query == q && now - it.at < 120_000 } ?: Session(q, now).also { session = it }
        s.at = now
        // The most cards seen at once per CP (scrolling shows the same cards again).
        cps.groupingBy { it }.eachCount().forEach { (cp, n) -> s.cps[cp] = maxOf(s.cps[cp] ?: 0, n) }
        if (s.cps.values.sum() < results) return
        data class Row(val id: Long, val cp: Int, val name: String, val named: Boolean, val species: String)
        // The game's species search also lists the evolution family (a Riolu under "lucario").
        val family = family(ids)
        val rows = db.rawQuery(
            "SELECT id, cp, COALESCE(nickname, species_id), oid IS NOT NULL, species_id FROM pokemon WHERE species_id IN (${family.joinToString { "?" }}) AND gone_at IS NULL AND cp > 0",
            family.toTypedArray(),
        ).use { c -> buildList { while (c.moveToNext()) add(Row(c.getLong(0), c.getInt(1), c.getString(2), c.getInt(3) == 1, c.getString(4))) } }
        // Cards OverPoke doesn't know (a gym defender never read) are fine, but a misread CP must
        // never retire a real one: a card whose CP is one digit off an entry's spares that entry.
        val unknown = s.cps.keys.filter { cp -> rows.none { it.cp == cp } }.map { it.toString() }
        val nearMiss = { cp: Int -> unknown.any { u -> Fuzzy.distance(u, cp.toString(), 1) <= 1 } }
        // Only the searched species, and only readings without an OverPoke ID; named Pokémon
        // leave through transfer tracking.
        val gone = rows.filter { it.species in ids && !it.named && it.cp !in s.cps && !nearMiss(it.cp) }
        if (gone.isEmpty()) return
        for (g in gone) db.update("pokemon", ContentValues().apply { put("gone_at", now) }, "id = ?", arrayOf(g.id.toString()))
        app.overpoke.capture.ActivityLog.add("Search \"$query\": not in storage any more: " + gone.joinToString { "${it.name} CP${it.cp}" })
        session = null
    }
}
