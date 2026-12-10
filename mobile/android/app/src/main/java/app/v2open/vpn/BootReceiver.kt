package app.v2open.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/** Connects after the phone starts when Settings → Start on boot is on and VPN consent was given. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        val pending = goAsync()
        Thread({
            try {
                // Network callbacks do not survive a reboot or an app update.
                Tunnel.ensureCore(context)
                OnDemand.sync(context, Tunnel.settings(context))
                if (intent.action != Intent.ACTION_BOOT_COMPLETED) return@Thread
                if (Tunnel.settings(context).optBoolean("start_on_boot") && !Tunnel.running) {
                    Tunnel.start(context)?.let { Log.w("V2OpenBoot", "start on boot: $it") }
                }
            } finally {
                pending.finish()
            }
        }, "boot-connect").start()
    }
}
