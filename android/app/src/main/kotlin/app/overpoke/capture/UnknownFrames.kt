package app.overpoke.capture

import android.content.Context
import java.io.File

/** Settings stored on the phone. */
object Prefs {
    private fun sp(ctx: Context) = ctx.getSharedPreferences("overpoke", Context.MODE_PRIVATE)
    fun saveUnknown(ctx: Context) = sp(ctx).getBoolean("save_unknown", true)
    fun setSaveUnknown(ctx: Context, on: Boolean) = sp(ctx).edit().putBoolean("save_unknown", on).apply()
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
