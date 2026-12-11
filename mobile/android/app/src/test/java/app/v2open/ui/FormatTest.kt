package app.v2open.ui

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.Locale

class FormatTest {
    private val saved = Locale.getDefault()

    @After fun restore() = Locale.setDefault(saved)

    @Test fun speedsUseTheMacsDecimalUnits() {
        assertEquals("—", formatBps(0))
        assertEquals("536 B/s", formatBps(536))
        assertEquals("2 KB/s", formatBps(1_536))
        assertEquals("1.5 MB/s", formatBps(1_500_000))
    }

    @Test fun numbersStayAsciiWhateverThePhoneLocale() {
        for (tag in listOf("fa-IR", "ar-EG", "ru-RU", "tr-TR")) {
            Locale.setDefault(Locale.forLanguageTag(tag))
            assertEquals("1.5 MB/s", formatBps(1_500_000))
            assertEquals("1.5 KB", formatBytes(1_536))
            assertEquals("01:02:03", formatElapsed(3_723))
        }
    }
}
