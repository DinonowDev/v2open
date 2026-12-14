package app.v2open.core

import android.content.Context
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID

/** Size caps for files other apps hand to V2Open (share, open with, pickers). */
object Limits {
    /** Configs, subscriptions, NPV and `.v2box` files are far below this; a bigger stream is refused. */
    const val IMPORT_BYTES = 20L * 1024 * 1024
}

/**
 * Reads at most [max] bytes; null when the stream is longer. A shared "file" can be any content
 * provider, and reading it whole without a cap ran the app out of memory.
 */
fun InputStream.readCapped(max: Long = Limits.IMPORT_BYTES): ByteArray? {
    val out = java.io.ByteArrayOutputStream()
    return if (copyCapped(out, max)) out.toByteArray() else null
}

/** Copies at most [max] bytes; false (and stops) when the stream is longer. */
fun InputStream.copyCapped(out: OutputStream, max: Long = Limits.IMPORT_BYTES): Boolean {
    val buffer = ByteArray(64 * 1024)
    var total = 0L
    while (true) {
        val n = read(buffer)
        if (n < 0) return true
        total += n
        if (total > max) return false
        out.write(buffer, 0, n)
    }
}

/**
 * A random token known only to V2Open. MainActivity is exported (share links open it), so its
 * "connect now" action is honoured only from the app's own widget, tile, alerts and shortcuts,
 * which carry this token; another app cannot read it.
 */
object ConnectToken {
    const val EXTRA = "app.v2open.extra.TOKEN"

    fun get(context: Context): String {
        val prefs = context.applicationContext.getSharedPreferences("internal", Context.MODE_PRIVATE)
        prefs.getString("connect_token", null)?.let { return it }
        val token = UUID.randomUUID().toString()
        prefs.edit().putString("connect_token", token).apply()
        return token
    }

    fun valid(context: Context, value: String?): Boolean = value != null && value == get(context)
}
