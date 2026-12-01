package app.overpoke.capture

import android.graphics.Bitmap

object FriendLevel {
    /**
     * A friend's level and XP are written in their team colour (red, yellow, blue) over a pale,
     * coloured background, and OCR often misses them. Re-read just that corner with colour turned
     * into black ink: any strongly coloured pixel is text, everything else white.
     */
    fun fill(ocr: Ocr, bmp: Bitmap, text: String, facts: org.json.JSONArray) {
        val fp = (0 until facts.length()).map { facts.getJSONObject(it) }.firstOrNull { it.getString("kind") == "friendProfile" } ?: return
        if (!fp.isNull("level")) return
        val label = text.lineSequence().firstOrNull { it.substringAfter('\t').replace(" ", "").uppercase().contains("FRIENDSHIPLEVEL") } ?: return
        val box = label.substringBefore('\t').split(' ').mapNotNull { it.toFloatOrNull() }
        if (box.size != 4) return
        val (w, h) = bmp.width to bmp.height
        val y0 = ((box[1] - 0.035f) * h).toInt().coerceIn(0, h - 1)
        val y1 = ((box[3] + 0.05f) * h).toInt().coerceIn(y0 + 1, h)
        val x1 = (box[0] * w).toInt().coerceIn(1, w)
        val px = IntArray(x1 * (y1 - y0))
        bmp.getPixels(px, 0, x1, 0, y0, x1, y1 - y0)
        for (i in px.indices) {
            val c = px[i]
            val r = (c shr 16) and 0xff; val g = (c shr 8) and 0xff; val b = c and 0xff
            px[i] = if (maxOf(r, g, b) - minOf(r, g, b) > 64) android.graphics.Color.BLACK else android.graphics.Color.WHITE
        }
        val ink = Bitmap.createBitmap(px, x1, y1 - y0, Bitmap.Config.ARGB_8888)
        val big = Bitmap.createScaledBitmap(ink, x1 * 2, (y1 - y0) * 2, true)
        try {
            val again = ocr.read(big).lineSequence().map { it.substringAfter('\t') }.toList()
            again.firstNotNullOfOrNull { Regex("(?i)level\\s*(\\d{1,2})\\b").find(it)?.groupValues?.get(1)?.toInt() }
                ?.takeIf { it in 1..80 }?.let { fp.put("level", it) }
            again.firstNotNullOfOrNull { Regex("([\\d,]{3,})\\s*[XХ]P").find(it)?.groupValues?.get(1)?.replace(",", "")?.toLongOrNull() }
                ?.let { if (fp.isNull("xp")) fp.put("xp", it) }
        } finally {
            ink.recycle(); big.recycle()
        }
    }
}
