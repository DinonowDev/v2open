package app.v2open.core

import org.json.JSONObject

/** JNI bridge to the shared Rust core (native/core/src/android.rs). Same RPC as the macOS app. */
object V2Core {
    init { System.loadLibrary("v2core") }

    @JvmStatic external fun init(dataDir: String, singbox: String, rules: String): Int
    @JvmStatic private external fun call(method: String, args: String): String?

    /**
     * Set by the VPN service while its tun is up: takes a socket out of the VPN
     * (`VpnService.protect`). The core's pings and Smart Connect race need it, or the tun stack
     * answers them locally with a fake 1-5 ms.
     */
    @Volatile var protector: ((Int) -> Boolean)? = null

    /**
     * Called by the core (native/core/src/android.rs `protect`) from any thread: 0 no VPN is up,
     * 1 protected, 2 failed. A negative fd only asks whether a VPN is up (1).
     */
    @JvmStatic fun protect(fd: Int): Int = protectResult(protector, fd)

    /** Returns the `{ok, data | error}` envelope, like `v2RPC` in Swift. */
    fun rpc(method: String, args: JSONObject = JSONObject()): JSONObject {
        val raw = call(method, args.toString()) ?: return JSONObject().put("ok", false).put("error", "not ready")
        return runCatching { JSONObject(raw) }.getOrElse { JSONObject().put("ok", false).put("error", "bad reply") }
    }
}

/** [V2Core.protect]'s answer for [protector] and [fd]. */
internal fun protectResult(protector: ((Int) -> Boolean)?, fd: Int): Int = when {
    protector == null -> 0
    fd < 0 -> 1
    runCatching { protector(fd) }.getOrDefault(false) -> 1
    else -> 2
}
