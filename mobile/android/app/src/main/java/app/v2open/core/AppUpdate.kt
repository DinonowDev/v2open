package app.v2open.core

import android.content.Context
import android.content.pm.PackageManager
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * Port of the Mac `AppUpdater`: the latest GitHub release of DinonowDev/v2open, compared by
 * version and build. "Download and install" fetches the release's `.apk` for this phone (an asset
 * named like `V2Open-…-build12-android-arm64-v8a.apk`) inside the app, checks it against the
 * SHA-256 GitHub publishes for the asset and against this app's signing certificate, then hands
 * it to the system installer. Without an APK the banner opens the release page.
 */
object AppUpdate {
    /**
     * Whether an automatic check opens the update prompt: only for a newer release the user has not
     * skipped ("Skip this version" stores its [Version.display]) and not put off for this run
     * ("Remind me later"). Same rule as the Mac's `v2openShouldPromptUpdate`.
     */
    fun shouldPrompt(found: Version, current: Version, skipped: String, snoozed: Boolean): Boolean =
        found.isNewer(current) && !snoozed && skipped != found.display

    const val REPO = "DinonowDev/v2open"

    data class Version(val major: Int, val minor: Int, val patch: Int, val build: Int) {
        fun isNewer(than: Version): Boolean = when {
            major != than.major -> major > than.major
            minor != than.minor -> minor > than.minor
            patch != than.patch -> patch > than.patch
            else -> build > than.build
        }

        val display: String get() = if (build > 0) "$major.$minor.$patch ($build)" else "$major.$minor.$patch"
    }

    data class Release(val version: Version, val notes: String, val page: String, val apk: String?, val sha256: String? = null)

    /** GitHub's asset `digest` (`sha256:<hex>`) as lowercase hex, or null for anything else. */
    fun digestSha256(digest: String?): String? {
        val lower = digest?.trim()?.lowercase() ?: return null
        if (!lower.startsWith("sha256:")) return null
        val hex = lower.removePrefix("sha256:")
        return hex.takeIf { it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }
    }

    fun parse(version: String, build: Int = 0): Version {
        val parts = version.trim().removePrefix("v").removePrefix("V").split('.').map { p -> p.takeWhile(Char::isDigit).toIntOrNull() ?: 0 }
        return Version(parts.getOrElse(0) { 0 }, parts.getOrElse(1) { 0 }, parts.getOrElse(2) { 0 }, build)
    }

    /** `build12` in an asset name, as the Mac's `v2openAssetBuild`. */
    fun assetBuild(name: String): Int = Regex("build(\\d+)").find(name)?.groupValues?.get(1)?.toIntOrNull() ?: 0

    /**
     * The Android package among the release assets: an `.apk` with `android` in its name, newest build
     * first. A release carries one APK per ABI (`…-android-arm64-v8a.apk`) and a `…-android-universal.apk`:
     * take the first of the phone's [abis] (Build.SUPPORTED_ABIS, best first), else universal, else any.
     */
    fun pickApk(names: List<String>, abis: List<String> = emptyList()): String? {
        val apks = names.filter { it.endsWith(".apk", true) && it.contains("android", true) }
        val newest = apks.maxOfOrNull(::assetBuild) ?: return null
        val candidates = apks.filter { assetBuild(it) == newest }
        return abis.firstNotNullOfOrNull { abi -> candidates.firstOrNull { it.endsWith("-$abi.apk", true) } }
            ?: candidates.firstOrNull { it.contains("universal", true) }
            ?: candidates.first()
    }

    /** Reads the GitHub `releases/latest` answer. Pure, unit tested. */
    fun release(json: JSONObject, abis: List<String> = emptyList()): Release {
        val assets = json.optJSONArray("assets")
        val names = (0 until (assets?.length() ?: 0)).mapNotNull { assets?.optJSONObject(it)?.optString("name") }
        val picked = pickApk(names, abis)
        val asset = picked?.let { name ->
            (0 until assets!!.length()).map { assets.optJSONObject(it) }.firstOrNull { it?.optString("name") == name }
        }
        val url = asset?.optString("browser_download_url")?.takeIf { it.isNotEmpty() }
        return Release(
            parse(json.optString("tag_name"), assetBuild(picked.orEmpty())),
            json.optString("body").take(4000),
            json.optString("html_url"),
            url,
            digestSha256(asset?.optString("digest")),
        )
    }

    /** Network call: run off the main thread. Throws with a short message on failure. */
    fun fetchLatest(): Release {
        val connection = URL("https://api.github.com/repos/$REPO/releases/latest").openConnection() as HttpURLConnection
        connection.setRequestProperty("Accept", "application/vnd.github+json")
        connection.setRequestProperty("User-Agent", "V2Open")
        connection.connectTimeout = 20_000
        connection.readTimeout = 20_000
        try {
            val code = connection.responseCode
            if (code != 200) throw IllegalStateException("HTTP $code")
            val body = connection.inputStream.bufferedReader().use { it.readText() }
            return release(JSONObject(body), android.os.Build.SUPPORTED_ABIS.toList())
        } finally {
            connection.disconnect()
        }
    }

    /** Downloads [url] to [dest] (follows GitHub's redirect), reporting 0…1. Network: off the main thread. */
    fun download(url: String, dest: File, onProgress: (Float) -> Unit) {
        dest.parentFile?.mkdirs()
        val part = File(dest.path + ".part")
        val connection = URL(url).openConnection() as HttpURLConnection
        connection.instanceFollowRedirects = true
        connection.setRequestProperty("User-Agent", "V2Open")
        connection.connectTimeout = 20_000
        connection.readTimeout = 60_000
        try {
            val code = connection.responseCode
            if (code !in 200..299) throw IllegalStateException("HTTP $code")
            val total = connection.contentLengthLong
            var done = 0L
            var last = -1
            connection.inputStream.use { input ->
                part.outputStream().use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        output.write(buffer, 0, read)
                        done += read
                        if (total > 0) {
                            val percent = (done * 100 / total).toInt()
                            if (percent != last) { last = percent; onProgress(percent / 100f) }
                        }
                    }
                }
            }
            dest.delete()
            if (!part.renameTo(dest)) throw IllegalStateException("rename failed")
        } finally {
            connection.disconnect()
            part.delete()
        }
    }

    fun sha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                digest.update(buffer, 0, read)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    /** Whether [apk] is the same package as this app, signed with the same certificate (the Mac's Team ID check). */
    @Suppress("DEPRECATION")
    fun sameSigner(context: Context, apk: File): Boolean {
        val pm = context.packageManager
        val modern = android.os.Build.VERSION.SDK_INT >= 28
        val flags = if (modern) PackageManager.GET_SIGNING_CERTIFICATES else PackageManager.GET_SIGNATURES
        val incoming = pm.getPackageArchiveInfo(apk.path, flags) ?: return false
        if (incoming.packageName != context.packageName) return false
        val installed = pm.getPackageInfo(context.packageName, flags)
        fun certs(info: android.content.pm.PackageInfo): Set<String> =
            (if (modern) info.signingInfo?.apkContentsSigners else info.signatures).orEmpty().map { sig ->
                MessageDigest.getInstance("SHA-256").digest(sig.toByteArray()).joinToString("") { "%02x".format(it) }
            }.toSet()
        val mine = certs(installed)
        val theirs = certs(incoming)
        return mine.isNotEmpty() && mine == theirs
    }
}
