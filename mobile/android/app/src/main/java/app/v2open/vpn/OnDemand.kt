package app.v2open.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import app.v2open.MainActivity
import app.v2open.R
import app.v2open.core.DeviceNet
import app.v2open.core.V2Core
import org.json.JSONObject

/**
 * The Mac's On Demand on Android. While `on_demand` is on, [OnDemandService] watches the phone's
 * own network (not the VPN) and the core's `demand_action` picks the rule; we connect or disconnect.
 * It acts once per network change, so a manual connect or disconnect stays until the network
 * changes again. (A PendingIntent network callback fires only once per registration, so a small
 * foreground service is the only way to see Wi-Fi being left with the app closed.)
 */
object OnDemand {
    private const val TAG = "V2OpenDemand"
    private const val PREFS = "on_demand"
    private const val LAST = "last_network"

    /** Starts or stops the watcher to match [settings]; call after boot, app start and setting changes. */
    fun sync(context: Context, settings: JSONObject, recheck: Boolean = false) {
        val on = settings.optBoolean("on_demand")
        if (recheck || !on) prefs(context).edit().remove(LAST).apply()
        val intent = Intent(context, OnDemandService::class.java)
        if (!on) {
            context.stopService(intent)
            return
        }
        // Allowed from the app, boot and app updates; elsewhere Android may refuse it.
        runCatching { context.startForegroundService(intent) }.onFailure { Log.w(TAG, "watcher: $it") }
        Thread({ check(context) }, "on-demand").start()
    }

    /** Applies the matching rule if the network changed since the last check. Blocking. */
    @Synchronized
    fun check(context: Context) {
        Tunnel.ensureCore(context)
        val (kind, ssid) = DeviceNet.uplink(context)
        val key = "$kind|$ssid"
        val prefs = prefs(context)
        if (prefs.getString(LAST, null) == key) return
        prefs.edit().putString(LAST, key).apply()
        if (kind.isEmpty()) return
        val reply = V2Core.rpc("demand_action", JSONObject().put("kind", kind).put("ssid", ssid))
        val action = reply.optJSONObject("data")?.optString("action").orEmpty().takeUnless { it == "null" }.orEmpty()
        Log.i(TAG, "network $kind → ${action.ifEmpty { "no rule" }}")
        when (action) {
            "connect" -> if (!Tunnel.running) {
                // Android 12+ may refuse a VPN start from the background (unless battery use is
                // "Unrestricted"): then a notification connects on tap.
                val error = runCatching { Tunnel.start(context) }.fold({ it }, { it.message ?: "blocked" })
                if (error != null) {
                    Log.w(TAG, "connect: $error")
                    Alerts.demandBlocked(context)
                }
            }
            "disconnect" -> if (Tunnel.running) BoxVpnService.stop(context)
        }
    }

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}

/** Keeps a network callback alive while On Demand is on, behind a silent notification. */
class OnDemandService : Service() {
    private val main = Handler(Looper.getMainLooper())
    private val run = Runnable { Thread({ runCatching { OnDemand.check(this) } }, "on-demand").start() }
    private var callback: ConnectivityManager.NetworkCallback? = null

    override fun onBind(intent: Intent?) = null

    override fun onCreate() {
        super.onCreate()
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, Tunnel.text(this, "demand"), NotificationManager.IMPORTANCE_MIN))
        val open = PendingIntent.getActivity(this, 4, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val notification = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_vpn)
            .setContentTitle(Tunnel.text(this, "demand"))
            .setContentText(Tunnel.text(this, "demandWatching"))
            .setContentIntent(open)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= 34) startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        else startForeground(NOTIFICATION_ID, notification)

        // Requests exclude VPNs by default, so V2Open's own tunnel coming and going is not a change.
        val request = NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build()
        val cb = object : ConnectivityManager.NetworkCallback() {
            // Debounced: Wi-Fi reports its name a moment after it comes up, and changes come in bursts.
            fun changed() { main.removeCallbacks(run); main.postDelayed(run, 1_500) }
            override fun onAvailable(network: Network) = changed()
            override fun onLost(network: Network) { kinds.remove(network); changed() }
            // Fired for every signal-strength change: react only when the network's kind changes
            // (the Wi-Fi name arrives with onAvailable + the debounce).
            private val kinds = java.util.concurrent.ConcurrentHashMap<Network, String>()
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
                val kind = listOf(NetworkCapabilities.TRANSPORT_WIFI, NetworkCapabilities.TRANSPORT_CELLULAR, NetworkCapabilities.TRANSPORT_ETHERNET)
                    .filter(caps::hasTransport).joinToString(",") + "|" + caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
                if (kinds.put(network, kind) != kind) changed()
            }
        }
        runCatching { getSystemService(ConnectivityManager::class.java).registerNetworkCallback(request, cb) }
            .onSuccess { callback = cb }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Opening the core and reading the state can wait on the core lock: never on the main thread.
        Thread({
            Tunnel.ensureCore(this)
            if (!Tunnel.settings(this).optBoolean("on_demand")) main.post { stopSelf() }
        }, "on-demand-check").start()
        return START_STICKY
    }

    override fun onDestroy() {
        main.removeCallbacks(run)
        callback?.let { runCatching { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(it) } }
        super.onDestroy()
    }

    private companion object {
        const val CHANNEL = "on_demand"
        const val NOTIFICATION_ID = 5
    }
}
