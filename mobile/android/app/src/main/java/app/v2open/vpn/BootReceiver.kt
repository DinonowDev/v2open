package app.v2open.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/** Connects after the phone starts when Settings → Start on boot is on and VPN consent was given. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        val pending = goAsync()
        Thread({
            try {
                if (Tunnel.settings(context).optBoolean("start_on_boot") && !Tunnel.running) {
                    Tunnel.start(context)?.let { Log.w("V2OpenBoot", "start on boot: $it") }
                }
            } finally {
                pending.finish()
            }
        }, "boot-connect").start()
    }
}
