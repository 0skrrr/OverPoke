package app.overpoke.capture

import android.content.Context
import app.overpoke.core.NativeCore
import app.overpoke.data.Db
import org.json.JSONArray
import org.json.JSONObject

/**
 * Live matchup overlay during a trainer or Team GO Rocket battle (the user chose to have this,
 * see docs/tos-compliance.md). Reads only what the battle screen shows — my active Pokémon's
 * name and CP, my benched Pokémon's CPs, the opponent's species and CP — and ranks my three
 * against the current opponent. It never touches the game: no taps, no input.
 */
class BattleLive(private val ctx: Context) {
    /** My team in this battle, keyed by CP (as the battle screen shows it) → saved row id. */
    private val team = linkedMapOf<Int, Long?>()
    private var lastSeen = 0L
    private var lastKey: String? = null
    private var lastText: String? = null
    /** Rocket opponent the storage counters were last worked out for ("name|cp"). */
    private var countersFor: String? = null

    /** Best three from storage against a Rocket opponent: (bubble line, in-game search). */
    data class Counters(val enemy: String, val names: List<String>, val search: String)

    /** Set when a new Rocket opponent was identified; the service takes it (notification + copy). */
    var newCounters: Counters? = null

    /** The party last seen on "Choose your party": (CP, OverPoke ID) per slot. Survives [reset]
     *  (the Rocket VS screen comes after it) and fills in team members the bench never shows clearly. */
    private var party: List<Pair<Int, Int?>> = emptyList()
    private var partyAt = 0L

    /** Read a "Choose your party" frame; returns whether it was one. */
    fun onPartyScreen(ocrText: String, now: Long): Boolean {
        val arr = NativeCore.battleParty(ocrText).takeIf { it != "null" }?.let(::JSONArray) ?: return false
        val slots = (0 until arr.length()).map { arr.getJSONObject(it) }
            .map { it.getInt("cp") to (if (it.isNull("oid")) null else it.getInt("oid")) }
            .filter { it.first > 0 }
        if (slots.isNotEmpty()) { party = slots; partyAt = now }
        return true
    }

    /** The grunt's type hint: the best three from storage against that type, as a CP search. */
    fun typeCounters(type: String): Counters? {
        val ids = poolIds()
        if (ids.isEmpty()) return null
        val r = NativeCore.typeCounters(type, TYPE_FOE_CP, ownedJson(ids).toString(), 3).takeIf { it != "null" }?.let(::JSONObject) ?: return null
        val picks = r.getJSONArray("picks")
        val top = (0 until picks.length()).map { picks.getJSONObject(it) }
        if (top.isEmpty()) return null
        val search = top.map { "cp${it.getInt("cp")}" }.distinct().joinToString(",")
        val label = type.replaceFirstChar { it.uppercase() } + "-type grunt"
        return Counters(label, top.map { "${it.getString("speciesName")} ${it.getInt("cp")}" }, search)
    }

    /** A new battle is starting (party picker or Rocket intro seen). */
    fun reset() {
        team.clear()
        lastKey = null
        lastText = null
        countersFor = null
    }

    /** Whether [text] is a readable battle screen (both sides' names and CPs in the top bar). */
    fun isBattle(text: String): Boolean = NativeCore.battleScreen(text) != "null"

    /**
     * Read one battle frame's text. Returns the bubble text, or null when the frame isn't a
     * readable battle screen (keep showing the previous ranking).
     */
    fun onFrame(ocrText: String, now: Long, rocket: Boolean): String? {
        if (now - lastSeen > STALE_MS) reset()
        val b = NativeCore.battleScreen(ocrText).takeIf { it != "null" }?.let(::JSONObject) ?: return null
        lastSeen = now
        val myCp = if (b.isNull("myCp")) null else b.getInt("myCp")
        val myOid = if (b.isNull("myOid")) null else b.getInt("myOid")
        val myName = if (b.isNull("myName")) null else b.getString("myName")
        if (myCp != null && (myCp in team || team.size < 3)) team[myCp] = team[myCp] ?: resolve(myCp, myOid, myName)
        // The party picked just before: if the active Pokémon is in it, that's the whole team.
        if (myCp != null && team.size < 3 && now - partyAt < PARTY_MS && party.any { it.first == myCp }) {
            for ((cp, oid) in party) if (cp !in team && team.size < 3) team[cp] = resolve(cp, oid, null)
        }
        val bench = b.getJSONArray("bench")
        for (i in 0 until bench.length()) bench.getInt(i).let { cp -> if (cp !in team && team.size < 3) team[cp] = resolve(cp, null, null) }
        val ids = team.values.filterNotNull().distinct()
        val theirName = b.getString("theirName")
        val theirCp = b.getInt("theirCp")
        // A Rocket Pokémon identified: rank the whole storage (not just the three in battle) so
        // the next battle against this grunt can use the best counters.
        if (rocket && countersFor != "$theirName|$theirCp") {
            countersFor = "$theirName|$theirCp"
            storageCounters(theirName, theirCp)?.let { newCounters = it }
        }
        // None of my team matched a saved Pokémon (not scanned yet, or two with the same CP):
        // say so instead of staying silent, so it's clear the overlay is running.
        if (ids.isEmpty()) return "vs $theirName CP $theirCp\n(your team isn't in OverPoke yet —\nopen each one's page once)"
        val key = "$ids|$theirName|$theirCp|$myCp"
        if (key == lastKey) return lastText
        val mine = ownedJson(ids)
        val r = NativeCore.liveMatchup(mine.toString(), theirName, theirCp, rocket, SHIELDS).takeIf { it != "null" }?.let(::JSONObject)
            ?: return "vs $theirName CP $theirCp\n(species not recognised)"
        val activeId = myCp?.let { team[it] }
        val rows = r.getJSONArray("mine")
        val text = buildString {
            append("vs ${r.getString("enemyName")} CP $theirCp · $SHIELDS shields")
            for (i in 0 until rows.length()) {
                val m = rows.getJSONObject(i)
                val active = m.optLong("id") == activeId
                fun pct(k: String) = (m.getDouble(k) * 100).toInt()
                // Their moves are hidden: the verdict has to hold for every moveset they may have.
                val verdict = when (m.getString("verdict")) {
                    "win" -> "✓ wins (${pct("myHpLeft")}%+ left)"
                    "lose" -> "✗ loses (them ${pct("bestTheirHpLeft")}%+)"
                    else -> "~ depends on their moves"
                }
                append("\n${if (active) "▶" else "${i + 1}."} ${m.getString("speciesName")}  $verdict")
            }
            if (team.size < 3) append("\n(${team.size}/3 of your team seen)")
        }
        lastKey = key
        lastText = text
        return text
    }

