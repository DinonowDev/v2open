package app.v2open.vpn

import android.content.Context
import android.content.Intent
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import app.v2open.MainActivity
import app.v2open.R

/**
 * Connect / disconnect without opening the app: launcher shortcuts (long press on the icon) and
 * automation apps (Tasker, MacroDroid, Automate, …) through [ControlActivity].
 */
object Control {
    /** Public actions for automation apps; started as an activity (`am start -a …`). */
    const val ACTION_CONNECT = "app.v2open.action.CONNECT"
    const val ACTION_DISCONNECT = "app.v2open.action.DISCONNECT"
    const val ACTION_TOGGLE = "app.v2open.action.TOGGLE"

    /** Optional boolean extra on connect / toggle: true = Smart Connect, false = the selected config. */
    const val EXTRA_SMART = "smart"

    /** Setting that lets other apps use the actions above (launcher shortcuts always work). */
    const val SETTING = "allow_automation"

    /** Page shortcuts open MainActivity with this action and [EXTRA_PAGE]. */
    const val ACTION_OPEN_PAGE = "app.v2open.OPEN_PAGE"
    const val EXTRA_PAGE = "page"

    /** Pages a shortcut (or anything else) may open; anything else opens Home. */
    val pages = setOf("speedtest", "configs", "home", "settings")

    enum class Command { Connect, Disconnect }

    /** What an action does now; null for an unknown action or one with nothing to do. */
    fun command(action: String?, running: Boolean): Command? = when (action) {
        ACTION_CONNECT -> if (running) null else Command.Connect
        ACTION_DISCONNECT -> if (running) Command.Disconnect else null
        ACTION_TOGGLE -> if (running) Command.Disconnect else Command.Connect
        else -> null
    }

    /** `smart` extra as a tri-state: absent = follow the Smart Connect setting. */
    fun smart(intent: Intent): Boolean? = if (intent.hasExtra(EXTRA_SMART)) intent.getBooleanExtra(EXTRA_SMART, false) else null

    @Volatile private var published = ""

    /**
     * Launcher shortcuts, in the app's language: Connect / Disconnect (follows the tunnel), Speed test,
     * Configs. Republished only when a label changes (Android rate-limits background updates).
     */
    fun publish(context: Context) {
        val app = context.applicationContext
        val on = Tunnel.running
        val toggle = Tunnel.text(app, if (on) "disconnect" else "connect")
        val speed = Tunnel.text(app, "speed")
        val configs = Tunnel.text(app, "configs")
        val key = listOf(toggle, speed, configs).joinToString("\u0000")
        if (key == published) return
        val shortcuts = listOf(
            ShortcutInfoCompat.Builder(app, "toggle")
                .setShortLabel(toggle)
                .setRank(0)
                .setIcon(IconCompat.createWithResource(app, R.drawable.ic_shortcut_power))
                .setIntent(Intent(app, ControlActivity::class.java).setAction(ACTION_TOGGLE))
                .build(),
            page(app, "speedtest", speed, R.drawable.ic_shortcut_speed, rank = 1),
            page(app, "configs", configs, R.drawable.ic_shortcut_list, rank = 2),
        )
        if (runCatching { ShortcutManagerCompat.setDynamicShortcuts(app, shortcuts) }.getOrDefault(false)) published = key
    }

    private fun page(context: Context, page: String, label: String, icon: Int, rank: Int) =
        ShortcutInfoCompat.Builder(context, page)
            .setShortLabel(label)
            .setRank(rank)
            .setIcon(IconCompat.createWithResource(context, icon))
            .setIntent(
                Intent(context, MainActivity::class.java).setAction(ACTION_OPEN_PAGE).putExtra(EXTRA_PAGE, page)
                    .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP),
            )
            .build()
}
