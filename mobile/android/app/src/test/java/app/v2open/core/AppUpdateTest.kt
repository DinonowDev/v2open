package app.v2open.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppUpdateTest {
    @Test fun comparesVersionThenBuild() {
        val current = AppUpdate.parse("1.4.0", 10)
        assertTrue(AppUpdate.parse("v1.4.1").isNewer(current))
        assertTrue(AppUpdate.parse("1.4.0", 11).isNewer(current))
        assertFalse(AppUpdate.parse("1.4.0", 10).isNewer(current))
        assertFalse(AppUpdate.parse("1.3.9", 99).isNewer(current))
        assertTrue(AppUpdate.parse("2.0").isNewer(current))
        assertEquals("1.4.0 (10)", current.display)
        assertEquals("1.5.0", AppUpdate.parse("1.5.0-beta").display)
    }

    @Test fun picksTheNewestAndroidApk() {
        val names = listOf(
            "V2Open-1.5.0-macos-arm64-build12.zip",
            "v2open-android-1.5.0-build11.apk",
            "v2open-android-1.5.0-build12.apk",
            "notes.apk.txt",
        )
        assertEquals("v2open-android-1.5.0-build12.apk", AppUpdate.pickApk(names))
        assertNull(AppUpdate.pickApk(listOf("V2Open-1.5.0-macos-arm64-build12.zip")))
        assertEquals(12, AppUpdate.assetBuild("x-build12.apk"))
        assertEquals(0, AppUpdate.assetBuild("x.apk"))
    }

    @Test fun picksTheApkForThePhonesAbi() {
        val names = listOf(
            "V2Open-1.5.0-build12-macos-arm64.zip",
            "V2Open-1.5.0-build12-android-arm64-v8a.apk",
            "V2Open-1.5.0-build12-android-armeabi-v7a.apk",
            "V2Open-1.5.0-build12-android-x86_64.apk",
            "V2Open-1.5.0-build12-android-universal.apk",
            "V2Open-1.4.0-build11-android-armeabi-v7a.apk",
        )
        assertEquals("V2Open-1.5.0-build12-android-arm64-v8a.apk", AppUpdate.pickApk(names, listOf("arm64-v8a", "armeabi-v7a")))
        assertEquals("V2Open-1.5.0-build12-android-armeabi-v7a.apk", AppUpdate.pickApk(names, listOf("armeabi-v7a", "armeabi")))
        assertEquals("V2Open-1.5.0-build12-android-x86_64.apk", AppUpdate.pickApk(names, listOf("x86_64", "x86")))
        // An ABI with no APK of its own, or no ABI list, falls back to the universal APK.
        assertEquals("V2Open-1.5.0-build12-android-universal.apk", AppUpdate.pickApk(names, listOf("x86")))
        assertEquals("V2Open-1.5.0-build12-android-universal.apk", AppUpdate.pickApk(names))
        // The newest build wins over an older APK for the same ABI.
        assertEquals("V2Open-1.4.0-build11-android-armeabi-v7a.apk",
            AppUpdate.pickApk(names.filter { "1.5.0" !in it }, listOf("armeabi-v7a")))
    }

    @Test fun readsGithubLatestRelease() {
        val json = JSONObject(
            """{"tag_name":"v1.5.0","body":"Fixes","html_url":"https://github.com/DinonowDev/v2open/releases/tag/v1.5.0",
            "assets":[{"name":"V2Open-1.5.0-macos-arm64-build12.zip","browser_download_url":"https://example.com/mac.zip"},
                      {"name":"v2open-android-1.5.0-build12.apk","browser_download_url":"https://example.com/app.apk"}]}""",
        )
        val release = AppUpdate.release(json)
        assertEquals(AppUpdate.Version(1, 5, 0, 12), release.version)
        assertEquals("Fixes", release.notes)
        assertEquals("https://example.com/app.apk", release.apk)

        val macOnly = AppUpdate.release(JSONObject("""{"tag_name":"1.5.0","html_url":"https://example.com/r","assets":[]}"""))
        assertNull(macOnly.apk)
        assertEquals(AppUpdate.Version(1, 5, 0, 0), macOnly.version)
        assertEquals("https://example.com/r", macOnly.page)
    }
}