    /** My strongest stored Pokémon ranked against [theirName]; the top three as a CP search. */
    private fun storageCounters(theirName: String, theirCp: Int): Counters? {
        val ids = poolIds()
        if (ids.isEmpty()) return null
        val r = NativeCore.liveMatchup(ownedJson(ids).toString(), theirName, theirCp, true, SHIELDS).takeIf { it != "null" }?.let(::JSONObject) ?: return null
        val rows = r.getJSONArray("mine")
        val top = (0 until minOf(3, rows.length())).map { rows.getJSONObject(it) }
        if (top.isEmpty()) return null
        // Exact CPs joined with "," (OR in the game's search) pick out these very Pokémon.
        val search = top.map { "cp${it.getInt("cp")}" }.distinct().joinToString(",")
        return Counters(r.getString("enemyName"), top.map { "${it.getString("speciesName")} ${it.getInt("cp")}" }, search)
    }

    /** The strongest stored Pokémon (the candidates for counters). */
    private fun poolIds(): List<Long> = Db.get(ctx).readableDatabase.rawQuery(
        "SELECT id FROM pokemon WHERE gone_at IS NULL AND species_id != '?' ORDER BY cp DESC LIMIT $POOL", null,
    ).use { c -> buildList { while (c.moveToNext()) add(c.getLong(0)) } }

    /** The saved Pokémon in this battle: by its OverPoke name if readable, else its exact CP. */
    private fun resolve(cp: Int, oid: Int?, name: String?): Long? {
        val db = Db.get(ctx).readableDatabase
        oid?.let { o ->
            db.rawQuery("SELECT id FROM pokemon WHERE oid = ? AND gone_at IS NULL", arrayOf(o.toString())).use { c -> if (c.moveToFirst()) return c.getLong(0) }
        }
        val rows = db.rawQuery("SELECT id, nickname FROM pokemon WHERE cp = ? AND gone_at IS NULL AND species_id != '?'", arrayOf(cp.toString())).use { c ->
            buildList { while (c.moveToNext()) add(c.getLong(0) to c.getString(1)) }
        }
        if (rows.size == 1) return rows[0].first
        val n = name?.let { app.overpoke.data.Fuzzy.norm(it) } ?: return null
        return rows.firstOrNull { it.second?.let(app.overpoke.data.Fuzzy::norm) == n }?.first
    }

    private fun ownedJson(ids: List<Long>): JSONArray {
        val out = JSONArray()
        val marks = ids.joinToString(",") { "?" }
        Db.get(ctx).readableDatabase.rawQuery(
            """SELECT id, species_id, cp, iv_atk, iv_def, iv_sta, iv_exact, fast_move, charged_move1, charged_move2, shadow
               FROM pokemon WHERE id IN ($marks)""",
            ids.map { it.toString() }.toTypedArray(),
        ).use { c ->
            while (c.moveToNext()) {
                val exact = c.getInt(6) == 1 && !c.isNull(3)
                out.put(JSONObject().apply {
                    put("id", c.getLong(0)); put("species", c.getString(1)); put("cp", c.getInt(2))
                    put("iv", if (exact) JSONArray(listOf(c.getInt(3), c.getInt(4), c.getInt(5))) else JSONObject.NULL)
                    put("fast", if (c.isNull(7)) JSONObject.NULL else c.getString(7))
                    put("charged", JSONArray(listOfNotNull(c.getString(8), c.getString(9))))
                    put("shadow", c.getInt(10) == 1)
                })
            }
        }
        return out
    }

    companion object {
        /** A battle screen unseen this long means the battle is over. */
        private const val STALE_MS = 90_000L
        /** Trainer battles and Team GO Rocket battles both start with 2 shields each. */
        private const val SHIELDS = 2
        /** Strongest stored Pokémon considered for Rocket counters. */
        private const val POOL = 120
        /** A party picked this long before the battle frame still counts as this battle's team. */
        private const val PARTY_MS = 5 * 60_000L
        /** Grunt Pokémon's displayed CP is inflated; for ranking only the type matters much. */
        private const val TYPE_FOE_CP = 3000
    }
}
