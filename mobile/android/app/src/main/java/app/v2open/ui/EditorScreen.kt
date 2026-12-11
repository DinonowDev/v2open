package app.v2open.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import org.json.JSONArray
import org.json.JSONObject

private val PROTOCOLS = listOf(
    "vless" to "VLESS", "vmess" to "VMess", "trojan" to "Trojan", "shadowsocks" to "SS", "shadowsocksr" to "SSR",
    "hysteria2" to "Hy2", "hysteria" to "Hy1", "tuic" to "TUIC", "anytls" to "AnyTLS", "naive" to "Naive",
    "warp" to "WARP", "chain" to "Chain", "wireguard" to "WG", "ssh" to "SSH", "socks" to "SOCKS", "http" to "HTTP",
    "dnstt" to "DNSTT", "masterdns" to "MDNS", "ping" to "Ping",
)
private val HOP_PROTOCOLS = listOf(
    "vless" to "VLESS", "vmess" to "VMess", "trojan" to "Trojan", "shadowsocks" to "SS", "tuic" to "TUIC", "anytls" to "AnyTLS",
    "naive" to "Naive", "hysteria2" to "Hy2", "hysteria" to "Hy1", "wireguard" to "WG", "warp" to "WARP", "socks" to "SOCKS",
    "http" to "HTTP", "ssh" to "SSH",
)
private val AWG_KEYS = listOf("jc", "jmin", "jmax", "s1", "s2", "s3", "s4", "h1", "h2", "h3", "h4", "i1", "i2", "i3", "i4", "i5")
private val NETWORKS = listOf("tcp", "ws", "grpc", "h2", "httpupgrade", "xhttp", "quic")
private val CREDENTIAL_PROTOCOLS = setOf(
    "vless", "vmess", "trojan", "shadowsocks", "shadowsocksr", "hysteria2", "hysteria", "tuic", "anytls", "naive", "ssh",
    "socks", "http", "ping", "dnstt", "masterdns", "wireguard", "warp", "chain", "openvpn",
)
private val PASSWORD_PROTOCOLS = setOf("trojan", "shadowsocks", "hysteria2", "hysteria", "ssh", "socks", "http", "ping", "tuic", "anytls", "naive", "openvpn")

private fun text(value: Any?): String = if (value == null || value == JSONObject.NULL) "" else value.toString()
private fun truthy(value: Any?): Boolean = when (value) {
    is Boolean -> value
    is Number -> value.toInt() != 0
    else -> text(value).lowercase() in setOf("1", "true", "yes", "on")
}

/** Port of `EditorView`: every protocol's fields, chain hops and the WARP actions; Save calls `save_profile`. */
@Composable
fun EditorScreen(model: Model) {
    val proto = text(model.draft["protocol"]).ifEmpty { "vless" }
    val isProxy = proto in setOf("vless", "vmess", "trojan", "hysteria", "hysteria2")
    val tlsOnly = proto in setOf("tuic", "anytls", "naive")
    val ed = Ed(model)

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("manual"))
        Box(Modifier.fillMaxSize()) {
            Column(
                Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                    .padding(horizontal = PageLayout.horizontal)
                    .padding(top = 12.dp, bottom = 92.dp + PageLayout.tabBarClearance),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (proto != "openvpn") EditorSection(model.t("protocol")) {
                    ProtocolChips(proto) { model.draft["protocol"] = it }
                }
                EditorSection(model.t("server")) { ed.server(proto) }
                if (proto in CREDENTIAL_PROTOCOLS) EditorSection(model.t("identity")) { ed.credentials(proto) }
                if (isProxy) {
                    EditorSection(model.t("transport")) { ed.transport() }
                    EditorSection(model.t("security")) { ed.security(proto) }
                }
                if (tlsOnly) EditorSection(model.t("security")) { ed.tlsOnly(proto) }
                if (proto == "shadowsocks") EditorSection(model.t("ssPlugin")) { ed.ssPlugin() }
                if (proto == "wireguard" || proto == "warp") EditorSection(model.t("amneziaWg")) { ed.amnezia(proto) }
            }
            Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
                Box(Modifier.fillMaxWidth().height(18.dp).background(Brush.verticalGradient(listOf(C.bgGradientBottom.copy(alpha = 0f), C.bgGradientBottom))))
                Box(Modifier.fillMaxWidth().background(C.bgGradientBottom).padding(horizontal = PageLayout.horizontal).padding(bottom = 16.dp + PageLayout.tabBarClearance)) {
                    SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { model.saveDraft() }
                }
            }
        }
    }
}

