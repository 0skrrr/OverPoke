package app.overpoke.core

import java.nio.ByteBuffer

/** Bridge to the Rust core (`core/overpoke-jni`). */
object NativeCore {
    init {
        System.loadLibrary("overpoke")
    }

    /** Packed result, decode with [FrameResult.of]. Returns -1 for an invalid buffer. */
    @JvmStatic
    external fun analyzeFrame(buffer: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int): Long

    @JvmStatic
    private external fun labels(): String

    /** For a stable unknown frame: true if it should be saved for training (not a near-duplicate). */
    @JvmStatic external fun claimUnknownSave(): Boolean

    // ---- viewer queries (JSON strings, see core/overpoke-jni/src/query.rs)
    @JvmStatic external fun speciesIndex(): String
    @JvmStatic external fun speciesDetail(id: String): String
    /** kind: 0 normal, 1 lucky, 2 shadow, 3 purified. 0 for unknown numbers. */
    @JvmStatic external fun ivSolve(id: String, cp: Int, hp: Int, stardust: Int, ivFloor: Int, kind: Int): String
    @JvmStatic external fun typeChart(): String
    @JvmStatic external fun dataSource(): String
    /** OCR lines (`l t r b<TAB>text`, normalised) of a detail page → JSON scan result or "null". */
    @JvmStatic external fun scanDetail(ocr: String): String
    /** Encounter-screen IV estimate. source: wild|shadow|raid|research; boosted: "normal,rock" or "". */
    @JvmStatic external fun scanEncounter(ocr: String, source: String, boosted: String): String
    /** Nickname suggestion JSON {name, purpose, purposeName}. purpose: letter or "" for automatic. */
    @JvmStatic external fun suggestName(
        atk: Int, def: Int, sta: Int, great: Int, ultra: Int, flags: Int, oid: Int, purpose: String,
        xxBelow: Int, raidMin: Int, pvpLimit: Int, keepSpecial: Boolean,
    ): String
    @JvmStatic external fun parseName(name: String): String
    /** Vivillon pattern index of an icon fingerprint among learned `[[pattern, [fp…]], …]`, or -1. */
    @JvmStatic external fun classifyPattern(fp: String, learned: String): Int
    /** OverPoke names visible anywhere in the OCR lines: JSON array of {oid, iv, purpose}. */
    @JvmStatic external fun findNames(ocr: String): String
    /** Partly visible detail page: JSON {species: [ids consistent with candy/types], weight, height}. */
    @JvmStatic external fun identifyPartial(ocr: String): String
    /** Scrolled detail page vs the remembered species: JSON {consistent, oid, moves, caught…} or "null". */
    @JvmStatic external fun scanScrolled(ocr: String, speciesId: String): String
    /** Best raid counters from my Pokémon: JSON array. tier 1/3/5, 6 = mega, 7 = legendary mega. */
    /** Suggested team for "great" / "ultra" / "master" from the user's Pokémon (same JSON as raidCounters). */
    @JvmStatic external fun leagueTeam(league: String, owned: String, n: Int, ready: Boolean): String
    @JvmStatic external fun raidCounters(bossId: String, tier: Int, weather: String, owned: String, n: Int): String
    /** Expected raid result for parties used in order: `[[{tdo, seconds}…]…]` → JSON object. */
    @JvmStatic external fun raidOutlook(tier: Int, parties: String): String
    /** Gym battle screen (lobby / VS / next up / battle / won) read from OCR: JSON with "kind", or "null". */
    @JvmStatic external fun gymScreen(ocr: String): String
    /** Best attackers vs a gym defender (raid damage model, no shields): {enemy, enemyName, picks} or "null". */
    @JvmStatic external fun gymCounters(name: String, cp: Int, weather: String, owned: String, n: Int): String
    /** Raid boss on a raid screen / lobby: {speciesId, speciesName, cp, tier, tierFromCp} or "null". */
    @JvmStatic external fun raidBoss(ocr: String): String
    /** 1-v-1 ratings of my Pokémon against each opponent species (planning only): JSON array. */
    /** Battle screen (my active name/CP, bench CPs, opponent species/CP): JSON or "null". */
    @JvmStatic external fun battleScreen(ocr: String): String
    /** "Choose your party" screen: [{cp, name, oid}…] left to right, or "null". */
    @JvmStatic external fun battleParty(ocr: String): String
    /** A Rocket grunt's type hint ("super effective against Bug-type Pokémon"): the type, or "". */
    @JvmStatic external fun typeHint(ocr: String): String
    /** Best stored attackers against a Pokémon of [type]: {type, picks:[…]} or "null". */
    @JvmStatic external fun typeCounters(type: String, cp: Int, owned: String, n: Int): String
    /** My battling Pokémon rated 1-v-1 against the opponent on screen: JSON or "null". */
    @JvmStatic external fun liveMatchup(mine: String, theirName: String, theirCp: Int, rocket: Boolean, shields: Int): String
    @JvmStatic external fun matchups(league: String, mine: String, enemies: String, shields: Int): String
    /** Tracker facts (counters, friends, gifts, items, eggs, stats) for a classified screen: JSON array. */
    @JvmStatic external fun scanFacts(label: String, ocr: String): String

    /** Multi-select storage: `[[cp, selected], …]` per card from the card tint. */
    @JvmStatic external fun gridSelection(ocr: String, buffer: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int): String

    /** Whether a stored weight/height is possible for the species ("" = unknown). */
    @JvmStatic external fun sizePlausible(speciesId: String, weight: String, height: String): Boolean

    /** The screen a page really is, judged by its text; "" = trust the classifier. */
    @JvmStatic external fun contentLabel(ocr: String): String

    /** Gym badge tier on a gym badge page (frame colour): 0 none, 1 bronze, 2 silver, 3 gold, -1 unknown. */
    @JvmStatic external fun gymTier(ocr: String, buffer: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int): Int
    /** Detail page plus appraisal bars when visible; `buffer` is the RGBA frame the OCR came from. */
    /** `prefer`: species id of the Pokémon whose page was open moments ago ("" = none). */
    @JvmStatic external fun scanScreen(ocr: String, buffer: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int, prefer: String): String

    /** Screen labels; the index matches [FrameResult.label]. */
    val screenLabels: List<String> by lazy { labels().split('\n') }
}

/** Decoded result of [NativeCore.analyzeFrame]. */
@JvmInline
value class FrameResult(private val packed: Long) {
    val valid get() = packed >= 0
    val distance get() = (packed and 0xFFFF_FFFFL).toInt()
    private val nearestIdx: Int? get() = ((packed ushr 32) and 0xFFFF).toInt().takeIf { it != 0xFFFF }
    val changed get() = (packed ushr 48) and 1L == 1L
    /** The nearest screen is close enough to trust. */
    val known get() = (packed ushr 49) and 1L == 1L
    val label: Int? get() = nearestIdx.takeIf { known }

    /** Closest screen label even when not trusted (used to name saved unknown frames). */
    val nearestName: String get() = nearestIdx?.let { NativeCore.screenLabels.getOrNull(it) } ?: "none"
    val labelName: String get() = if (known) nearestName else "unknown"

    companion object {
        fun of(packed: Long) = FrameResult(packed)
    }
}
