package app.overpoke.capture

import android.content.Context
import java.io.File

/** Settings stored on the phone. */
object Prefs {
    private fun sp(ctx: Context) = ctx.getSharedPreferences("overpoke", Context.MODE_PRIVATE)
    fun saveUnknown(ctx: Context) = sp(ctx).getBoolean("save_unknown", true)
    fun setSaveUnknown(ctx: Context, on: Boolean) = sp(ctx).edit().putBoolean("save_unknown", on).apply()
    /** Audit mode: save a picture every 2 s, named with what OverPoke thinks the screen is. */
    fun audit(ctx: Context) = sp(ctx).getBoolean("audit", false)
    fun setAudit(ctx: Context, on: Boolean) = sp(ctx).edit().putBoolean("audit", on).apply()

    /** Live matchup ranking in the bubble during battles (the user's choice; see docs/tos-compliance.md). */
    fun battleOverlay(ctx: Context) = sp(ctx).getBoolean("battle_overlay", true)
    fun setBattleOverlay(ctx: Context, on: Boolean) = sp(ctx).edit().putBoolean("battle_overlay", on).apply()

    /** Copy suggested OverPoke nicknames to the clipboard when a Pokémon's IVs are exact. */
    fun copyNames(ctx: Context) = sp(ctx).getBoolean("copy_names", true)
    fun setCopyNames(ctx: Context, on: Boolean) = sp(ctx).edit().putBoolean("copy_names", on).apply()

    /** Automatic purpose thresholds (see core naming::Rules). */
    fun xxBelow(ctx: Context) = sp(ctx).getInt("xx_below", 90)
    fun raidMin(ctx: Context) = sp(ctx).getInt("raid_min", 91)
    fun pvpLimit(ctx: Context) = sp(ctx).getInt("pvp_limit", 50)
    fun keepSpecial(ctx: Context) = sp(ctx).getBoolean("keep_special", true)
    fun setRules(ctx: Context, xxBelow: Int, raidMin: Int, pvpLimit: Int, keepSpecial: Boolean) = sp(ctx).edit()
        .putInt("xx_below", xxBelow).putInt("raid_min", raidMin).putInt("pvp_limit", pvpLimit)
        .putBoolean("keep_special", keepSpecial).apply()

    /** Types boosted by the weather, from the last weather screen; forgotten after an hour. */
    fun boostedTypes(ctx: Context): String {
        val at = sp(ctx).getLong("boosted_at", 0)
        return if (System.currentTimeMillis() - at < 60 * 60 * 1000L) sp(ctx).getString("boosted", "") ?: "" else ""
    }
    fun setBoostedTypes(ctx: Context, types: String) =
        sp(ctx).edit().putString("boosted", types).putLong("boosted_at", System.currentTimeMillis()).apply()
}

/**
 * Pictures of screens OverPoke didn't recognise, kept in the app's own folder
 * (Android/data/app.overpoke/files/unknown). Used only to teach the screen classifier;
 * deleted with the app or with "Clear".
 */
object UnknownFrames {
    fun dir(ctx: Context): File = File(ctx.getExternalFilesDir(null), "unknown").apply { mkdirs() }
    fun count(ctx: Context) = dir(ctx).listFiles()?.size ?: 0
    fun clear(ctx: Context) = dir(ctx).listFiles()?.forEach { it.delete() }
}

/**
 * Audit pictures (Android/data/app.overpoke/files/audit): one frame every 2 s while audit mode is
 * on, named `audit_<time>_<label>_near-<nearest>_d<distance>.jpg`, to check the classifier.
 * Capped so it can never fill the phone.
 */
object AuditFrames {
    const val MAX_FILES = 1500
    fun dir(ctx: Context): File = File(ctx.getExternalFilesDir(null), "audit").apply { mkdirs() }
    fun count(ctx: Context) = dir(ctx).listFiles()?.size ?: 0
    fun clear(ctx: Context) = dir(ctx).listFiles()?.forEach { it.delete() }
    fun trim(ctx: Context) {
        val files = dir(ctx).listFiles() ?: return
        if (files.size > MAX_FILES) files.sortedBy { it.name }.take(files.size - MAX_FILES).forEach { it.delete() }
    }
}