/** Field builders bound to `model.draft`, one method per Mac `@ViewBuilder`. */
private class Ed(val model: Model) {
    val d get() = model.draft
    val fa get() = model.language == "fa"
    fun str(key: String) = text(d[key])

    @Composable
    fun edit(key: String, title: String, icon: ImageVector? = null, secure: Boolean = false, latin: Boolean = true) =
        V2Field(title, str(key), { d[key] = it }, icon = icon, secure = secure, latin = latin, number = key in NUMBER_KEYS)

    @Composable
    fun toggle(key: String, title: String, hint: String? = null) = EditorToggle(title, hint, truthy(d[key])) { d[key] = it }

    @Composable
    fun select(key: String, title: String, options: List<String>, fallback: String, icon: ImageVector? = null) =
        SettingsSelectRow(title, icon, str(key).ifEmpty { fallback }, options.map { it to it }, inset = false) { d[key] = it }

    @Composable
    fun server(proto: String) {
        edit("remark", if (fa) "نام" else "Name", Icons.Filled.TextFields, latin = false)
        when (proto) {
            "openvpn" -> Unit // servers, ports and keys live in the imported .ovpn
            "dnstt", "masterdns" -> {
                edit("domain", "Domain", Icons.Filled.Language)
                edit("dns_server", if (proto == "masterdns") "Resolver" else "DNS", Icons.Filled.Dns)
            }
            else -> {
                edit("address", if (fa) "آدرس" else "Address", Icons.Filled.Lan)
                edit("port", if (fa) "پورت" else "Port", Icons.Filled.Numbers)
            }
        }
    }

    @Composable
    fun credentials(proto: String) {
        if (proto == "vless" || proto == "vmess") {
            edit("uuid", "UUID", Icons.Filled.Key)
            edit("flow", "Flow", Icons.Filled.Air)
        }
        if (proto == "tuic") edit("uuid", "UUID", Icons.Filled.Key)
        if (proto == "naive" || proto == "openvpn") edit("username", "User", Icons.Filled.Person)
        if (proto in PASSWORD_PROTOCOLS) edit("password", "Password", Icons.Filled.Lock, secure = true)
        if (proto == "tuic") {
            select("congestion_control", model.t("congestion"), listOf("bbr", "cubic", "new_reno"), "bbr", Icons.Filled.Speed)
            select("udp_relay_mode", model.t("udpRelay"), listOf("native", "quic"), "native", Icons.Filled.SwapHoriz)
            edit("heartbeat", "Heartbeat (ms)", Icons.Filled.MonitorHeart)
            toggle("zero_rtt", model.t("zeroRtt"))
        }
        if (proto == "naive") {
            toggle("naive_quic", model.t("naiveQuic"))
            edit("insecure_concurrency", model.t("concurrency"), Icons.Filled.Layers)
            edit("extra_headers", model.t("extraHeaders"), Icons.Filled.ViewList)
        }
        if (proto == "shadowsocks") edit("method", "Method", Icons.Filled.EnhancedEncryption)
        if (proto == "shadowsocksr") {
            edit("method", "Method", Icons.Filled.EnhancedEncryption)
            edit("password", "Password", Icons.Filled.Lock, secure = true)
            edit("ssr_protocol", "Protocol", Icons.Filled.Hub)
            edit("obfs", "Obfs", Icons.Filled.VisibilityOff)
        }
        if (proto == "dnstt") edit("pubkey", "Public key", Icons.Filled.Key)
        if (proto == "masterdns") {
            edit("key", "Key", Icons.Filled.Key)
            edit("encryption_method", "Encryption 0-5", Icons.Filled.EnhancedEncryption)
            edit("arq_window_size", "ARQ window", Icons.Filled.GridView)
            edit("arq_initial_rto_seconds", "ARQ initial RTO", Icons.Filled.Timer)
            edit("arq_max_rto_seconds", "ARQ max RTO", Icons.Filled.Timer)
            edit("arq_max_data_retries", "ARQ data retries", Icons.Filled.Refresh)
            edit("arq_inactivity_timeout_seconds", "ARQ inactivity", Icons.Filled.Schedule)
        }
        if (proto == "hysteria" || proto == "hysteria2") {
            edit("up_mbps", "Up Mbps", Icons.Filled.ArrowUpward)
            edit("down_mbps", "Down Mbps", Icons.Filled.ArrowDownward)
            edit("obfs", "Obfs", Icons.Filled.VisibilityOff)
            edit("obfs_password", "Obfs password", Icons.Filled.Lock, secure = true)
        }
        if (proto == "hysteria2") edit("hop_port", model.t("hopPorts"), Icons.Filled.SyncAlt)
        if (proto == "chain") chain()
        if (proto == "wireguard") {
            edit("private_key", "Private key", Icons.Filled.Key, secure = true)
            edit("peer_public_key", "Public key", Icons.Outlined.Key)
            edit("preshared_key", "Pre-shared key", Icons.Filled.VpnKey, secure = true)
            edit("local_address", "Local address", Icons.Filled.Storage)
            edit("allowed_ips", "Allowed IPs", Icons.Filled.FilterList)
            edit("reserved", "Reserved", Icons.Filled.Numbers)
            edit("mtu", "MTU", Icons.Filled.Straighten)
            edit("keepalive", "Keepalive (s)", Icons.Filled.FavoriteBorder)
        }
        if (proto == "warp") warp()
    }

