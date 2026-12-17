package app.v2open.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class StoppedRuntimeTest {
    @Test
    fun aStopClearsConnectedAndSpeedsAtOnce() {
        val running = JSONObject().put("connected", true).put("phase", "connected").put("download_speed", 900).put("upload_speed", 40)
        val shown = stoppedRuntime(running)
        assertFalse(shown.optBoolean("connected"))
        assertEquals("idle", shown.optString("phase"))
        assertEquals(0L, shown.optLong("download_speed"))
        assertEquals(0L, shown.optLong("upload_speed"))
        assertEquals("the poll's copy is not changed", true, running.optBoolean("connected"))
    }

    @Test
    fun anErrorPhaseStays() {
        val failed = JSONObject().put("connected", true).put("phase", "error").put("error", "boom")
        val shown = stoppedRuntime(failed)
        assertEquals("error", shown.optString("phase"))
        assertEquals("boom", shown.optString("error"))
    }
}
