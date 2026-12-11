package app.v2open.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Calendar
import java.util.Locale
import java.util.TimeZone

class CloudFolderTest {
    @Test
    fun onlyV2OpenBackupsAreListed() {
        assertTrue(CloudFolder.isBackupName("V2Open-latest.json"))
        assertTrue(CloudFolder.isBackupName("V2Open-backup-20261211-193912.json"))
        assertFalse(CloudFolder.isBackupName("V2Open-backup-1.txt"))
        assertFalse(CloudFolder.isBackupName("notes.json"))
        assertFalse(CloudFolder.isBackupName("V2Open.v2box"))
    }

    @Test
    fun datedNamesUseAsciiDigitsInEveryLocale() {
        val before = Locale.getDefault()
        try {
            Locale.setDefault(Locale.forLanguageTag("fa-IR"))
            val time = Calendar.getInstance(TimeZone.getDefault()).apply { set(2026, Calendar.DECEMBER, 11, 19, 5, 7) }.time
            val name = CloudFolder.datedName(time)
            assertEquals("V2Open-backup-20261211-190507.json", name)
            assertTrue(CloudFolder.isBackupName(name))
        } finally {
            Locale.setDefault(before)
        }
    }

    @Test
    fun autoSyncFileFirstThenNewest() {
        data class F(val name: String, val latest: Boolean, val modified: Long)
        val files = listOf(F("old", false, 1), F("latest", true, 2), F("new", false, 5))
        assertEquals(listOf("latest", "new", "old"), CloudFolder.newestFirst(files, { it.latest }, { it.modified }).map { it.name })
    }
}
