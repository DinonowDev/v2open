package app.v2open.core

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream

/** Shared files are read with a cap: a provider that streams gigabytes must not crash the app. */
class LimitsTest {
    @Test fun readsSmallStreamsWhole() {
        val bytes = ByteArray(1000) { it.toByte() }
        assertArrayEquals(bytes, ByteArrayInputStream(bytes).readCapped(1000))
    }

    @Test fun refusesStreamsOverTheCap() {
        assertNull(ByteArrayInputStream(ByteArray(1001)).readCapped(1000))
    }

    @Test fun copyStopsAtTheCap() {
        val out = ByteArrayOutputStream()
        assertFalse(ByteArrayInputStream(ByteArray(200_000)).copyCapped(out, 100_000))
        assertTrue(out.size() <= 100_000)
        val ok = ByteArrayOutputStream()
        assertTrue(ByteArrayInputStream(ByteArray(5)).copyCapped(ok, 5))
        assertEquals(5, ok.size())
    }

    @Test fun importCapIsTwentyMegabytes() {
        assertEquals(20L * 1024 * 1024, Limits.IMPORT_BYTES)
    }
}

/** The link-import prompt shows the first link, shortened, and how many lines follow. */
class LinkPreviewTest {
    @Test fun shortLinkShownWhole() {
        assertEquals("vless://a@example.com:443", linkPreview("  vless://a@example.com:443  \n"))
    }

    @Test fun longLinkShortenedAndCounted() {
        val long = "vless://" + "x".repeat(200)
        val shown = linkPreview("$long\n\ntrojan://b@example.com:443\n", max = 20)
        assertEquals("vless://xxxxxxxxxxx… (+1)", shown)
    }
}
