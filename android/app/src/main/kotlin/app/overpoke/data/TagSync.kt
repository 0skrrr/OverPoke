package app.overpoke.data

import android.content.ContentValues
import android.database.sqlite.SQLiteDatabase
import app.overpoke.capture.ActivityLog

/**
 * Keeps Pokémon tags in step with the game, using only what is read from the screen.
 *
 * - Tag lists (the Tags tab, the "TAG 1 POKÉMON" sheet) show the user's tags in their own fixed
 *   order. When two tags that used to have another tag between them are now neighbours, that
 *   tag was deleted, or renamed when a new name sits exactly in its slot. Confirmed on a second
 *   visit, because one misread line must never delete a tag. Both lists scroll (the sheet shows
 *   ~10 tags), so a tag that is simply not visible is never treated as gone.
 * - A storage search for a tag shows how many Pokémon have it. Cards shown get the tag; once
 *   every result has been identified, Pokémon OverPoke thought had the tag but weren't shown
 *   lost it. A search with 0 results means nobody has it any more.
 */
object TagSync {
    private const val NEW_VISIT_MS = 15_000L
    private const val SESSION_MS = 120_000L

    /** A deletion or rename seen once; applied when seen again on a later visit. */
    private data class Pending(val visit: Int, val renameTo: String?)

    private val pending = HashMap<String, Pending>()
    private var visit = 0
    private var lastListAt = 0L

    private class Search(val tag: String, var at: Long) {
        val seen = HashSet<Long>()
        var warned = false
    }
    private var search: Search? = null

    // ---- names ----

    private fun knownTags(db: SQLiteDatabase): List<String> =
        db.rawQuery("SELECT tag FROM tag_list UNION SELECT DISTINCT tag FROM pokemon_tag", null)
            .use { c -> buildList { while (c.moveToNext()) add(c.getString(0)) } }

    /** The stored spelling for an OCR'd tag name (exact, then within one character), or null. */
    fun match(db: SQLiteDatabase, name: String, known: List<String> = knownTags(db)): String? {
        known.firstOrNull { it == name }?.let { return it }
        val key = Fuzzy.norm(name)
        if (key.isEmpty()) return null
        known.firstOrNull { Fuzzy.norm(it) == key }?.let { return it }
        // One wrong letter is tolerated on longer names only, and never in digits: "XXS"/"XXL"
        // and "LVL 1"/"LVL 2" are different tags.
        if (key.length < 5) return null
        val digits = key.filter { it.isDigit() }
        return known
            .filter { Fuzzy.norm(it).filter { c -> c.isDigit() } == digits }
            .map { it to Fuzzy.distance(key, Fuzzy.norm(it), 1) }
            .filter { it.second <= 1 }
            .minByOrNull { it.second }?.first
    }

    /**
     * The XS / XL size badge sits among the tag chips; OCR also gives "XS)", "oxs", "xl".
     * XXS / XXL stay: they're tags of the user's too.
     */
    fun isSizeBadge(name: String): Boolean {
        val k = Fuzzy.norm(name)
        return k == "xs" || k == "xl" || (k.length == 3 && (k.endsWith("xs") || k.endsWith("xl")) && k != "xxs" && k != "xxl")
    }

    /** Once: tag names stored with stray OCR punctuation ("XXL)") get their clean spelling. */
    fun tidyStoredNames(db: SQLiteDatabase) {
        val names = db.rawQuery("SELECT DISTINCT tag FROM pokemon_tag UNION SELECT tag FROM tag_list", null)
            .use { c -> buildList { while (c.moveToNext()) add(c.getString(0)) } }
        for (n in names) {
            val clean = n.trim { !it.isLetterOrDigit() }
            if (clean.isEmpty() || clean == n) continue
            db.execSQL("UPDATE OR IGNORE pokemon_tag SET tag = ? WHERE tag = ?", arrayOf(clean, n))
            db.delete("pokemon_tag", "tag = ?", arrayOf(n))
            if (db.rawQuery("SELECT 1 FROM tag_list WHERE tag = ?", arrayOf(clean)).use { it.moveToFirst() }) db.delete("tag_list", "tag = ?", arrayOf(n))
            else db.update("tag_list", android.content.ContentValues().apply { put("tag", clean) }, "tag = ?", arrayOf(n))
        }
    }

    fun canonical(db: SQLiteDatabase, name: String): String {
        // Stray OCR punctuation at the edges ("XXL)" → "XXL").
        val t = name.trim().trim { !it.isLetterOrDigit() }.ifEmpty { name.trim() }
        return match(db, t) ?: t
    }

    /** "Favorites" sits in the Tags tab like a tag, but it is the ★ toggle (the `favorite` column). */
    fun isFavorites(name: String) = Fuzzy.norm(name.trim().removePrefix("#")) in setOf("favorites", "favourites", "favorite", "favourite")
    const val FAVORITES = "★"

    // ---- tag lists ----

    /** A tag the user just confirmed deleting ("Are you sure you want to delete the X tag?"). */
    private var deleteAsked: Pair<String, Long>? = null

