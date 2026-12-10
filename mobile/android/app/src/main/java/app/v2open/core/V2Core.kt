package app.v2open.core

import org.json.JSONObject

/** JNI bridge to the shared Rust core (native/core/src/android.rs). Same RPC as the macOS app. */
object V2Core {
    init { System.loadLibrary("v2core") }

    @JvmStatic external fun init(dataDir: String, singbox: String, rules: String): Int
    @JvmStatic private external fun call(method: String, args: String): String?

    /** Returns the `{ok, data | error}` envelope, like `v2RPC` in Swift. */
    fun rpc(method: String, args: JSONObject = JSONObject()): JSONObject {
        val raw = call(method, args.toString()) ?: return JSONObject().put("ok", false).put("error", "not ready")
        return runCatching { JSONObject(raw) }.getOrElse { JSONObject().put("ok", false).put("error", "bad reply") }
    }
}
