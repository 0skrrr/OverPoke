package app.overpoke

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import app.overpoke.capture.CaptureService
import app.overpoke.ui.OverPokeApp

/** The offline viewer: browse everything OverPoke has saved, plus game data and calculators. */
class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 2)
        }
        setContent { OverPokeApp() }
        Thread {
            // One-time data repairs: a failure is logged, never allowed to close the app.
            runCatching { app.overpoke.data.PokemonStore.cleanupDuplicatesOnce(this) }
                .onFailure { android.util.Log.w("OverPoke", "cleanup failed", it) }
            runCatching { app.overpoke.data.PokemonStore.applyRuleUpdateOnce(this) }
                .onFailure { android.util.Log.w("OverPoke", "rule update failed", it) }
        }.start()
    }

    // While OverPoke's own screen is open the capture (if the whole screen is shared) would see
    // OverPoke itself: skip those frames entirely (no reading, no audit pictures).
    override fun onResume() {
        super.onResume()
        CaptureService.ownScreenVisible = true
    }

    override fun onPause() {
        CaptureService.ownScreenVisible = false
        super.onPause()
    }

    companion object {
        fun captureIntent(activity: ComponentActivity): Intent =
            activity.getSystemService(MediaProjectionManager::class.java).createScreenCaptureIntent()

        fun stopCapture(activity: ComponentActivity) {
            activity.startService(Intent(activity, CaptureService::class.java).setAction(CaptureService.ACTION_STOP))
        }
    }
}
