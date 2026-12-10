package app.v2open

import android.content.res.Configuration
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import app.v2open.core.Model
import app.v2open.ui.Root

class MainActivity : ComponentActivity() {
    companion object {
        /** The widget's button when VPN consent is still missing: open the app and connect. */
        const val ACTION_CONNECT = "app.v2open.CONNECT"

        /**
         * One model per process. Rotation, dark mode or a language change recreate the activity; a new
         * model each time lost the page and sheet and left the old one's poller running.
         */
        private var shared: Model? = null
    }

    private lateinit var model: Model

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        model = shared ?: Model(applicationContext).also { it.boot(); shared = it }
        if (savedInstanceState == null) handleLink(intent) // not again after rotation
        val consent = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
            model.onVpnPermission(it.resultCode == RESULT_OK)
        }
        val notifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }
        model.requestVpnPermission = { intent ->
            // The tunnel shows an ongoing notification; ask once, alongside the VPN consent.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
            ) notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
            consent.launch(intent)
        }
        model.systemLight = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) != Configuration.UI_MODE_NIGHT_YES
        setContent {
            val light = model.themeLight
            LaunchedEffect(light) {
                val style = if (light) SystemBarStyle.light(0, 0) else SystemBarStyle.dark(0)
                enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            }
            Root(remember { model })
        }
    }

    override fun onStart() {
        super.onStart()
        model.onForeground()
    }

    override fun onStop() {
        super.onStop()
        model.foreground = false
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleLink(intent)
    }

    /** `v2open://import?text=…` (like the Mac app) and text shared from another app import the payload. */
    private fun handleLink(intent: Intent?) {
        if (intent?.action == ACTION_CONNECT) {
            model.go("home")
            model.connectWhenReady()
            return
        }
        if (intent?.action == Intent.ACTION_SEND) {
            val shared = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
            if (shared.isNotBlank()) {
                model.go("configs")
                model.importText(shared)
            }
            return
        }
        val uri = intent?.data ?: return
        if (uri.scheme != "v2open") return
        // Without `text=` the Mac imports the whole URL; so does Android now.
        val text = uri.getQueryParameter("text").orEmpty().ifBlank { uri.toString() }
        model.go("configs")
        model.importText(text)
    }
}
