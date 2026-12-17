package app.v2open.vpn

/**
 * The ongoing notification's line for the tunnel's real state: "Connected to {name}" only once
 * sing-box is up, "Connecting · {name}" while it starts (also while switching to another config).
 * [text] looks up a locale key with its `{…}` variables.
 */
internal fun notificationText(started: Boolean, title: String, text: (String, Map<String, String>) -> String): String = when {
    started && title.isNotEmpty() -> text("menuConnectedTo", mapOf("name" to title))
    started -> text("connected", emptyMap())
    title.isNotEmpty() -> "${text("connecting", emptyMap())} · $title"
    else -> text("connecting", emptyMap())
}

/**
 * Whether picking config [picked] should move the running tunnel to it, as on the Mac: only while
 * connected with a single config (Smart Connect picks its own), and only for a different config.
 */
fun switchOnSelect(running: Boolean, smart: Boolean, current: String, picked: String): Boolean =
    running && !smart && picked.isNotEmpty() && picked != current
