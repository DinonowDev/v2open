package app.v2open.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import app.v2open.vpn.UpdateCheck
import java.io.File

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

    @Test fun readsTheApkChecksumFromGithubDigest() {
        val hex = "a".repeat(64)
        assertEquals(hex, AppUpdate.digestSha256("sha256:$hex"))
        assertEquals(hex, AppUpdate.digestSha256("SHA256:${hex.uppercase()}"))
        assertNull(AppUpdate.digestSha256(null))
        assertNull(AppUpdate.digestSha256(""))
        assertNull(AppUpdate.digestSha256("sha1:abc"))
        assertNull(AppUpdate.digestSha256("sha256:zz"))

        val json = JSONObject(
            """{"tag_name":"v1.6.0","html_url":"https://example.com/r","assets":[
               {"name":"V2Open-1.6.0-build20-android-universal.apk","browser_download_url":"https://example.com/u.apk","digest":"sha256:$hex"}]}""",
        )
        val release = AppUpdate.release(json)
        assertEquals("https://example.com/u.apk", release.apk)
        assertEquals(hex, release.sha256)
        assertNull(AppUpdate.release(JSONObject("""{"tag_name":"1.6.0","assets":[{"name":"V2Open-android.apk","browser_download_url":"https://example.com/a.apk"}]}""")).sha256)
    }

    @Test fun hashesTheDownloadedFile() {
        val file = File.createTempFile("v2open-update", ".apk")
        try {
            file.writeText("abc")
            assertEquals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", AppUpdate.sha256(file))
        } finally {
            file.delete()
        }
    }

    @Test fun notifiesOncePerVersionAndNotAfterDismiss() {
        assertTrue(UpdateCheck.shouldNotify("1.6.0 (20)", null, null))
        assertFalse(UpdateCheck.shouldNotify("1.6.0 (20)", "1.6.0 (20)", null))
        assertFalse(UpdateCheck.shouldNotify("1.6.0 (20)", null, "1.6.0 (20)"))
        assertTrue(UpdateCheck.shouldNotify("1.6.1 (21)", "1.6.0 (20)", "1.6.0 (20)"))
        assertFalse(UpdateCheck.shouldNotify("", null, null))
    }
}
