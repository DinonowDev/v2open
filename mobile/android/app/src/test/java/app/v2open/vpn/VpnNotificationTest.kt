package app.v2open.vpn

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class VpnNotificationTest {
    private val text: (String, Map<String, String>) -> String = { key, args ->
        when (key) {
            "menuConnectedTo" -> "Connected to ${args["name"]}"
            "connected" -> "Connected"
            "connecting" -> "Connecting"
            else -> key
        }
    }

    @Test
    fun connectedOnlyOnceStarted() {
        assertEquals("Connecting · Berlin", notificationText(false, "Berlin", text))
        assertEquals("Connected to Berlin", notificationText(true, "Berlin", text))
    }

    @Test
    fun withoutTitle() {
        assertEquals("Connecting", notificationText(false, "", text))
        assertEquals("Connected", notificationText(true, "", text))
    }

    @Test
    fun selectSwitchesOnlyARunningSingleConfigTunnel() {
        assertTrue(switchOnSelect(running = true, smart = false, current = "a", picked = "b"))
        assertFalse(switchOnSelect(running = false, smart = false, current = "a", picked = "b"), "not connected")
        assertFalse(switchOnSelect(running = true, smart = true, current = "a", picked = "b"), "smart connect")
        assertFalse(switchOnSelect(running = true, smart = false, current = "a", picked = "a"), "same config")
        assertFalse(switchOnSelect(running = true, smart = false, current = "a", picked = ""), "nothing picked")
    }

    private fun assertFalse(value: Boolean, message: String) = org.junit.Assert.assertFalse(message, value)
}
