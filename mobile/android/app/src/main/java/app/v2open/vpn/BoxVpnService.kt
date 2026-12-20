package app.v2open.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.VpnService
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.util.Log
import app.v2open.MainActivity
import app.v2open.R
import app.v2open.core.V2Core
import org.json.JSONObject
import io.nekohasekai.libbox.BridgeOptions
import io.nekohasekai.libbox.BridgeSession
import io.nekohasekai.libbox.CommandServer
import io.nekohasekai.libbox.CommandServerHandler
import io.nekohasekai.libbox.ConnectionOwner
import io.nekohasekai.libbox.InterfaceUpdateListener
import io.nekohasekai.libbox.Libbox
import io.nekohasekai.libbox.LocalDNSTransport
import io.nekohasekai.libbox.NeighborUpdateListener
import io.nekohasekai.libbox.NetworkInterfaceIterator
import io.nekohasekai.libbox.OverrideOptions
import io.nekohasekai.libbox.PlatformInterface
import io.nekohasekai.libbox.PlatformUser
import io.nekohasekai.libbox.SetupOptions
import io.nekohasekai.libbox.ShellSession
import io.nekohasekai.libbox.StringIterator
import io.nekohasekai.libbox.SystemProxyStatus
import io.nekohasekai.libbox.TunOptions
import io.nekohasekai.libbox.WIFIState
import java.io.File
import java.net.Inet6Address
import java.net.InterfaceAddress
import io.nekohasekai.libbox.Notification as BoxNotification
import io.nekohasekai.libbox.NetworkInterface as BoxInterface

/**
 * Runs sing-box (libbox) in-process behind Android's VpnService. The config comes from the core
 * (`mobile_config` RPC); this service only opens the tun device and feeds libbox platform facts.
 */
class BoxVpnService : VpnService(), PlatformInterface, CommandServerHandler {
    companion object {
        const val ACTION_START = "app.v2open.vpn.START"
        const val ACTION_STOP = "app.v2open.vpn.STOP"
        const val EXTRA_CONFIG_PATH = "config_path"
        const val EXTRA_TITLE = "title"
        const val EXTRA_ID = "id"
        private const val CHANNEL = "vpn"
        private const val NOTIFICATION_ID = 1
        private const val TAG = "V2OpenVpn"
        private var setupDone = false
        /**
         * Longest sing-box may take to come up. A start that hangs (a server that never answers a
         * handshake sing-box waits on, a stuck rule set) used to leave Connecting on screen for good.
         */
        const val START_TIMEOUT_MS = 45_000L

        fun start(context: Context, plan: Tunnel.Plan) {
            val intent = Intent(context, BoxVpnService::class.java)
                .setAction(ACTION_START)
                .putExtra(EXTRA_CONFIG_PATH, plan.path)
                .putExtra(EXTRA_TITLE, plan.title)
                .putExtra(EXTRA_ID, plan.id)
            context.startForegroundService(intent)
        }

        fun stop(context: Context) {
            context.startService(Intent(context, BoxVpnService::class.java).setAction(ACTION_STOP))
        }
    }

