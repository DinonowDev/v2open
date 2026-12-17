package app.v2open.core

import org.junit.Assert.assertEquals
import org.junit.Test

class ProtectTest {
    @Test
    fun noVpnMeansNothingToProtect() = assertEquals(0, protectResult(null, 42))

    @Test
    fun protectedOrFailed() {
        assertEquals(1, protectResult({ true }, 42))
        assertEquals(2, protectResult({ false }, 42))
        assertEquals(2, protectResult({ error("closed") }, 42))
    }

    @Test
    fun negativeFdOnlyAsksWhetherAVpnIsUp() {
        var called = false
        assertEquals(1, protectResult({ called = true; false }, -1))
        assertEquals(false, called)
    }
}
