package app.v2open.core

import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Port of the Mac `AppUpdater` check: the latest GitHub release of DinonowDev/v2open, compared by
 * version and build. Android does not install anything itself: the banner opens the release's
 * `.apk` (an asset named like `v2open-android-…-build12.apk`) or, without one, the release page.
 */
object AppUpdate {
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

    data class Release(val version: Version, val notes: String, val page: String, val apk: String?)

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
        val url = picked?.let { name ->
            (0 until assets!!.length()).map { assets.optJSONObject(it) }.firstOrNull { it?.optString("name") == name }?.optString("browser_download_url")
        }?.takeIf { it.isNotEmpty() }
        return Release(parse(json.optString("tag_name"), assetBuild(picked.orEmpty())), json.optString("body"), json.optString("html_url"), url)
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
}