    private var server: CommandServer? = null
    private var tun: ParcelFileDescriptor? = null
    private val main = Handler(Looper.getMainLooper())
    private var monitor: ConnectivityManager.NetworkCallback? = null
    /** The physical network the tunnel runs over, reported to Android with [setUnderlyingNetworks]. */
    @Volatile private var underlying: Network? = null
    private var connectId = ""
    private var title = ""
    /** Set when the user (app, tile, notification) disconnects, so only other drops raise an alert. */
    @Volatile private var userStop = false
    @Volatile private var traffic: Thread? = null
    /**
     * Bumped by every start and every stop. A start that finishes after the user already tapped
     * Disconnect (or after a newer start) sees a different value and tears down what it opened,
     * instead of marking the tunnel connected and bringing the notification back.
     */
    @Volatile private var session = 0
    /** Set once a stop began: the speed updater must not re-post the ongoing notification. */
    @Volatile private var stopping = false
    private val ownerPackages = java.util.concurrent.ConcurrentHashMap<Int, List<String>>()
    /** libbox start and close never overlap (they used to race on [server] and [tun]). */
    private val boxLock = Any()
    /**
     * Set while the core's auto-reconnect streak runs (`tunnel_dropped`): the tunnel stopped by
     * itself and this service is starting it again, so a failed start is one more try, not the end.
     */
    @Volatile private var reconnecting = false
    @Volatile private var health: Thread? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> { userStop = true; shutdown() }
            ACTION_START -> {
                val path = intent.getStringExtra(EXTRA_CONFIG_PATH).orEmpty()
                val title = intent.getStringExtra(EXTRA_TITLE).orEmpty()
                connectId = intent.getStringExtra(EXTRA_ID).orEmpty()
                userStop = false
                stopping = false
                reconnecting = false
                // A switch or reload while connected: the old speed updater must not post the old
                // notification (or speeds) over the new start.
                stopTraffic()
                val mine = ++session
                goForeground(title)
                setState(VpnStatus.Starting)
                Thread({ startBox(path, mine) }, "libbox-start").start()
            }
            // Always-on VPN (system start, action `android.net.VpnService` or none): build the config here.
            else -> {
                if (Tunnel.running) return START_NOT_STICKY
                userStop = false
                stopping = false
                reconnecting = false
                val mine = ++session
                goForeground("")
                setState(VpnStatus.Starting)
                Thread({
                    Tunnel.plan(this).fold(
                        onSuccess = { plan ->
                            connectId = plan.id
                            main.post { if (session == mine) goForeground(plan.title) }
                            startBox(plan.path, mine)
                        },
                        onFailure = { if (session == mine) fail(it) },
                    )
                }, "libbox-start").start()
            }
        }
        return START_NOT_STICKY
    }

    private fun startBox(path: String, mine: Int) {
        // Off the main thread: [fail] reads the settings from the core for the alert.
        main.postDelayed({ Thread({ startTimedOut(mine) }, "libbox-timeout").start() }, START_TIMEOUT_MS)
        try {
            val config = File(path).readText()
            synchronized(boxLock) {
            // Disconnect was tapped while this start waited: open nothing.
            if (session != mine) return
            ownerPackages.clear()
            if (!setupDone) {
                val base = File(filesDir, "libbox").apply { mkdirs() }
                Libbox.setup(SetupOptions().apply {
                    basePath = base.path
                    workingPath = base.path
                    tempPath = cacheDir.path
                    fixAndroidStack = true
                    logMaxLines = 300
                })
                setupDone = true
            }
            // A reload or restart keeps the old tun open until the new one is up (openTun swaps
            // them): closing it first left a gap with no VPN where apps went out in the clear.
            closeServer(keepTun = true)
            val created = Libbox.newCommandServer(this, this)
            created.start()
            server = created
            created.startOrReloadService(config, OverrideOptions())
            // Stopped while sing-box was starting: close it again here, under the same lock.
            if (session != mine) { closeServer(); return }
            // The core tracks the session itself, so the UI does not have to be open (tile, boot,
            // always-on). Under the lock: a Disconnect can't slip in before it and leave the core
            // marked connected.
            Tunnel.ensureCore(this)
            V2Core.rpc("mark_connected", JSONObject().put("id", connectId))
            }
            if (session != mine) return
            reconnecting = false
            setState(VpnStatus.Started)
            // Connecting → Connected to {name} now, not at the first speed update (which never
            // comes while the screen is off).
            main.post { if (session == mine && !stopping) notifyForeground(null) }
            startTraffic()
            startHealth(mine)
        } catch (e: Throwable) {
            if (session == mine) fail(e)
        }
    }

    /**
     * Still Starting after [START_TIMEOUT_MS]: report it as a failure. [fail] bumps [session], so
     * the start still running in libbox tears down what it opened once it returns.
     */
    private fun startTimedOut(mine: Int) {
        if (session != mine || VpnState.status.value != VpnStatus.Starting) return
        fail(IllegalStateException(Tunnel.START_TIMEOUT))
    }

    private fun fail(e: Throwable) {
        Log.e(TAG, "start failed", e)
        // A reconnect try that failed: the core decides whether another one follows.
        if (reconnecting && !userStop) {
            runCatching { File(File(filesDir, "V2Open"), "core.log").appendText("ERROR reconnect failed: ${e.message ?: e}\n") }
            dropped(e.message ?: e.toString())
            return
        }
        // The Logs page reads core.log; a start error never reaches sing-box's own log.
        runCatching { File(File(filesDir, "V2Open"), "core.log").appendText("ERROR start failed: ${e.message ?: e}\n") }
        val message = e.message ?: e.toString()
        setState(VpnStatus.Failed(message))
        runCatching { Alerts.error(this, Tunnel.settings(this), Tunnel.localizeError(this, message)) }
        val failed = session
        // A Connect tapped right after the failure started a new session: leave that one alone.
        main.post { if (session == failed) shutdown(keepStatus = true) }
    }

    /** Publishes the tunnel state to the app, the tile (both listen to [VpnState]) and the widget. */
    private fun setState(status: VpnStatus) {
        VpnState.set(status)
        V2Widget.update(this)
        // The Connect / Disconnect launcher shortcut follows the tunnel.
        if (status == VpnStatus.Started || status == VpnStatus.Stopped) Thread({ runCatching { Control.publish(this) } }, "shortcuts").start()
    }

    /** Closes sing-box and the tun device. Slow (seconds with open connections): never on the main thread. */
    private fun closeServer(keepTun: Boolean = false) {
        synchronized(boxLock) {
            // The tun first, as sing-box for Android does: Android drops the VPN at once, before
            // sing-box finishes closing its connections.
            if (!keepTun) {
                V2Core.protector = null
                runCatching { tun?.close() }
                tun = null
            }
            server?.let {
                runCatching { it.closeService() }
                runCatching { it.close() }
            }
            server = null
        }
    }

    /**
     * Disconnect. The notification and the app's state change right away on the main thread; the
     * slow part (closing sing-box) runs after, so the UI never waits for it.
     */
    private fun shutdown(keepStatus: Boolean = false) {
        session++
        stopping = true
        reconnecting = false
        stopTraffic()
        stopHealth()
        if (!keepStatus) setState(VpnStatus.Stopped)
        removeNotification()
        val mine = session
        Thread({
            // Stop the core's helpers (xray, sidecars) first, then the slow sing-box close: a
            // Connect tapped during the close plans new helpers, and a `disconnect` sent after
            // the close used to kill them (connected, but no traffic).
            if (session == mine) runCatching { V2Core.rpc("disconnect") }
            closeServer()
            main.post {
                // A new Connect during the close keeps the service (and its notification).
                if (session == mine) {
                    removeNotification()
                    stopSelf()
                }
            }
        }, "libbox-stop").start()
    }

    /**
     * The tunnel stopped by itself (sing-box quit, a helper died) or a reconnect try failed. Asks
     * the core (`tunnel_dropped`, the Mac's schedule) whether and when to try again. While it waits
     * the tun stays open, so apps do not go out in the clear between tries. Off the main thread.
     */
    private fun dropped(reason: String) {
        if (userStop) return
        stopTraffic()
        stopHealth()
        val reply = runCatching { V2Core.rpc("tunnel_dropped", JSONObject().put("reason", reason)).optJSONObject("data") }.getOrNull()
        if (reply == null || !reply.optBoolean("reconnect")) {
            reconnecting = false
            val error = reply?.optString("error").orEmpty().ifEmpty { reason }
            fail(IllegalStateException(error))
            return
        }
        reconnecting = true
        val mine = ++session
        Log.w(TAG, "tunnel dropped ($reason); reconnect ${reply.optInt("try")}/${reply.optInt("max")}")
        setState(VpnStatus.Starting)
        main.post { if (session == mine) notifyForeground(null) }
        // Close the dead sing-box but keep the tun: the next start swaps in a new one.
        closeServer(keepTun = true)
        main.postDelayed({
            if (session != mine || userStop) return@postDelayed
            Thread({
                if (session != mine) return@Thread
                Tunnel.plan(this, reply.optBoolean("smart")).fold(
                    onSuccess = { plan ->
                        connectId = plan.id
                        if (plan.title.isNotEmpty()) title = plan.title
                        startBox(plan.path, mine)
                    },
                    onFailure = { if (session == mine) fail(it) },
                )
            }, "libbox-reconnect").start()
        }, reply.optLong("delay_ms").coerceAtLeast(0L))
    }

    /** Every 5 s while up: a dead helper (xray, DNSTT, …) leaves libbox running into nothing. */
    private fun startHealth(mine: Int) {
        stopHealth()
        health = Thread({
            try {
                while (!Thread.currentThread().isInterrupted) {
                    Thread.sleep(5000)
                    if (session != mine || stopping) return@Thread
                    val data = V2Core.rpc("tunnel_health").optJSONObject("data") ?: continue
                    if (!data.optBoolean("helpers_alive", true)) {
                        if (session == mine && !stopping) dropped(data.optString("dead").ifEmpty { "a helper stopped" })
                        return@Thread
                    }
                }
            } catch (_: InterruptedException) {}
        }, "vpn-health").apply { isDaemon = true; start() }
    }

    private fun stopHealth() {
        val current = health
        health = null
        // The health thread itself may call [dropped]: do not interrupt it mid-reconnect.
        if (current != null && current !== Thread.currentThread()) current.interrupt()
    }

    private fun removeNotification() {
        stopForeground(STOP_FOREGROUND_REMOVE)
        // A speed update posted with notify() is not tied to the service; cancel it too.
        runCatching { getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID) }
    }

    /** Android took the VPN away (another VPN app started, or it was turned off in system settings). */
    override fun onRevoke() {
        if (!userStop) Thread({ runCatching { Alerts.disconnect(this, Tunnel.settings(this)) } }, "alert").start()
        userStop = true
        shutdown()
    }

    /**
     * Speeds in the notification every 2 s, from the core's light `traffic` call. Skipped while
     * the screen is off: nobody sees the notification then, and it woke the core all night.
     */
    private fun stopTraffic() {
        traffic?.interrupt()
        traffic = null
    }

    private fun startTraffic() {
        stopTraffic()
        val power = getSystemService(android.os.PowerManager::class.java)
        traffic = Thread({
            try {
                while (!Thread.currentThread().isInterrupted) {
                    Thread.sleep(2000)
                    if (power?.isInteractive == false) continue
                    val data = V2Core.rpc("traffic").optJSONObject("data") ?: continue
                    if (!data.optBoolean("connected")) continue
                    val line = "↓ ${app.v2open.ui.formatBps(data.optLong("download_speed"))}   ↑ ${app.v2open.ui.formatBps(data.optLong("upload_speed"))}"
                    val me = Thread.currentThread()
                    // Only the current updater of a running tunnel: a stale one would show old speeds
                    // (or Connected) over a new start.
                    main.post { if (traffic === me && !stopping && VpnState.status.value == VpnStatus.Started) notifyForeground(line) }
                }
            } catch (_: InterruptedException) {}
        }, "vpn-traffic").apply { isDaemon = true; start() }
    }

    override fun onDestroy() {
        session++
        stopping = true
        stopTraffic()
        stopHealth()
        removeNotification()
        // Closing sing-box can take seconds; on the main thread it froze the app (and could ANR).
        if (server != null || tun != null) Thread({ closeServer(); runCatching { V2Core.rpc("disconnect") } }, "libbox-stop").start()
        if (VpnState.status.value !is VpnStatus.Failed && VpnState.status.value != VpnStatus.Stopped) setState(VpnStatus.Stopped)
        super.onDestroy()
    }

    private fun buildNotification(speeds: String?): Notification {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val stop = PendingIntent.getService(
            this, 2, Intent(this, BoxVpnService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_vpn)
            .setContentTitle("V2Open")
            // The Mac menu bar's "Connected to {name}" / "Connecting": from the tunnel's real state,
            // so a start (or a switch to another config) never shows Connected before it is.
            .setContentText(
                if (reconnecting) Tunnel.text(this, "menuReconnecting")
                else notificationText(VpnState.status.value == VpnStatus.Started, title) { key, args -> Tunnel.text(this, key, args) },
            )
            .apply { if (speeds != null) setSubText(speeds) }
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, Tunnel.text(this, "disconnect"), stop).build())
            .setOnlyAlertOnce(true)
            .setOngoing(true)
            .build()
    }

    private fun notifyForeground(speeds: String?) {
        if (stopping) return
        runCatching { getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, buildNotification(speeds)) }
    }

    private fun goForeground(title: String) {
        this.title = title
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, Tunnel.text(this, "vpnChannel"), NotificationManager.IMPORTANCE_LOW))
        val notification = buildNotification(null)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    // ---- PlatformInterface -------------------------------------------------------------------

    override fun openTun(options: TunOptions): Int {
        if (prepare(this) != null) throw IllegalStateException(Tunnel.PERMISSION_DENIED)
        val builder = Builder().setSession("V2Open").setMtu(options.mtu)
        // setMetered(false) is "not always metered": the VPN then takes metered/unmetered, and its
        // Wi-Fi or mobile data transport, from the underlying network reported below (the default,
        // true, would mark it metered even on Wi-Fi).
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) builder.setMetered(false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) underlying?.let { builder.setUnderlyingNetworks(arrayOf(it)) }
        val v4 = options.inet4Address
        while (v4.hasNext()) v4.next().let { builder.addAddress(it.address(), it.prefix()) }
        val v6 = options.inet6Address
        var hasV6 = false
        while (v6.hasNext()) v6.next().let { builder.addAddress(it.address(), it.prefix()); hasV6 = true }
        if (options.autoRoute) {
            val dns = options.dnsServerAddress
            while (dns.hasNext()) builder.addDnsServer(dns.next())
            // RouteRange = routes minus excluded ranges, computed by libbox; works on every API level.
            val r4 = options.inet4RouteRange
            if (r4.hasNext()) { while (r4.hasNext()) r4.next().let { builder.addRoute(it.address(), it.prefix()) } }
            else builder.addRoute("0.0.0.0", 0)
            if (hasV6) {
                val r6 = options.inet6RouteRange
                if (r6.hasNext()) { while (r6.hasNext()) r6.next().let { builder.addRoute(it.address(), it.prefix()) } }
                else builder.addRoute("::", 0)
            }
            val include = options.includePackage
            while (include.hasNext()) runCatching { builder.addAllowedApplication(include.next()) }
            val exclude = options.excludePackage
            while (exclude.hasNext()) runCatching { builder.addDisallowedApplication(exclude.next()) }
        }
        val pfd = builder.establish() ?: throw IllegalStateException(Tunnel.INTERFACE_FAILED)
        // Android has moved the VPN to the new interface: now the old one can go.
        val old = tun
        tun = pfd
        // From now on the core's pings must leave the VPN, or the tun stack answers them itself.
        V2Core.protector = { fd -> protect(fd) }
        if (old != null && old !== pfd) runCatching { old.close() }
        return pfd.fd
    }

    override fun usePlatformAutoDetectInterfaceControl(): Boolean = true

    override fun autoDetectInterfaceControl(fd: Int) {
        if (!protect(fd)) throw IllegalStateException("protect failed")
    }

    /** sing-box extended: owners come from [findConnectionOwner]; apps cannot read /proc/net since Android 10. */
    override fun useProcFS(): Boolean = false

    /**
     * sing-box extended: an outbound with `bind_interface`. Keep the socket out of the VPN and bind it
     * to the network that owns [interfaceName] (apps cannot use SO_BINDTODEVICE on Android).
     */
    override fun bindInterfaceControl(fd: Int, interfaceName: String) {
        if (!protect(fd)) throw IllegalStateException("protect failed")
        val cm = getSystemService(ConnectivityManager::class.java)
        val network = cm.allNetworks.firstOrNull { cm.getLinkProperties(it)?.interfaceName == interfaceName }
            ?: throw IllegalStateException("no network for interface $interfaceName")
        // The dup shares the socket, so binding it binds the original fd.
        android.os.ParcelFileDescriptor.fromFd(fd).use { network.bindSocket(it.fileDescriptor) }
    }

    override fun startDefaultInterfaceMonitor(listener: InterfaceUpdateListener) {
        val cm = getSystemService(ConnectivityManager::class.java)
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onLinkPropertiesChanged(network: Network, link: LinkProperties) { useNetwork(network); report(link) }
            override fun onAvailable(network: Network) { useNetwork(network); cm.getLinkProperties(network)?.let(::report) }
            override fun onLost(network: Network) {
                if (underlying == network) { underlying = null; setUnderlyingNetworks(null) }
                listener.updateDefaultInterface("", -1, false, false)
            }
            private fun report(link: LinkProperties) {
                val name = link.interfaceName ?: return
                val index = runCatching { java.net.NetworkInterface.getByName(name)?.index ?: -1 }.getOrDefault(-1)
                listener.updateDefaultInterface(name, index, false, false)
            }
        }
        val request = NetworkRequest.Builder()
            .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) cm.registerBestMatchingNetworkCallback(request, callback, main)
        else cm.requestNetwork(request, callback, main)
        monitor = callback
    }

    override fun closeDefaultInterfaceMonitor(listener: InterfaceUpdateListener) {
        monitor?.let { runCatching { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(it) } }
        monitor = null
        underlying = null
        runCatching { setUnderlyingNetworks(null) }
    }

    /** Tell Android which network carries the tunnel: its transport, metered state and bandwidth. */
    private fun useNetwork(network: Network) {
        if (underlying == network) return
        underlying = network
        setUnderlyingNetworks(arrayOf(network))
    }

    override fun getInterfaces(): NetworkInterfaceIterator {
        val list = java.net.NetworkInterface.getNetworkInterfaces()?.toList().orEmpty().map { nif ->
            BoxInterface().apply {
                index = nif.index
                mtu = runCatching { nif.mtu }.getOrDefault(1500)
                name = nif.name
                addresses = strings(nif.interfaceAddresses.mapNotNull(::cidr))
                var bits = 0
                if (runCatching { nif.isUp }.getOrDefault(false)) bits = bits or 1 or 32
                if (nif.isLoopback) bits = bits or 4
                if (nif.isPointToPoint) bits = bits or 8
                if (runCatching { nif.supportsMulticast() }.getOrDefault(false)) bits = bits or 16
                flags = bits
                type = Libbox.InterfaceTypeOther
                dnsServer = strings(emptyList())
                gateway = strings(emptyList())
            }
        }
        val iterator = list.iterator()
        return object : NetworkInterfaceIterator {
            override fun hasNext() = iterator.hasNext()
            override fun next(): BoxInterface = iterator.next()
        }
    }

    private fun cidr(address: InterfaceAddress): String? {
        val host = address.address?.hostAddress?.substringBefore('%') ?: return null
        return if (address.address is Inet6Address) "$host/${address.networkPrefixLength}" else "$host/${address.networkPrefixLength}"
    }

    private fun strings(values: List<String>): StringIterator {
        val iterator = values.iterator()
        return object : StringIterator {
            override fun len(): Int = values.size
            override fun hasNext(): Boolean = iterator.hasNext()
            override fun next(): String = iterator.next()
        }
    }

    override fun localDNSTransport(): LocalDNSTransport? = null
    /**
     * Which app opened a connection, for sing-box `package_name` rules (browser site rules). Only
     * the active VPN app may ask, and Android answers from 10 (API 29) on.
     */
    override fun findConnectionOwner(ipProtocol: Int, sourceAddress: String, sourcePort: Int, destinationAddress: String, destinationPort: Int): ConnectionOwner {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) throw UnsupportedOperationException("not supported")
        val connectivity = getSystemService(android.net.ConnectivityManager::class.java)
        val uid = connectivity.getConnectionOwnerUid(
            ipProtocol,
            java.net.InetSocketAddress(java.net.InetAddress.getByName(sourceAddress), sourcePort),
            java.net.InetSocketAddress(java.net.InetAddress.getByName(destinationAddress), destinationPort),
        )
        if (uid == android.os.Process.INVALID_UID) throw IllegalStateException("connection owner not found")
        // Asked for every new connection when app or site rules are on; the uid's packages only
        // change on install / uninstall, so they are cached per tunnel session.
        val packages = ownerPackages.getOrPut(uid) { packageManager.getPackagesForUid(uid)?.toList().orEmpty() }
        return ConnectionOwner().apply {
            userId = uid
            userName = packages.firstOrNull().orEmpty()
            setAndroidPackageNames(strings(packages))
        }
    }
    override fun underNetworkExtension(): Boolean = false
    override fun includeAllNetworks(): Boolean = false
    override fun readWIFIState(): WIFIState? = null
    override fun clearDNSCache() {}
    override fun sendNotification(notification: BoxNotification) {}
    override fun cancelNotification(identifier: String, typeID: Int) {}
    override fun startNeighborMonitor(listener: NeighborUpdateListener) {}
    override fun closeNeighborMonitor(listener: NeighborUpdateListener) {}
    override fun registerMyInterface(name: String) {}
    override fun usePlatformShell(): Boolean = false
    override fun checkPlatformShell() = throw UnsupportedOperationException("not supported")
    override fun openShellSession(user: PlatformUser, command: String, environ: StringIterator, term: String, rows: Int, cols: Int): ShellSession =
        throw UnsupportedOperationException("not supported")
    override fun lookupUser(username: String): PlatformUser = throw UnsupportedOperationException("not supported")
    override fun lookupSFTPServer(): String = throw UnsupportedOperationException("not supported")
    override fun readSystemSSHHostKey(): String = throw UnsupportedOperationException("not supported")
    override fun tailscaleHostname(): String = ""
    override fun usePlatformBridge(): Boolean = false
    override fun createBridge(options: BridgeOptions): BridgeSession = throw UnsupportedOperationException("not supported")

    // ---- CommandServerHandler ----------------------------------------------------------------

    /** sing-box stopped itself (not our close): a drop the core may reconnect. */
    override fun serviceStop() {
        if (userStop || stopping) { main.post { shutdown() }; return }
        Thread({ dropped("sing-box stopped") }, "libbox-dropped").start()
    }
    override fun serviceReload() {}
    override fun getSystemProxyStatus(): SystemProxyStatus = SystemProxyStatus()
    override fun setSystemProxyEnabled(enabled: Boolean) {}
    override fun triggerNativeCrash() {}
    override fun writeDebugMessage(message: String) { Log.d(TAG, message) }
    override fun connectSSHAgent(): Int = throw UnsupportedOperationException("not supported")
}
