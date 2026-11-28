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

    /** A new battle is starting (party picker or Rocket intro seen). */
    fun reset() {
        team.clear()
        lastKey = null
        lastText = null
    }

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
        val bench = b.getJSONArray("bench")
        for (i in 0 until bench.length()) bench.getInt(i).let { cp -> if (cp !in team && team.size < 3) team[cp] = resolve(cp, null, null) }
        val ids = team.values.filterNotNull().distinct()
        if (ids.isEmpty()) return null
        val theirName = b.getString("theirName")
        val theirCp = b.getInt("theirCp")
        val key = "$ids|$theirName|$theirCp|$myCp"
        if (key == lastKey) return lastText
        val mine = ownedJson(ids)
        val r = NativeCore.liveMatchup(mine.toString(), theirName, theirCp, rocket, SHIELDS).takeIf { it != "null" }?.let(::JSONObject) ?: return null
        val activeId = myCp?.let { team[it] }
        val rows = r.getJSONArray("mine")
        val text = buildString {
            append("vs ${r.getString("enemyName")} CP $theirCp")
            for (i in 0 until rows.length()) {
                val m = rows.getJSONObject(i)
                val active = m.optLong("id") == activeId
                val verdict = if (m.getBoolean("win")) "✓ ${(m.getDouble("myHpLeft") * 100).toInt()}% left" else "✗ them ${(m.getDouble("theirHpLeft") * 100).toInt()}%"
                append("\n${if (active) "▶" else "${i + 1}."} ${m.getString("speciesName")}  $verdict")
            }
            if (team.size < 3) append("\n(${team.size}/3 of your team seen)")
        }
        lastKey = key
        lastText = text
        return text
    }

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
        private const val SHIELDS = 1
    }
}
