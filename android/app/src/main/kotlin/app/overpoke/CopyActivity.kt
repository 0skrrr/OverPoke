package app.overpoke

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.os.Bundle
import android.widget.Toast
import app.overpoke.capture.ActivityLog

/**
 * Invisible screen that copies a nickname to the clipboard and closes. Opened from the
 * "Nickname ready" notification: an Activity in front always has clipboard access, unlike a
 * background service on some Android versions.
 */
class CopyActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val text = intent.getStringExtra(EXTRA_TEXT)
        if (text != null) {
            getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("OverPoke nickname", text))
            Toast.makeText(this, "Copied $text: paste it as the nickname", Toast.LENGTH_SHORT).show()
            ActivityLog.add("✂ copied $text (from notification)")
        }
        finish()
    }

    companion object {
        const val EXTRA_TEXT = "text"
    }
}