    fun onDeleteAsked(db: SQLiteDatabase, name: String, now: Long) {
        val t = canonical(db, name)
        deleteAsked = t to now
    }

    /** Marks the end of the list ("TIPS", "+ Add New Tag") in the neighbour check. */
    private const val END = "\u0000end"

    fun onTagList(db: SQLiteDatabase, raw: List<String>, sheet: Boolean, now: Long, end: Boolean = false) {
        if (now - lastListAt > NEW_VISIT_MS) visit++
        lastListAt = now
        val known = knownTags(db)
        val visible = raw.filterNot(::isFavorites).map { match(db, it, known) ?: it.trim() }.filter { it.isNotEmpty() }.distinct()
        if (visible.isEmpty()) return
        visible.forEach { pending.remove(it) }

        val order = db.rawQuery("SELECT tag FROM tag_list WHERE pos IS NOT NULL ORDER BY pos", null)
            .use { c -> buildList { while (c.moveToNext()) add(c.getString(0)) } }.toMutableList()
        val idx = { t: String -> order.indexOf(t) }

        // The end of the list on screen counts as a neighbour too: a missing last tag is a gap.
        if (end) order += END
        val shown = if (end) visible + END else visible
        // Gaps between visible neighbours that are both known, in the stored order.
        val knownVisible = shown.filter { idx(it) >= 0 }
        var reordered = false
        for ((a, b) in knownVisible.zipWithNext()) {
            val ia = idx(a); val ib = idx(b)
            if (ib < ia) { reordered = true; continue }
            val missing = order.subList(ia + 1, ib).filter { it !in visible }
            if (missing.isEmpty()) continue
            val newBetween = shown.subList(shown.indexOf(a) + 1, shown.indexOf(b)).filter { idx(it) < 0 }
            val renameTo = if (missing.size == 1 && newBetween.size == 1) newBetween[0] else null
            for (t in missing) {
                when (suspect(db, t, renameTo)) {
                    Outcome.Deleted -> order.remove(t)
                    Outcome.Renamed -> order[order.indexOf(t)] = renameTo!!
                    Outcome.Pending -> {}
                }
            }
        }

        order.remove(END)
        // Merge the visible list into the stored order.
        if (reordered) {
            // The user reordered tags: the visible run wins, hidden tags keep their place after it.
            val firstAt = order.indexOfFirst { it in visible }.coerceAtLeast(0)
            order.removeAll(visible.toSet())
            order.addAll(firstAt.coerceAtMost(order.size), visible)
        } else {
            for ((i, t) in visible.withIndex()) {
                if (t in order || pending.values.any { it.renameTo == t }) continue // a pending rename keeps its slot
                val prev = visible.subList(0, i).lastOrNull { it in order }
                val next = visible.subList(i + 1, visible.size).firstOrNull { it in order }
                val at = when {
                    prev != null -> order.indexOf(prev) + 1
                    next != null -> order.indexOf(next)
                    else -> order.size
                }
                order.add(at, t)
            }
        }
        for ((i, t) in order.withIndex()) {
            db.insertWithOnConflict("tag_list", null, ContentValues().apply {
                put("tag", t); put("pos", i); put("last_seen", if (t in visible) now else null)
            }, SQLiteDatabase.CONFLICT_IGNORE)
            db.update("tag_list", ContentValues().apply { put("pos", i); if (t in visible) put("last_seen", now) }, "tag = ?", arrayOf(t))
        }
    }

    private enum class Outcome { Pending, Deleted, Renamed }

    private fun suspect(db: SQLiteDatabase, tag: String, renameTo: String?): Outcome {
        // The user just deleted this one themselves: no need to wait for a second look.
        deleteAsked?.let { (t, at) ->
            if (t == tag && renameTo == null && System.currentTimeMillis() - at < 5 * 60_000L) {
                deleteAsked = null
                pending.remove(tag)
                delete(db, tag, "deleted in Pokémon GO")
                return Outcome.Deleted
            }
        }
        val p = pending[tag]
        if (p == null || p.renameTo != renameTo) {
            pending[tag] = Pending(visit, renameTo)
            ActivityLog.add(
                if (renameTo != null) "Tag \"$tag\" looks renamed to \"$renameTo\"; confirming next time a tag list is open"
                else "Tag \"$tag\" is missing from the tag list; confirming next time a tag list is open",
            )
            return Outcome.Pending
        }
        if (p.visit == visit) return Outcome.Pending
        pending.remove(tag)
        return if (renameTo != null) {
            rename(db, tag, renameTo); Outcome.Renamed
        } else {
            delete(db, tag, "deleted in Pokémon GO"); Outcome.Deleted
        }
    }

    private fun rename(db: SQLiteDatabase, from: String, to: String) {
        db.execSQL("UPDATE OR IGNORE pokemon_tag SET tag = ? WHERE tag = ?", arrayOf(to, from))
        db.delete("pokemon_tag", "tag = ?", arrayOf(from))
        db.delete("tag_list", "tag = ?", arrayOf(to))
        db.update("tag_list", ContentValues().apply { put("tag", to) }, "tag = ?", arrayOf(from))
        db.delete("counter", "key = ?", arrayOf("tag:$from"))
        ActivityLog.add("Tag \"$from\" was renamed to \"$to\"")
    }

