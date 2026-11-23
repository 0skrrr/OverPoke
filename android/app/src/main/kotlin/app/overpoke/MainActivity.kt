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
    }

    companion object {
        fun captureIntent(activity: ComponentActivity): Intent =
            activity.getSystemService(MediaProjectionManager::class.java).createScreenCaptureIntent()

        fun stopCapture(activity: ComponentActivity) {
            activity.startService(Intent(activity, CaptureService::class.java).setAction(CaptureService.ACTION_STOP))
        }
    }
}
