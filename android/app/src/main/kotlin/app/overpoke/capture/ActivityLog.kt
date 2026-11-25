package app.overpoke.capture

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** What OverPoke recently read, saved and copied (in memory, shown in the Capture tab). */
object ActivityLog {
    private const val MAX = 100
    private val lines = ArrayDeque<String>()
    private val fmt = SimpleDateFormat("HH:mm:ss", Locale.US)

    @Synchronized
    fun add(text: String) {
        lines.addFirst("${fmt.format(Date())}  $text")
        while (lines.size > MAX) lines.removeLast()
        android.util.Log.i("OverPoke", text)
    }

    @Synchronized
    fun recent(n: Int = 40): List<String> = lines.take(n)
}