    private fun delete(db: SQLiteDatabase, tag: String, why: String) {
        val n = db.delete("pokemon_tag", "tag = ?", arrayOf(tag))
        db.delete("tag_list", "tag = ?", arrayOf(tag))
        db.delete("counter", "key = ?", arrayOf("tag:$tag"))
        ActivityLog.add("Tag \"$tag\" $why: removed from $n Pokémon")
    }

    // ---- storage searches ----

    /**
     * The stored tag a storage search is for: only `#Tag` searches (a plain word is one of the
     * game's keywords), and only a single tag (no `&`, `,` combinations).
     */
    fun searchedTag(db: SQLiteDatabase, query: String): String? {
        val q = query.trim()
        // "favorite" is also one of the game's own search keywords: same filter.
        if (isFavorites(q)) return FAVORITES
        if (!q.startsWith("#") || q.drop(1).any { it in "#&,;:!|" }) return null
        return match(db, q.drop(1).trim())
    }

    /** `cards`: rows identified for the cards visible right now. */
    fun onSearch(db: SQLiteDatabase, tag: String, results: Int, cards: List<Long>, now: Long) {
        if (tag == FAVORITES) return onFavorites(db, results, cards, now)
        db.insertWithOnConflict("counter", null, ContentValues().apply {
            put("key", "tag:$tag"); put("value", results); put("at", now)
        }, SQLiteDatabase.CONFLICT_REPLACE)
        if (results == 0) {
            pending.remove(tag)
            val n = db.delete("pokemon_tag", "tag = ?", arrayOf(tag))
            if (n > 0) ActivityLog.add("No Pokémon have tag \"$tag\" any more: removed it from $n")
            return
        }
        val s = search?.takeIf { it.tag == tag && now - it.at < SESSION_MS } ?: Search(tag, now).also { search = it }
        s.at = now
        var added = 0
        for (id in cards) {
            s.seen += id
            added += if (db.insertWithOnConflict("pokemon_tag", null, ContentValues().apply {
                    put("pokemon_id", id); put("tag", tag)
                }, SQLiteDatabase.CONFLICT_IGNORE) > 0) 1 else 0
        }
        if (added > 0) ActivityLog.add("Tag \"$tag\": added to $added Pokémon shown in the search")

        val ours = db.rawQuery(
            "SELECT t.pokemon_id, CASE WHEN p.species_id = '?' THEN p.nickname ELSE p.species_id END, p.cp FROM pokemon_tag t JOIN pokemon p ON p.id = t.pokemon_id WHERE t.tag = ? AND p.gone_at IS NULL",
            arrayOf(tag),
        ).use { c -> buildList { while (c.moveToNext()) add(Triple(c.getLong(0), c.getString(1), c.getInt(2))) } }
        val lost = ours.filter { it.first !in s.seen }
        if (lost.isEmpty()) return
        if (s.seen.size >= results) {
            // Every result has been seen: the others really don't have the tag any more.
            for (l in lost) db.delete("pokemon_tag", "pokemon_id = ? AND tag = ?", arrayOf(l.first.toString(), tag))
            ActivityLog.add("Tag \"$tag\" no longer on: " + lost.joinToString { "${it.second} CP${it.third}" })
        } else if (!s.warned && ours.size > results) {
            s.warned = true
            ActivityLog.add("Tag \"$tag\": the game shows $results, OverPoke had ${ours.size}. Scroll through the results so OverPoke can see which lost it")
        }
    }

    /** The storage filtered to favourites: same logic as a tag search, on the `favorite` column. */
    private fun onFavorites(db: SQLiteDatabase, results: Int, cards: List<Long>, now: Long) {
        db.insertWithOnConflict("counter", null, ContentValues().apply {
            put("key", "favorites"); put("value", results); put("at", now)
        }, SQLiteDatabase.CONFLICT_REPLACE)
        val s = search?.takeIf { it.tag == FAVORITES && now - it.at < SESSION_MS } ?: Search(FAVORITES, now).also { search = it }
        s.at = now
        s.seen += cards
        var added = 0
        for (id in cards) added += db.update("pokemon", ContentValues().apply { put("favorite", 1) }, "id = ? AND favorite = 0", arrayOf(id.toString()))
        if (added > 0) ActivityLog.add("★ $added Pokémon marked favourite (shown in the favourites search)")
        if (results == 0 || s.seen.size >= results) {
            val keep = s.seen.joinToString(",").ifEmpty { "-1" }
            val n = db.update("pokemon", ContentValues().apply { put("favorite", 0) }, "favorite = 1 AND gone_at IS NULL AND id NOT IN ($keep)", null)
            if (n > 0) ActivityLog.add("★ $n Pokémon are no longer favourites")
        }
    }
}
