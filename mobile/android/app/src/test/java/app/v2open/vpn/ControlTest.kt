package app.v2open.vpn

import app.v2open.vpn.Control.Command
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ControlTest {
    @Test
    fun connectOnlyWhenStopped() {
        assertEquals(Command.Connect, Control.command(Control.ACTION_CONNECT, running = false))
        assertNull(Control.command(Control.ACTION_CONNECT, running = true))
    }

    @Test
    fun disconnectOnlyWhenRunning() {
        assertEquals(Command.Disconnect, Control.command(Control.ACTION_DISCONNECT, running = true))
        assertNull(Control.command(Control.ACTION_DISCONNECT, running = false))
    }

    @Test
    fun toggleFlips() {
        assertEquals(Command.Connect, Control.command(Control.ACTION_TOGGLE, running = false))
        assertEquals(Command.Disconnect, Control.command(Control.ACTION_TOGGLE, running = true))
    }

    @Test
    fun unknownActionsDoNothing() {
        assertNull(Control.command(null, running = false))
        assertNull(Control.command("android.intent.action.MAIN", running = true))
        assertNull(Control.command("app.v2open.CONNECT", running = false)) // the app's internal widget action
    }

    @Test
    fun publicActionNamesAreStable() {
        // Automation apps store these strings; renaming them breaks users' tasks.
        assertEquals("app.v2open.action.CONNECT", Control.ACTION_CONNECT)
        assertEquals("app.v2open.action.DISCONNECT", Control.ACTION_DISCONNECT)
        assertEquals("app.v2open.action.TOGGLE", Control.ACTION_TOGGLE)
        assertEquals("smart", Control.EXTRA_SMART)
        assertEquals("allow_automation", Control.SETTING)
    }

    @Test
    fun shortcutPagesAreKnownPages() {
        assertTrue("speedtest" in Control.pages)
        assertTrue("configs" in Control.pages)
        assertFalse("editor" in Control.pages)
    }
}
