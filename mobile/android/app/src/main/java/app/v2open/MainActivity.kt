package app.v2open

import android.content.Context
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
import app.v2open.core.ImportLinks
import app.v2open.core.Model
import app.v2open.ui.Root

class MainActivity : ComponentActivity() {
    companion object {
        /** The widget's button when VPN consent is still missing: open the app and connect. */
        const val ACTION_CONNECT = "app.v2open.CONNECT"

        /** [ACTION_CONNECT] with the app's private token; only V2Open itself can build it. */
        fun connectIntent(context: Context): Intent =
            Intent(context, MainActivity::class.java).setAction(ACTION_CONNECT)
                .putExtra(app.v2open.core.ConnectToken.EXTRA, app.v2open.core.ConnectToken.get(context))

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
        // Not again after rotation, nor when reopened from Recents: Android replays the last
        // intent there, which imported the same link twice or connected again.
        val fromHistory = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !fromHistory) handleLink(intent)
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
        // Switching the launcher alias closes the task it was opened from, so a new app icon is
        // applied only once the app is left (no-op when it did not change).
        if (!isChangingConfigurations) {
            val icon = model.settings.optString("app_icon", "default")
            val context = applicationContext
            Thread({
                app.v2open.core.AppIcon.apply(context, icon)
                // Launcher shortcuts follow the app language.
                runCatching { app.v2open.vpn.Control.publish(context) }
                // Settings → Advanced → Cloud folder → Auto sync (the Mac's iCloud kick on leaving the app).
                app.v2open.core.CloudFolder.syncIfDue(context)
            }, "leave-app").start()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleLink(intent)
    }

    /** Share links (vless://, v2open://import?text=…, …), config files and shared text or files import their payload, like the Mac app. */
    private fun handleLink(intent: Intent?) {
        if (intent?.action == app.v2open.vpn.Control.ACTION_OPEN_PAGE) {
            // Launcher shortcut (Speed test, Configs).
            val page = intent.getStringExtra(app.v2open.vpn.Control.EXTRA_PAGE).orEmpty()
            model.sheet = null
            model.go(if (page in app.v2open.vpn.Control.pages) page else "home")
            return
        }
        if (intent?.action == ACTION_CONNECT) {
            model.go("home")
            // Another app can open this exported activity with the same action; without the
            // token it only opens Home (automation apps go through Settings → Allow automation apps).
            if (app.v2open.core.ConnectToken.valid(this, intent.getStringExtra(app.v2open.core.ConnectToken.EXTRA))) model.connectWhenReady()
            return
        }
        if (intent?.action == Intent.ACTION_SEND) {
            // A shared file (a config from a chat app) or shared text (links, a subscription).
            val stream = if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, android.net.Uri::class.java)
                else @Suppress("DEPRECATION") intent.getParcelableExtra(Intent.EXTRA_STREAM)
            val shared = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
            if (stream != null) { model.go("configs"); model.importUri(stream) }
            else if (shared.isNotBlank()) { model.go("configs"); model.importText(shared) }
            return
        }
        val uri = intent?.data ?: return
        model.go("configs")
        // A config file opened from a file manager: same path as the Add sheet's file picker.
        if (uri.scheme == "content" || uri.scheme == "file") { model.importUri(uri); return }
        // vless://, hiddify://, sub://, … and v2open://import?text=… (without `text` the whole URL), as on the Mac.
        val text = runCatching { if (uri.isHierarchical) uri.getQueryParameter("text") else null }.getOrNull()
        // Any web page can open these links: ask before adding configs or fetching a subscription.
        model.confirmLinkImport(ImportLinks.payload(uri.toString(), text))
    }
}
