package app.v2open.core

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import org.json.JSONArray
import org.json.JSONObject
import java.net.Inet4Address
import java.net.Inet6Address
import java.net.NetworkInterface

/**
 * What the Mac's `diagnostics` gets from ifconfig / scutil / netstat / route, read from Android's
 * network APIs and passed to the core as `diagnostics {device}` (see `device_facts` in diagnostics.rs).
 */
object DeviceNet {
    private const val NO_BSSID = "02:00:00:00:00:00"

    /**
     * The phone's own network (not V2Open's VPN) as On Demand sees it: `wifi`, `cellular`,
     * `ethernet`, `other` or "" offline, and the Wi-Fi name when Android shows it.
     */
    @Suppress("DEPRECATION")
    fun uplink(context: Context): Pair<String, String> {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return "" to ""
        val caps = cm.allNetworks.mapNotNull { cm.getNetworkCapabilities(it) }.filter {
            !it.hasTransport(NetworkCapabilities.TRANSPORT_VPN) && it.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        }
        val kind = when {
            caps.any { it.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) } -> "wifi"
            caps.any { it.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) } -> "ethernet"
            caps.any { it.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) } -> "cellular"
            caps.isNotEmpty() -> "other"
            else -> ""
        }
        return kind to if (kind == "wifi") wifi(context).first else ""
    }

    /** Android 10+ shows the Wi-Fi name to an app in the background only with "Allow all the time". */
    fun backgroundLocationGranted(context: Context): Boolean = locationGranted(context) &&
        (android.os.Build.VERSION.SDK_INT < 29 ||
            context.checkSelfPermission(Manifest.permission.ACCESS_BACKGROUND_LOCATION) == PackageManager.PERMISSION_GRANTED)

    fun locationGranted(context: Context): Boolean =
        context.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED

    /** Wi-Fi name and BSSID; Android hides them without location permission. */
    @Suppress("DEPRECATION")
    fun wifi(context: Context): Pair<String, String> {
        if (!locationGranted(context)) return "" to ""
        val info = runCatching { context.applicationContext.getSystemService(WifiManager::class.java).connectionInfo }.getOrNull()
            ?: return "" to ""
        val ssid = info.ssid.orEmpty().trim('"').takeUnless { it == WifiManager.UNKNOWN_SSID.trim('<', '>') || it == "<unknown ssid>" }.orEmpty()
        val bssid = info.bssid.orEmpty().takeUnless { it == NO_BSSID }.orEmpty()
        return ssid to bssid
    }

    fun collect(context: Context): JSONObject {
        val cm = context.getSystemService(ConnectivityManager::class.java)
        val networks = runCatching { cm.allNetworks.toList() }.getOrDefault(emptyList())
        // The phone's own uplink, not V2Open's VPN (which is the active network while connected).
        var uplink: Pair<NetworkCapabilities, LinkProperties>? = null
        val routes = JSONArray()
        for (network in networks) {
            val caps = cm.getNetworkCapabilities(network) ?: continue
            val link = cm.getLinkProperties(network) ?: continue
            if (uplink == null && !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            ) uplink = caps to link
            for (route in link.routes) {
                val dest = if (route.isDefaultRoute) "default" else route.destination.toString()
                val via = route.gateway?.hostAddress?.takeUnless { it == "0.0.0.0" || it == "::" }?.let { " via $it" }.orEmpty()
                val dev = (route.`interface` ?: link.interfaceName)?.let { " dev $it" }.orEmpty()
                routes.put("$dest$via$dev")
            }
        }
        val caps = uplink?.first
        val link = uplink?.second
        val kind = when {
            caps == null -> ""
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "cellular"
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> "ethernet"
            else -> "other"
        }
        // The IPv4 gateway first, like `route -n get default` on the Mac.
        val gateways = link?.routes.orEmpty().filter { it.isDefaultRoute }.mapNotNull { it.gateway }
            .filterNot { it.isAnyLocalAddress }
        val gateway = (gateways.firstOrNull { it is Inet4Address } ?: gateways.firstOrNull())?.hostAddress?.substringBefore('%').orEmpty()
        val dns = JSONArray().also { list -> link?.dnsServers?.forEach { addr -> addr.hostAddress?.let { list.put(it) } } }
        val proxy = link?.httpProxy ?: cm.defaultProxy
        val (ssid, _) = if (kind == "wifi") wifi(context) else "" to ""
        return JSONObject()
            .put("network", kind)
            .put("interface", link?.interfaceName.orEmpty())
            .put("gateway", gateway)
            .put("ssid", ssid)
            .put("ifaces", interfaces(kind, link?.interfaceName.orEmpty()))
            .put("dns_servers", dns)
            .put("routes", routes)
            .put(
                "proxy",
                JSONObject()
                    .put("host", proxy?.host.orEmpty())
                    .put("port", proxy?.port ?: 0)
                    .put("pac", proxy?.pacFileUrl?.takeUnless { it == android.net.Uri.EMPTY }?.toString().orEmpty()),
            )
    }

    private fun interfaces(kind: String, uplink: String): JSONArray {
        val rows = JSONArray()
        val all = runCatching { NetworkInterface.getNetworkInterfaces()?.toList() }.getOrNull().orEmpty()
        for (nic in all) {
            if (nic.isLoopback) continue
            val addresses = nic.inetAddresses.toList()
            val v4 = addresses.filterIsInstance<Inet4Address>().firstOrNull()?.hostAddress.orEmpty()
            val v6 = addresses.filterIsInstance<Inet6Address>()
                .firstOrNull { !it.isLinkLocalAddress && !it.isLoopbackAddress }?.hostAddress?.substringBefore('%').orEmpty()
            val row = JSONObject().put("name", nic.name).put("ipv4", v4).put("ipv6", v6).put("up", nic.isUp)
            if (nic.name == uplink && kind.isNotEmpty() && kind != "other") row.put("kind", kind)
            rows.put(row)
        }
        return rows
    }
}