    @Composable
    fun warp() {
        val registered = str("private_key").isNotEmpty()
        val kind = str("account_type")
        Mix(
            if (registered) model.t("warpRegistered") + if (kind.isEmpty()) "" else " · $kind" else model.t("warpNotRegistered"),
            size = 12, color = if (registered) C.cyan else C.muted,
        )
        edit("license", model.t("warpLicense"), Icons.Filled.Key)
        toggle("warp_wow", model.t("warpWow"), model.t("warpWowInfo"))
        edit("mtu", "MTU", Icons.Filled.Straighten)
        val id = str("id")
        if (id.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            SheetActionButton(model.t("warpApplyLicense"), Modifier.weight(1f), icon = Icons.Filled.Verified) {
                model.warpAction("warp_license", JSONObject().put("id", id).put("license", str("license").trim()))
            }
            SheetActionButton(model.t("warpReregister"), Modifier.weight(1f), icon = Icons.Filled.Refresh) {
                model.warpAction("warp_register", JSONObject().put("id", id))
            }
        }
    }

    @Composable
    fun ech() {
        toggle("ech", model.t("ech"), model.t("echInfo"))
        if (truthy(d["ech"])) {
            edit("ech_config", model.t("echConfig"), Icons.Filled.Description)
            edit("ech_query_server_name", model.t("echQueryName"), Icons.Filled.Search)
        }
    }

    @Composable
    fun tlsOnly(proto: String) {
        edit("sni", "SNI", Icons.Filled.Notes)
        edit("alpn", "ALPN", Icons.Filled.TextFields)
        if (proto != "naive") edit("fp", "Fingerprint", Icons.Filled.Fingerprint)
        if (proto == "tuic") toggle("disable_sni", "Disable SNI")
        toggle("insecure", model.t("insecure"))
        ech()
    }

    @Composable
    fun transport() {
        select("network", model.t("network"), NETWORKS, "tcp", Icons.Filled.CellTower)
        select("tls", "TLS", listOf("none", "tls", "reality"), "none", Icons.Filled.Shield)
        if (str("network") == "xhttp") {
            select("mode", "Mode", listOf("auto", "packet-up", "stream-up", "stream-one"), "auto")
            edit("x_padding", "XHTTP padding", Icons.Filled.SwapHoriz)
            edit("xhttp_extra", "XHTTP extra JSON", Icons.Filled.DataObject)
        }
        edit("host", "Host", Icons.Filled.Language)
        edit("path", "Path", Icons.Filled.Route)
    }

    @Composable
    fun security(proto: String) {
        if (str("tls") == "tls" || proto == "hysteria" || proto == "hysteria2") ech()
        edit("alpn", "ALPN", Icons.Filled.TextFields)
        edit("sni", "SNI", Icons.Filled.Notes)
        edit("fp", "Fingerprint", Icons.Filled.Fingerprint)
        edit("pbk", "Reality public key", Icons.Outlined.Key)
        edit("sid", "Short ID", Icons.Filled.Numbers)
        if (str("tls") == "reality") {
            edit("spx", "SpiderX", Icons.Filled.BugReport)
            edit("pqv", "ML-DSA verify", Icons.Filled.Verified)
        }
    }

    private val ssPluginKind: String
        get() = when {
            str("shadowtls_version").isNotEmpty() -> "shadow-tls"
            else -> str("plugin").ifEmpty { "none" }
        }

