package app.v2open.core

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LiveRoutingTest {
    @Test fun appTunnelKeysRestartTheTunnel() {
        for (key in listOf("per_app_mode", "per_app_packages", "per_app_domains")) assertTrue(key, LiveRouting.applies(key))
    }

    @Test fun otherSettingsDoNot() {
        // The Mac's process-name lists are not used on Android; unrelated settings never restart.
        for (key in listOf("per_app_text", "per_app_list", "theme", "language", "smart_connect", "")) assertFalse(key, LiveRouting.applies(key))
    }
}
