package app.overpoke.capture

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** What OverPoke recently read, saved and copied (in memory, shown in the Capture tab). */
object ActivityLog {
    private const val MAX = 100
    private val lines = ArrayDeque<String>()
    private val fmt = SimpleDateFormat("HH:mm:ss", Locale.US)

    /** Also kept in files/activity.log (last ~500 lines) so it survives restarts and can be checked. */
    @Volatile var file: java.io.File? = null

    @Synchronized
    fun add(text: String) {
        val line = "${fmt.format(Date())}  $text"
        lines.addFirst(line)
        while (lines.size > MAX) lines.removeLast()
        android.util.Log.i("OverPoke", text)
        file?.let { f ->
            runCatching {
                f.appendText(SimpleDateFormat("yyyy-MM-dd ", Locale.US).format(Date()) + line + "\n")
                if (f.length() > 64_000) f.writeText(f.readLines().takeLast(500).joinToString("\n") + "\n")
            }
        }
    }

    @Synchronized
    fun recent(n: Int = 40): List<String> = lines.take(n)
}
