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

    data class Plan(val path: String, val title: String, val id: String)

    /** Opens the shared core once per process; opening it again would drop its runtime state. */
    @Synchronized
    fun ensureCore(context: Context) {
        if (opened) return
        val app = context.applicationContext
        val support = File(app.filesDir, "V2Open").apply { mkdirs() }
        seedGeo(app, File(support, "geo"))
        val engine = File(app.applicationInfo.nativeLibraryDir, "libsingbox.so").path
        V2Core.init(support.path, engine, File(support, "rulesets").path)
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
        return V2Core.rpc("state").optJSONObject("data")?.optJSONObject("settings") ?: JSONObject()
    }

    /** Name of the running config ("Smart" for Smart Connect), as Home shows it. */
    fun profileName(context: Context): String {
        ensureCore(context)
        return V2Core.rpc("state").optJSONObject("data")?.optJSONObject("runtime")?.optString("profile_name").orEmpty()
    }

    /** Remark of the selected config, for the widget when nothing runs. */
    fun selectedName(context: Context): String {
        ensureCore(context)
        val state = V2Core.rpc("state").optJSONObject("data") ?: return ""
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
        val useSmart = smart ?: settings(context).optBoolean("smart_connect")
        // The core runs xray (shipped as libxray.so) in front of sing-box, like the Mac app.
        val xray = File(context.applicationInfo.nativeLibraryDir, "libxray.so")
        val args = JSONObject().put("smart", useSmart)
        if (xray.canExecute()) args.put("xray_bin", xray.path)
        val reply = V2Core.rpc("mobile_config", args)
        if (!reply.optBoolean("ok", false)) return Result.failure(IllegalStateException(reply.optString("error", "failed")))
        val data = reply.getJSONObject("data")
        val file = File(File(context.applicationContext.filesDir, "V2Open"), "mobile-config.json")
        file.writeText(data.getString("config"))
        return Result.success(Plan(file.path, data.optString("profile_name"), data.optString("id")))
    }

    /** Plans and starts the service; null when started, else the error. Needs VPN consent already. */
    fun start(context: Context, smart: Boolean? = null): String? {
        if (VpnService.prepare(context) != null) return "VPN permission was not granted"
        val plan = plan(context, smart).getOrElse { return it.message }
        BoxVpnService.start(context, plan)
        return null
    }

    val running: Boolean get() = VpnState.status.value.let { it == VpnStatus.Started || it == VpnStatus.Starting }
}
