package app.v2open.vpn

import android.app.Activity
import android.content.Intent
import android.net.VpnService
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.widget.Toast
import app.v2open.MainActivity

/**
 * No UI: runs a [Control] action and closes. Launcher shortcuts start it directly (not exported);
 * automation apps start it through the exported `.Automation` alias, which needs Settings → Allow
 * automation apps. An activity rather than a broadcast so Android lets it start the VPN service
 * from the background, and so it can hand over to the app when VPN consent is still missing.
 */
class ControlActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val intent = intent ?: Intent()
        val external = intent.component?.className?.endsWith(".Automation") == true
        val app = applicationContext
        val main = Handler(Looper.getMainLooper())
        fun toast(text: String) = main.post { Toast.makeText(app, text, Toast.LENGTH_LONG).show() }
        val command = Control.command(intent.action, Tunnel.running)
        // Consent needs an activity of the app: open it and connect there, like the widget.
        if (command == Control.Command.Connect && VpnService.prepare(this) != null && !external) {
            startActivity(Intent(this, MainActivity::class.java).setAction(MainActivity.ACTION_CONNECT).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            finish()
            return
        }
        val smart = Control.smart(intent)
        finish()
        if (command == null && !external) return
        // `settings` and `start` wait for the core lock and build the config: off the main thread.
        Thread({
            runCatching {
                if (external && !Tunnel.settings(app).optBoolean(Control.SETTING)) {
                    toast(Tunnel.text(app, "automationOff"))
                    return@Thread
                }
                when (command) {
                    Control.Command.Disconnect -> BoxVpnService.stop(app)
                    Control.Command.Connect -> Tunnel.start(app, smart)?.let { toast(Tunnel.localizeError(app, it)) }
                    null -> Unit
                }
            }.onFailure { toast(it.message ?: "failed") }
        }, "control").start()
    }
}
