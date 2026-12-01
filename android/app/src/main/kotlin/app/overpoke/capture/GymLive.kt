package app.overpoke.capture

import android.content.Context
import app.overpoke.core.NativeCore
import app.overpoke.ui.ownedBattleJson
import org.json.JSONArray
import org.json.JSONObject

/**
 * Counters for a rival gym's defenders and for a raid boss, from what the screen says (the user
 * chose to have this, see docs/tos-compliance.md). Gym battles have no shields and are fought
 * like raids, so both use the raid damage model, not the PvP simulation of [BattleLive].
 *
 * Gym frames look like encounters, catch screens or Rocket battles to the thumbnail classifier,
 * so they are recognised by their text only: "OPPONENTS … GO BATTLE!", "0 BATTLES WON" (VS),
 * "NEXT UP:", the battle top bar (defender's name above its CP, the timer bubble) and
 * "You defeated this Gym". The raid boss is recognised by its species and CP (which fixes the
 * tier). It never touches the game: the user pastes the copied search themselves.
 */
class GymLive(private val ctx: Context) {
    /** Best six from storage: who they're against, their names, and the in-game CP search. */
    data class Counters(val title: String, val names: List<String>, val search: String)

    /** Set when counters for a new defender / raid boss were worked out; the service takes it. */
    var newCounters: Counters? = null

    /** When a gym screen was last read (0 = not in a gym). */
    private var gymSeen = 0L
    /** When a raid boss screen was last read. */
    private var raidSeen = 0L
    /** The defender or boss the counters were last worked out for ("species|cp"). */
    private var countersFor: String? = null
    private var lastText: String? = null
    private var owned: JSONArray? = null
    private var ownedAt = 0L

    /** A gym battle or raid lobby is going on: frames are read here, not by the PvP overlay. */
    fun active(now: Long) = inGym(now) || inRaid(now)
    fun inGym(now: Long) = gymSeen != 0L && now - gymSeen < GYM_STICKY_MS
    fun inRaid(now: Long) = raidSeen != 0L && now - raidSeen < RAID_STICKY_MS

    /** Bubble text for a gym or raid screen, or null when [ocrText] is neither. */
    fun onFrame(ocrText: String, now: Long): String? {
        NativeCore.gymScreen(ocrText).takeIf { it != "null" }?.let(::JSONObject)?.let { g -> return onGym(g, now) }
        NativeCore.raidBoss(ocrText).takeIf { it != "null" }?.let(::JSONObject)?.let { r -> return onRaid(r, now) }
        return null
    }

    private fun onGym(g: JSONObject, now: Long): String? {
        when (g.getString("kind")) {
            "won" -> {
                val was = inGym(now)
                gymSeen = 0L
                countersFor = null
                return if (was) "🏟 Gym defeated" else null
            }
            "lobby" -> {
                // A new gym visit: counters come once a defender's species is on screen (VS).
                if (!inGym(now)) countersFor = null
                gymSeen = now
                raidSeen = 0L
                val cps = g.getJSONArray("defenders").let { a -> (0 until a.length()).map { a.getInt(it) } }
                return if (cps.isEmpty()) "🏟 Gym battle" else "🏟 Gym: ${cps.size} defender${if (cps.size == 1) "" else "s"} (CP ${cps.joinToString(" · ")})\ncounters show at the VS screen"
            }
            "battle" -> {
                // A raid battle has the same top bar: the raid's own counters stay up.
                if (inRaid(now)) return lastText
                // The timer bubble or an earlier gym screen tells it apart from other battles.
                if (g.isNull("timer") && !inGym(now)) return null
            }
        }
        gymSeen = now
        return defender(g.getString("name"), g.getInt("cp"))
    }

    private fun defender(name: String, cp: Int): String {
        val r = NativeCore.gymCounters(name, cp, Prefs.boostedTypes(ctx), owned().toString(), N)
            .takeIf { it != "null" }?.let(::JSONObject)
            ?: return "🏟 vs $name CP $cp\n(species not recognised)"
        val key = "${r.getString("enemy")}|$cp"
        if (key == countersFor && lastText != null) return lastText!!
        val enemy = "${r.getString("enemyName")} CP $cp"
        return show(key, "🏟 vs $enemy", "Gym: best vs $enemy", r.getJSONArray("picks"))
    }

    private fun onRaid(r: JSONObject, now: Long): String {
        raidSeen = now
        gymSeen = 0L
        val tier = r.getInt("tier")
        val key = "${r.getString("speciesId")}|$tier"
        if (key == countersFor && lastText != null) return lastText!!
        val tierName = when (tier) { 6 -> "Mega"; 7 -> "Legendary mega"; else -> "Tier $tier" } +
            if (r.getBoolean("tierFromCp")) "" else "?"
        val boss = "${r.getString("speciesName")} ($tierName)"
        val picks = JSONArray(NativeCore.raidCounters(r.getString("speciesId"), tier, Prefs.boostedTypes(ctx), owned().toString(), N))
        return show(key, "⚔ Raid: $boss", "Raid: best vs $boss", picks)
    }

    /** Bubble lines for the top picks; a new key also queues the search to copy. */
    private fun show(key: String, head: String, title: String, picks: JSONArray): String {
        val top = (0 until picks.length()).map { picks.getJSONObject(it) }
        val text = if (top.isEmpty()) "$head\n(no saved Pokémon to rank yet)" else buildString {
            append(head)
            top.chunked(2).forEachIndexed { row, pair ->
                append('\n')
                append(pair.mapIndexed { i, p -> "${row * 2 + i + 1}. ${p.getString("speciesName")} ${p.getInt("cp")}" }.joinToString("  ·  "))
            }
        }
        if (key != countersFor && top.isNotEmpty()) {
            // Exact CPs joined with "," (OR in the game's search) pick out these very Pokémon.
            val search = top.map { "cp${it.getInt("cp")}" }.distinct().joinToString(",")
            newCounters = Counters(title, top.map { "${it.getString("speciesName")} ${it.getInt("cp")}" }, search)
        }
        countersFor = key
        lastText = text
        return text
    }

    /** My saved Pokémon for the damage model, re-read at most once a minute. */
    private fun owned(): JSONArray {
        val now = android.os.SystemClock.uptimeMillis()
        owned?.takeIf { now - ownedAt < OWNED_TTL_MS }?.let { return it }
        return ownedBattleJson(ctx).first.also { owned = it; ownedAt = now }
    }

    companion object {
        /** Counters shown: a gym battle party and a raid party both hold six. */
        private const val N = 6
        /** A gym battle with no gym text read this long is over (lobby to battle ~10 s, battle 100 s). */
        private const val GYM_STICKY_MS = 30_000L
        /** A raid lobby lasts up to 2 minutes, then the battle (~3–5 minutes). */
        private const val RAID_STICKY_MS = 120_000L
        private const val OWNED_TTL_MS = 60_000L
    }
}
