package app.v2open.core

/**
 * App tunnel settings that change the running tunnel (port of `TunnelAppList.liveRoutingKeys`).
 * Android sets the app list on the VPN interface itself, so the app re-plans and restarts the
 * tunnel once the edits settle instead of the Mac's in-place `reload_routing`.
 */
object LiveRouting {
    val keys = setOf("per_app_mode", "per_app_packages", "per_app_domains")

    /** How long to wait after the last edit before restarting, as on the Mac. */
    const val SETTLE_MS = 700L

    fun applies(key: String): Boolean = key in keys
}
