package app.v2open.core

import org.json.JSONObject

/** Port of the Mac `ImportURL.linkText`: deep links normalized before `import` (Hiddify / sub schemes). */
object ImportLinks {
    /** Schemes V2Open opens, the same list as the Mac's `CFBundleURLSchemes` (manifest intent filter). */
    val schemes = listOf(
        "v2open", "v2box", "hiddify", "sub", "clash", "clashx", "vless", "vmess", "trojan", "ss", "ssr",
        "hy2", "hysteria", "hysteria2", "tuic", "anytls", "naive+https", "naive+quic", "warp", "vpn",
        "wireguard", "ssh", "socks", "ping", "dnstt", "masterdns", "chain",
    )

    fun linkText(url: String): String {
        val scheme = url.substringBefore(':').lowercase()
        if (scheme == "hiddify") {
            val rest = url.substringAfter("://", "")
            if (rest.startsWith("import/") || rest == "import") {
                val payload = rest.removePrefix("import").removePrefix("/")
                return "hiddify://import/$payload"
            }
        }
        if (scheme == "sub" && url.startsWith("sub:/") && !url.startsWith("sub://")) return "sub://" + url.removePrefix("sub:/")
        return url
    }

    /** `v2open://import?text=…` carries the payload; without `text` the whole URL is imported. */
    fun payload(url: String, textParam: String?): String =
        if (url.lowercase().startsWith("v2open:") && !textParam.isNullOrBlank()) textParam else linkText(url)
}

/** Port of the Mac `ClashYAML`: a one-proxy Clash YAML snippet for a profile. */
object ClashYaml {
    fun quote(value: String): String = buildString {
        append('"')
        for (ch in value) when {
            ch == '"' -> append("\\\"")
            ch == '\\' -> append("\\\\")
            ch == '\n' -> append("\\n")
            ch == '\r' -> append("\\r")
            ch == '\t' -> append("\\t")
            ch.code < 0x20 -> append(String.format(java.util.Locale.US, "\\x%02X", ch.code))
            else -> append(ch)
        }
        append('"')
    }

    fun make(profile: JSONObject): String {
        fun str(key: String) = profile.optString(key)
        val name = quote(profile.optString("remark").ifEmpty { "proxy" })
        val proto = str("protocol").lowercase()
        val server = quote(str("address"))
        val port = profile.optInt("port")
        val tls = str("tls").isNotEmpty() && str("tls") != "none"
        val network = quote(str("network").ifEmpty { "tcp" })
        val lines = mutableListOf("proxies:", "  - name: $name")
        when (proto) {
            "ss", "shadowsocks" -> lines += listOf(
                "    type: ss", "    server: $server", "    port: $port",
                "    cipher: ${quote(str("method").ifEmpty { "aes-128-gcm" })}", "    password: ${quote(str("password"))}",
            )
            "vmess" -> lines += listOf(
                "    type: vmess", "    server: $server", "    port: $port", "    uuid: ${quote(str("uuid"))}",
                "    alterId: 0", "    cipher: auto", "    tls: $tls", "    network: $network",
            )
            "trojan" -> lines += listOf(
                "    type: trojan", "    server: $server", "    port: $port",
                "    password: ${quote(if (profile.has("password")) str("password") else str("uuid"))}",
                "    sni: ${quote(str("sni").ifEmpty { str("address") })}",
            )
            else -> lines += listOf(
                "    type: ${proto.ifEmpty { "vless" }}", "    server: $server", "    port: $port",
                "    uuid: ${quote(str("uuid"))}", "    tls: $tls", "    network: $network",
            )
        }
        return lines.joinToString("\n")
    }
}
