package app.overpoke.capture

import android.graphics.Bitmap
import com.google.android.gms.tasks.Tasks
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.TextRecognizer
import com.google.mlkit.vision.text.latin.TextRecognizerOptions

/**
 * On-device text recognition (ML Kit, model bundled in the APK; the app has no network access).
 * The recognizer is created on first use and released with [close], so it costs no memory until
 * OverPoke actually needs to read a screen.
 */
class Ocr {
    private var recognizer: TextRecognizer? = null

    /**
     * Recognise text and return lines in the format the Rust parser expects:
     * `left top right bottom<TAB>text`, coordinates normalised to 0..1, origin top-left.
     * Blocking: call from a background thread.
     */
    fun read(bitmap: Bitmap): String {
        val r = recognizer ?: TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS).also { recognizer = it }
        val text = Tasks.await(r.process(InputImage.fromBitmap(bitmap, 0)))
        val w = bitmap.width.toFloat()
        val h = bitmap.height.toFloat()
        val sb = StringBuilder()
        for (block in text.textBlocks) for (line in block.lines) {
            val b = line.boundingBox ?: continue
            sb.append("%.4f %.4f %.4f %.4f\t%s\n".format(java.util.Locale.US, b.left / w, b.top / h, b.right / w, b.bottom / h, line.text))
        }
        return sb.toString()
    }

    fun close() {
        recognizer?.close()
        recognizer = null
    }
}