    @Composable
    fun ssPlugin() {
        val kind = ssPluginKind
        SettingsSelectRow(
            model.t("ssPlugin"), Icons.Filled.Extension, kind,
            listOf("none" to "—", "shadow-tls" to "ShadowTLS", "obfs-local" to "simple-obfs", "v2ray-plugin" to "v2ray-plugin"), inset = false,
        ) {
            when (it) {
                "shadow-tls" -> { d["plugin"] = ""; d["plugin_opts"] = ""; if (str("shadowtls_version").isEmpty()) d["shadowtls_version"] = "3" }
                "none" -> { d["plugin"] = ""; d["plugin_opts"] = ""; d["shadowtls_version"] = "" }
                else -> { d["plugin"] = it; d["shadowtls_version"] = "" }
            }
        }
        if (kind == "shadow-tls") {
            SettingsSelectRow("ShadowTLS", Icons.Filled.Numbers, str("shadowtls_version").ifEmpty { "3" }, listOf("3" to "v3", "2" to "v2", "1" to "v1"), inset = false) {
                d["shadowtls_version"] = it
            }
            edit("shadowtls_password", "ShadowTLS password", Icons.Filled.Lock, secure = true)
            edit("shadowtls_sni", "ShadowTLS SNI", Icons.Filled.Notes)
            edit("fp", "Fingerprint", Icons.Filled.Fingerprint)
        } else if (kind != "none") {
            edit("plugin_opts", model.t("pluginOpts"), Icons.Filled.Tune)
        }
    }

    @Composable
    fun amnezia(proto: String) {
        Mix(model.t("amneziaInfo"), size = 12, color = C.muted)
        for (pair in AWG_KEYS.filterNot { it.startsWith("i") }.chunked(2)) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                for (key in pair) Box(Modifier.weight(1f)) { edit("awg_$key", key.replaceFirstChar(Char::uppercase)) }
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
        if (proto == "wireguard") for (key in AWG_KEYS.filter { it.startsWith("i") }) edit("awg_$key", key.uppercase(), Icons.Filled.GraphicEq)
    }

    // --- chain hops: `draft["chain"]` is a JSON array (or its text) of hop objects ---

