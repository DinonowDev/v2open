package app.v2open.vpn

import android.content.Context
import android.net.VpnService
import app.v2open.core.V2Core
import org.json.JSONObject
import java.io.File

/**
 * Starts the tunnel without the UI: the app, the Quick Settings tile, boot and always-on VPN all go
 * through here, so the core is opened once per process and the config is built the same way.
 */
object Tunnel {
    @Volatile private var opened = false

    /**
     * App language, kept by the app (every state change) and by [settings], so the service, tile and
     * widget can show translated text without a blocking `state` call.
     */
    @Volatile var language: String = "en"

    fun text(context: Context, key: String, vars: Map<String, String> = emptyMap()): String =
        vars.entries.fold(app.v2open.core.Locales.string(context.applicationContext, key, language)) { t, (k, v) -> t.replace("{$k}", v) }

    /** Turns the service's English failures into the app's language (the core's own errors stay stable). */
    fun localizeError(context: Context, message: String): String = when {
        message == PERMISSION_DENIED -> text(context, "vpnPermissionDenied")
        message == INTERFACE_FAILED -> text(context, "vpnInterfaceFailed")
        message == NO_PROFILE -> text(context, "none")
        message == START_TIMEOUT -> text(context, "connectTimedOut")
        else -> message
    }

    const val PERMISSION_DENIED = "VPN permission was not granted"
    const val INTERFACE_FAILED = "android: the VPN interface could not be created"
    /** `mobile_config` with no selected config (native/core/src/app/mobile.rs). */
    const val NO_PROFILE = "no profile"
    /** [BoxVpnService] gave up on a sing-box start that never finished. */
    const val START_TIMEOUT = "android: the tunnel did not start in time"

    data class Plan(val path: String, val title: String, val id: String)

    /** Opens the shared core once per process; opening it again would drop its runtime state. */
    @Synchronized
    fun ensureCore(context: Context) {
        if (opened) return
        val app = context.applicationContext
        val support = File(app.filesDir, "V2Open").apply { mkdirs() }
        seedGeo(app, File(support, "geo"))
        val engine = File(app.applicationInfo.nativeLibraryDir, "libsingbox.so").path
        // -1: the core could not open (a panic, caught in Rust); try again on the next call.
        if (V2Core.init(support.path, engine, File(support, "rulesets").path) != 0) return
        opened = true
    }

    /** First start: the bundled geo files (assets/geo), as the Mac seeds them; the Geo page updates them later. */
    private fun seedGeo(context: Context, dir: File) {
        dir.mkdirs()
        for (name in listOf("geoip.dat", "geosite.dat")) {
            val dest = File(dir, name)
            if (dest.exists()) continue
            runCatching {
                val tmp = File(dir, "$name.part")
                context.assets.open("geo/$name").use { input -> tmp.outputStream().use { input.copyTo(it) } }
                tmp.renameTo(dest)
            }
        }
    }

    fun settings(context: Context): JSONObject {
        ensureCore(context)
        val settings = V2Core.rpc("state").optJSONObject("data")?.optJSONObject("settings") ?: JSONObject()
        language = settings.optString("language", "en").ifEmpty { "en" }
        return settings
    }

    /** Name of the running config ("Smart" for Smart Connect), as Home shows it. */
    fun profileName(context: Context): String {
        ensureCore(context)
        return V2Core.rpc("state").optJSONObject("data")?.optJSONObject("runtime")?.optString("profile_name").orEmpty()
    }

    /** Unix seconds the tunnel came up (runtime `connected_at`), 0 if unknown. */
    fun connectedAt(context: Context): Long {
        ensureCore(context)
        return V2Core.rpc("state").optJSONObject("data")?.optJSONObject("runtime")?.optLong("connected_at") ?: 0L
    }

    /** The whole `state` once (the widget used to make three or four `state` calls per redraw). */
    fun snapshot(context: Context): JSONObject {
        ensureCore(context)
        val state = V2Core.rpc("state").optJSONObject("data") ?: JSONObject()
        state.optJSONObject("settings")?.let { language = it.optString("language", "en").ifEmpty { "en" } }
        return state
    }

    /** Remark of the selected config, for the widget when nothing runs. */
    fun selectedName(context: Context): String {
        ensureCore(context)
        return selectedName(V2Core.rpc("state").optJSONObject("data") ?: return "")
    }

    fun selectedName(state: JSONObject): String {
        val id = state.optJSONObject("settings")?.optString("selected_id").orEmpty()
        if (id.isEmpty()) return ""
        val groups = state.optJSONArray("groups") ?: return ""
        for (g in 0 until groups.length()) {
            val profiles = groups.optJSONObject(g)?.optJSONArray("profiles") ?: continue
            for (p in 0 until profiles.length()) {
                val profile = profiles.optJSONObject(p) ?: continue
                if (profile.optString("id") == id) return profile.optString("remark")
            }
        }
        return ""
    }

    /**
     * Tile and widget tap: disconnects when running, else connects in the background.
     * Blocking; returns an error to show, or null.
     */
    fun toggle(context: Context): String? {
        if (running) {
            BoxVpnService.stop(context)
            return null
        }
        return start(context)
    }

    /** Builds the sing-box config (`mobile_config`) and writes it for the service. Blocking. */
    fun plan(context: Context, smart: Boolean? = null): Result<Plan> {
        ensureCore(context)
        val settings = settings(context)
        val useSmart = smart ?: settings.optBoolean("smart_connect")
        // "Auto connect to best server", as on the Mac: the lowest ping becomes the selected config.
        if (!useSmart && settings.optBoolean("auto_connect_best")) V2Core.rpc("pick_best")
        // The core runs xray (shipped as libxray.so) in front of sing-box, like the Mac app.
        val xray = File(context.applicationInfo.nativeLibraryDir, "libxray.so")
        val args = JSONObject().put("smart", useSmart)
        if (xray.canExecute()) args.put("xray_bin", xray.path)
        // DNSTT / MasterDNS / ping tunnel helpers ship next to it as lib<name>.so (build-helpers.sh).
        args.put("tools_dir", context.applicationInfo.nativeLibraryDir)
        val reply = V2Core.rpc("mobile_config", args)
        if (!reply.optBoolean("ok", false)) return Result.failure(IllegalStateException(reply.optString("error", "failed")))
        val data = reply.getJSONObject("data")
        val file = File(File(context.applicationContext.filesDir, "V2Open"), "mobile-config.json")
        file.writeText(data.getString("config"))
        return Result.success(Plan(file.path, data.optString("profile_name"), data.optString("id")))
    }

    /** Plans and starts the service; null when started, else the error. Needs VPN consent already. */
    fun start(context: Context, smart: Boolean? = null): String? {
        if (VpnService.prepare(context) != null) return text(context, "vpnPermissionDenied")
        val plan = plan(context, smart).getOrElse { return it.message }
        BoxVpnService.start(context, plan)
        return null
    }

    val running: Boolean get() = VpnState.status.value.let { it == VpnStatus.Started || it == VpnStatus.Starting }
}
