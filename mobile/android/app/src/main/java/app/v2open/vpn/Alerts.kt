package app.v2open.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import app.v2open.MainActivity
import app.v2open.R
import org.json.JSONArray
import org.json.JSONObject

/**
 * The Mac's `ConnectionMonitor` alerts on Android: unexpected disconnect, connection errors and
 * subscription limits (expired, expiring within 3 days, 90 % of the data used). Each one follows
 * its `notify_*` setting (on by default) and a subscription alert is sent once per step.
 */
object Alerts {
    private const val CHANNEL = "alerts"
    private const val PREFS = "alerts"
    private const val SENT = "subscription_sent"

    fun disconnect(context: Context, settings: JSONObject) {
        if (!settings.optBoolean("notify_disconnect", true)) return
        post(context, "disconnect", Tunnel.text(context, "notifyDisconnectedTitle"), Tunnel.text(context, "notifyDisconnectedBody"))
    }

    fun error(context: Context, settings: JSONObject, message: String) {
        val text = message.trim()
        if (text.isEmpty() || !settings.optBoolean("notify_errors", true)) return
        post(context, "error:${text.hashCode()}", Tunnel.text(context, "notifyErrorTitle"), Tunnel.text(context, "notifyErrorBody", mapOf("error" to text)))
    }

    /** On Demand wanted to connect but Android refused a start from the background: tap connects. */
    fun demandBlocked(context: Context) {
        val connect = Intent(context, MainActivity::class.java).setAction(MainActivity.ACTION_CONNECT).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        post(context, "demand", Tunnel.text(context, "demand"), Tunnel.text(context, "demandConnectBlocked"), connect)
    }

    /** A newer V2Open release (see [UpdateCheck]); tap opens the app, whose banner installs it. */
    fun update(context: Context, version: String) {
        post(context, "update", Tunnel.text(context, "updateAvailable"), Tunnel.text(context, "updateReady", mapOf("version" to "\u2066$version\u2069")))
    }

    /** [state] is the core's `state` data (settings and groups). */
    fun subscriptions(context: Context, state: JSONObject, nowSeconds: Long = System.currentTimeMillis() / 1000) {
        val settings = state.optJSONObject("settings") ?: return
        if (!settings.optBoolean("notify_subscription", true)) return
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val sent = prefs.getString(SENT, null)?.split('\n')?.filter { it.isNotEmpty() }?.toMutableList() ?: mutableListOf()
        val before = sent.size
        for (alert in subscriptionAlerts(state.optJSONArray("groups") ?: JSONArray(), nowSeconds)) {
            if (alert.key in sent) continue
            val vars = mapOf("name" to alert.name.ifEmpty { Tunnel.text(context, "remoteGroup") }, "days" to "${alert.days}", "percent" to "${alert.percent}")
            post(context, alert.key, Tunnel.text(context, alert.titleKey), Tunnel.text(context, alert.bodyKey, vars))
            sent += alert.key
        }
        if (sent.size != before) prefs.edit().putString(SENT, sent.takeLast(120).joinToString("\n")).apply()
    }

    data class SubscriptionAlert(val key: String, val titleKey: String, val bodyKey: String, val name: String, val days: Long = 0, val percent: Long = 0)

    /** Pure part of [subscriptions] (same keys and limits as the Mac), unit tested. */
    fun subscriptionAlerts(groups: JSONArray, nowSeconds: Long): List<SubscriptionAlert> {
        val out = mutableListOf<SubscriptionAlert>()
        for (i in 0 until groups.length()) {
            val group = groups.optJSONObject(i) ?: continue
            if (group.optString("url").isBlank()) continue
            val id = group.optString("id")
            val name = group.optString("name")
            val expire = group.optLong("expire")
            if (expire > 0) {
                val left = expire - nowSeconds
                val days = maxOf(0L, left / 86_400)
                if (left <= 0) out += SubscriptionAlert("exp:$id", "notifyExpiredTitle", "notifyExpiredBody", name)
                else if (days <= 3) out += SubscriptionAlert("soon:$id:$days", "notifyExpireTitle", "notifyExpireBody", name, days = days)
            }
            val total = group.optLong("total")
            if (total > 0) {
                val used = group.optLong("upload") + group.optLong("download")
                val percent = minOf(100L, used * 100 / total)
                if (percent >= 90) out += SubscriptionAlert("quota:$id:${percent / 10}", "notifyQuotaTitle", "notifyQuotaBody", name, percent = percent)
            }
        }
        return out
    }

    private fun post(context: Context, tag: String, title: String, body: String, tap: Intent? = null) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (!manager.areNotificationsEnabled()) return
        manager.createNotificationChannel(NotificationChannel(CHANNEL, Tunnel.text(context, "notificationsSection"), NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(
            context, if (tap != null) 3 else 1, tap ?: Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_vpn)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        runCatching { manager.notify(tag, 2, notification) }
    }
}