    private fun hops(): List<JSONObject> = when (val raw = d["chain"]) {
        is JSONArray -> (0 until raw.length()).mapNotNull { raw.optJSONObject(it) }
        is String -> runCatching { JSONArray(raw) }.getOrNull()?.let { a -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } } ?: emptyList()
        else -> emptyList()
    }

    private fun writeHops(list: List<JSONObject>) { d["chain"] = JSONArray(list.map { JSONObject(it.toString()) }) }

    private fun setHop(index: Int, key: String, value: Any) {
        val list = hops().map { JSONObject(it.toString()) }
        if (index !in list.indices) return
        list[index].put(key, value)
        writeHops(list)
    }

    @Composable
    fun chain() {
        val list = hops()
        list.forEachIndexed { index, hop -> hopCard(index, hop) }
        SheetActionButton(model.t("addHop"), icon = Icons.Filled.Add) {
            writeHops(hops() + JSONObject().put("protocol", "vless").put("address", "").put("port", 443).put("uuid", "").put("password", "").put("network", "tcp").put("tls", "none"))
        }
    }

    @Composable
    private fun hopField(index: Int, hop: JSONObject, key: String, title: String) =
        V2Field(title, text(hop.opt(key)), { setHop(index, key, if (key == "port") it.toIntOrNull() ?: 0 else it) }, number = key in NUMBER_KEYS)

    @Composable
    private fun hopToggle(index: Int, hop: JSONObject, key: String, title: String) =
        EditorToggle(title, null, truthy(hop.opt(key))) { setHop(index, key, it) }

    @Composable
    private fun hopCard(index: Int, hop: JSONObject) {
        val proto = text(hop.opt("protocol")).ifEmpty { "vless" }
        val network = text(hop.opt("network")).ifEmpty { "tcp" }
        val tls = text(hop.opt("tls")).ifEmpty { "none" }
        val proxy = proto in setOf("vless", "vmess", "trojan", "hysteria", "hysteria2", "tuic", "anytls")
        val tlsOnly = proto in setOf("tuic", "anytls", "naive")
        fun f(key: String, title: String) = @Composable { hopField(index, hop, key, title) }
        Column(Modifier.padding(bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Mix("${model.t("hop")} ${index + 1}", size = 13, weight = FontWeight.Bold)
            SettingsSelectRow(model.t("protocol"), null, proto, HOP_PROTOCOLS, inset = false) { setHop(index, "protocol", it) }
            if (proto != "warp") {
                Mix(model.t("server"), size = 11, color = C.muted)
                f("address", if (fa) "آدرس" else "Address")()
                f("port", if (fa) "پورت" else "Port")()
            }
            Mix(model.t("identity"), size = 11, color = C.muted)
            if (proto in setOf("vless", "vmess", "tuic")) {
                f("uuid", "UUID")()
                if (proto == "vless") f("flow", "Flow")()
            }
            if (proto == "tuic") {
                f("congestion_control", model.t("congestion"))()
                f("udp_relay_mode", model.t("udpRelay"))()
                f("heartbeat", "Heartbeat (ms)")()
                hopToggle(index, hop, "zero_rtt", model.t("zeroRtt"))
                hopToggle(index, hop, "disable_sni", "Disable SNI")
            }
            if (proto == "naive") {
                f("username", "User")()
                hopToggle(index, hop, "naive_quic", model.t("naiveQuic"))
            }
            if (proto in setOf("trojan", "shadowsocks", "hysteria2", "hysteria", "socks", "http", "ssh", "tuic", "anytls", "naive")) f("password", "Password")()
            if (proto == "shadowsocks") {
                f("method", "Method")(); f("plugin", model.t("ssPlugin"))(); f("shadowtls_version", "ShadowTLS v")()
                f("shadowtls_password", "ShadowTLS password")(); f("shadowtls_sni", "ShadowTLS SNI")()
            }
            if (proto == "ssh") f("username", "User")()
            if (proto == "hysteria" || proto == "hysteria2") {
                f("up_mbps", "Up Mbps")(); f("down_mbps", "Down Mbps")(); f("obfs", "Obfs")(); f("obfs_password", "Obfs password")()
            }
            if (proto == "hysteria2") f("hop_port", model.t("hopPorts"))()
            if (proto == "wireguard" || proto == "warp") {
                f("private_key", "Private key")(); f("peer_public_key", "Peer public key")(); f("local_address", "Local address")()
                f("reserved", "Reserved")(); f("mtu", "MTU")()
                for (key in AWG_KEYS.filter { !it.startsWith("i") || proto == "wireguard" }) {
                    f("awg_$key", if (key.startsWith("i")) key.uppercase() else key.replaceFirstChar(Char::uppercase))()
                }
            }
            if (proto == "warp") {
                Mix(model.t("warpChainHopHint"), size = 11, color = C.muted)
                f("license", model.t("warpLicense"))()
            }
            if (proxy && !tlsOnly) {
                Mix(model.t("transport"), size = 11, color = C.muted)
                SettingsSelectRow(model.t("network"), null, network, NETWORKS.map { it to it }, inset = false) { setHop(index, "network", it) }
                f("host", "Host")(); f("path", "Path")()
                if (network == "grpc") f("service_name", "gRPC service")()
                if (network == "xhttp") { f("mode", "XHTTP mode")(); f("x_padding", "XHTTP padding")(); f("xhttp_extra", "XHTTP extra JSON")() }
            }
            if (proxy || tlsOnly) {
                Mix(model.t("security"), size = 11, color = C.muted)
                if (!tlsOnly) SettingsSelectRow("TLS", null, tls, listOf("none", "tls", "reality").map { it to it }, inset = false) { setHop(index, "tls", it) }
                f("sni", "SNI")(); f("alpn", "ALPN")()
                if (!tlsOnly) f("fp", "Fingerprint")()
                if (tls == "reality" && !tlsOnly) { f("pbk", "Reality public key")(); f("sid", "Short ID")(); f("spx", "SpiderX")(); f("pqv", "ML-DSA verify")() }
                f("ech_config", model.t("echConfig"))(); f("ech_query_server_name", model.t("echQueryName"))()
            }
            SheetActionButton(model.t("deleteRule"), danger = true, icon = Icons.Outlined.Delete) {
                writeHops(hops().filterIndexed { i, _ -> i != index })
            }
        }
    }
}

/** `EditorSection`: section label above a card with 14dp padding. */
@Composable
fun EditorSection(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SettingsSectionLabel(title)
        SettingsCard {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp), content = content)
        }
    }
}

