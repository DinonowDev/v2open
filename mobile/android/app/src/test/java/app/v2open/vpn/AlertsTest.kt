package app.v2open.vpn

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class AlertsTest {
    private val now = 1_800_000_000L

    private fun group(vararg pairs: Pair<String, Any>) = JSONObject().put("id", "g").put("name", "Sub").put("url", "https://example.com/sub").apply {
        for ((k, v) in pairs) put(k, v)
    }

    @Test fun expiredExpiringAndQuota() {
        assertEquals(listOf("exp:g"), Alerts.subscriptionAlerts(JSONArray().put(group("expire" to now - 1)), now).map { it.key })
        val soon = Alerts.subscriptionAlerts(JSONArray().put(group("expire" to now + 2 * 86_400 + 5)), now).single()
        assertEquals("soon:g:2", soon.key)
        assertEquals(2L, soon.days)
        assertEquals(emptyList<String>(), Alerts.subscriptionAlerts(JSONArray().put(group("expire" to now + 10 * 86_400)), now).map { it.key })
        val quota = Alerts.subscriptionAlerts(JSONArray().put(group("total" to 100L, "upload" to 20L, "download" to 75L)), now).single()
        assertEquals("quota:g:9", quota.key)
        assertEquals(95L, quota.percent)
    }

    @Test fun groupsWithoutUrlAreSkipped() {
        val local = group("expire" to now - 1).put("url", "")
        assertEquals(0, Alerts.subscriptionAlerts(JSONArray().put(local), now).size)
    }
}
