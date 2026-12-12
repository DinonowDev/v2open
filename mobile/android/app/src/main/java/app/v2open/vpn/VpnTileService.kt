package app.v2open.vpn

import android.app.PendingIntent
import android.content.Intent
import android.graphics.drawable.Icon
import android.net.VpnService
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.widget.Toast
import app.v2open.MainActivity
import app.v2open.R
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Quick Settings tile: shows the tunnel state and connects or disconnects with one tap. */
class VpnTileService : TileService() {
    private var watch: Job? = null
    private val main = Handler(Looper.getMainLooper())

    override fun onStartListening() {
        watch?.cancel()
        watch = CoroutineScope(Dispatchers.Main).launch { VpnState.status.collect { render(it) } }
    }

    override fun onStopListening() {
        watch?.cancel()
        watch = null
    }

    private suspend fun render(status: VpnStatus) {
        // `profileName` is a `state` call that waits for the core lock (a ping can hold it), and the
        // first call may copy the geo files: never on the main thread.
        val name = if (status == VpnStatus.Started) withContext(Dispatchers.IO) { runCatching { Tunnel.profileName(this@VpnTileService) }.getOrDefault("") } else ""
        val tile = qsTile ?: return
        tile.icon = Icon.createWithResource(this, R.drawable.ic_stat_vpn)
        tile.label = "V2Open"
        tile.state = when (status) {
            VpnStatus.Started, VpnStatus.Starting -> Tile.STATE_ACTIVE
            else -> Tile.STATE_INACTIVE
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = when (status) {
                VpnStatus.Starting -> Tunnel.text(this, "connecting")
                VpnStatus.Started -> name
                else -> ""
            }.ifEmpty { null }
        }
        tile.updateTile()
    }

    override fun onClick() {
        if (Tunnel.running) {
            BoxVpnService.stop(this)
            return
        }
        // The VPN consent dialog needs an activity: open the app, where Connect asks for it.
        if (VpnService.prepare(this) != null) {
            openApp()
            return
        }
        Thread({
            val error = Tunnel.toggle(this)
            if (error != null) main.post { Toast.makeText(this, Tunnel.localizeError(this, error), Toast.LENGTH_LONG).show() }
        }, "tile-connect").start()
    }

    private fun openApp() {
        // Opened to ask for VPN consent: connect right after it, like the widget does.
        val intent = Intent(this, MainActivity::class.java).setAction(MainActivity.ACTION_CONNECT).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE))
        } else {
            @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated")
            startActivityAndCollapse(intent)
        }
    }
}