/** `ProtocolChipPicker`: adaptive grid of protocol chips (min 72dp wide). */
@Composable
private fun ProtocolChips(value: String, onSelect: (String) -> Unit) {
    BoxWithConstraints {
        val columns = maxOf(1, ((maxWidth + 8.dp) / (72.dp + 8.dp)).toInt())
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (row in PROTOCOLS.chunked(columns)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((id, label) in row) {
                        val on = id == value
                        val shape = RoundedCornerShape(10.dp)
                        Box(
                            Modifier.weight(1f).height(34.dp).clip(shape)
                                .background(if (on) Brush.linearGradient(listOf(C.cyan, C.accent)) else SolidColor(C.fieldFill))
                                .border(1.dp, if (on) Color.Transparent else C.line, shape)
                                .quietClick { onSelect(id) },
                            contentAlignment = Alignment.Center,
                        ) { BasicText(label, style = interStyle(12, FontWeight.Bold, if (on) C.onAccent else C.text), maxLines = 1) }
                    }
                    repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun EditorToggle(title: String, hint: String?, isOn: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(title, size = 14, weight = FontWeight.Medium)
            if (!hint.isNullOrEmpty()) Mix(hint, size = 12, color = C.muted)
        }
        Spacer(Modifier.width(8.dp))
        SoftSwitch(isOn, onChange)
    }
}

/** `V2Field`: label above a field-styled input, optional leading icon and a show/hide eye for secrets. */
/** Editor fields that hold a plain number: they open the number keyboard. */
internal val NUMBER_KEYS = setOf(
    "port", "heartbeat", "insecure_concurrency", "encryption_method", "arq_window_size", "arq_initial_rto_seconds",
    "arq_max_rto_seconds", "arq_max_data_retries", "arq_inactivity_timeout_seconds", "up_mbps", "down_mbps", "mtu", "keepalive",
)

@Composable
fun V2Field(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    icon: ImageVector? = null,
    secure: Boolean = false,
    latin: Boolean = true,
    placeholder: String = label,
    lines: Int = 1,
    /** Digits only: opens the number keyboard (ports, MTU, intervals). */
    number: Boolean = false,
) {
    var focused by remember { mutableStateOf(false) }
    var revealed by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(14.dp)
    val persian = value.any { it in '؀'..'ۿ' }
    Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
        if (label.isNotEmpty()) Mix(label, size = 12, weight = FontWeight.SemiBold, color = if (focused) C.cyan else C.muted)
        Row(
            Modifier.fillMaxWidth().clip(shape).background(if (focused) C.fieldFillFocus else C.fieldFill)
                .border(if (focused) 1.5.dp else 1.dp, if (focused) C.fieldStrokeFocus else C.fieldStroke, shape)
                .padding(start = 14.dp, end = if (secure) 8.dp else 14.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = if (lines > 1) Alignment.Top else Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (icon != null) Glyph(icon, 16.dp, if (focused) C.cyan else C.muted, if (lines > 1) Modifier.padding(top = 2.dp) else Modifier)
            // Keys, hosts and UUIDs read left to right even in Persian/Arabic; the placeholder follows them.
            val direction = if (latin && !persian) LayoutDirection.Ltr else LocalLayoutDirection.current
            CompositionLocalProvider(LocalLayoutDirection provides direction) {
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) {
                        if (placeholder.any { it in '\u0600'..'\u06FF' }) Mix(placeholder, size = 15, color = C.muted.copy(alpha = 0.6f), maxLines = lines)
                        else BasicText(placeholder, style = interStyle(15, FontWeight.Normal, C.muted.copy(alpha = 0.6f)), maxLines = lines)
                    }
                    BasicTextField(
                        value, onChange,
                        singleLine = lines == 1,
                        minLines = lines,
                        textStyle = if (persian) vazirStyle(15, FontWeight.Medium, C.text) else interStyle(15, FontWeight.Medium, C.text),
                        cursorBrush = SolidColor(C.cyan),
                        visualTransformation = if (secure && !revealed) PasswordVisualTransformation() else VisualTransformation.None,
                        keyboardOptions = KeyboardOptions(
                            keyboardType = if (secure && !revealed) KeyboardType.Password else if (number) KeyboardType.Number else if (latin) KeyboardType.Uri else KeyboardType.Text,
                            autoCorrectEnabled = false,
                        ),
                        modifier = Modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused },
                    )
                }
            }
            if (secure) Box(Modifier.size(28.dp).clip(RoundedCornerShape(8.dp)).quietClick { revealed = !revealed }, contentAlignment = Alignment.Center) {
                Glyph(if (revealed) Icons.Filled.VisibilityOff else Icons.Filled.Visibility, 15.dp, C.muted)
            }
        }
    }
}
