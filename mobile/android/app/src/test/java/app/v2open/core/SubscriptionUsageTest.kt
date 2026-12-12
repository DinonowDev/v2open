package app.v2open.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Same cases as the Mac's `SubscriptionUsage` checks in `SwiftTests.swift`. */
class SubscriptionUsageTest {
    private val t: (String) -> String = { it }
    private val gb = 1L shl 30

    private fun group(usage: String?) = JSONObject(if (usage == null) "{}" else """{"usage":$usage}""")

    @Test fun noUsageInfoHidesTheCard() {
        assertNull(SubscriptionUsage.from(group(null)))
        assertNull(SubscriptionUsage.from(group("""{"has_info":false,"total":10}""")))
    }

    @Test fun planWithDataAndExpiry() {
        val u = SubscriptionUsage.from(group(
            """{"has_info":true,"used":${5 * gb},"total":${20 * gb},"remaining":${15 * gb},"unlimited":false,
               "exhausted":false,"no_expiry":false,"expired":false,"seconds_left":${10 * 86_400},"days_left":10,"expire":1900000000}""",
        ))!!
        assertEquals(0.75, u.remainingRatio, 1e-9)
        assertEquals(75, u.remainingPercent)
        assertEquals("15.0 GB usageLeft", u.dataHeadline(t))
        assertEquals("5.0 GB / 20.0 GB usageUsed", u.dataDetail(t))
        assertEquals("10 daysLeft", u.timeHeadline(t))
        assertEquals("10", u.timeBadge)
        assertEquals(SubscriptionUsage.Level.Ok, u.level)
        assertEquals(10.0 / 30.0, u.timeRatio, 1e-9)
    }

    @Test fun levelsFollowDataAndTime() {
        fun u(remaining: Long, days: Long) = SubscriptionUsage(
            used = 100 - remaining, total = 100, remaining = remaining, unlimited = false, exhausted = remaining == 0L,
            noExpiry = false, expired = false, secondsLeft = days * 86_400, daysLeft = days, expire = 1,
        )
        assertEquals(SubscriptionUsage.Level.Warn, u(20, 30).dataLevel)
        assertEquals(SubscriptionUsage.Level.Critical, u(5, 30).dataLevel)
        assertEquals(SubscriptionUsage.Level.Warn, u(80, 5).timeLevel)
        assertEquals(SubscriptionUsage.Level.Critical, u(80, 2).timeLevel)
        assertEquals(SubscriptionUsage.Level.Critical, u(5, 5).level)
        assertEquals("usageExhausted", u(0, 30).dataHeadline(t))
        assertEquals(0.0, u(0, 30).remainingRatio, 0.0)
        assertEquals("expiresToday", u(50, 0).timeHeadline(t))
        assertEquals("<1", u(50, 0).timeBadge)
    }

    @Test fun unlimitedAndNoExpiry() {
        val u = SubscriptionUsage.from(group("""{"has_info":true,"used":${gb},"total":0,"remaining":0}"""))!!
        assertEquals(true, u.unlimited)
        assertEquals(true, u.noExpiry)
        assertEquals(1.0, u.remainingRatio, 0.0)
        assertEquals("usageUnlimited", u.dataHeadline(t))
        assertEquals("1.0 GB usageUsed", u.dataDetail(t))
        assertEquals("usageNoExpiry", u.timeHeadline(t))
        assertEquals("∞", u.timeBadge)
        assertEquals(1.0, u.timeRatio, 0.0)
        assertEquals(SubscriptionUsage.Level.Ok, u.level)
    }

    @Test fun expiredPlan() {
        val u = SubscriptionUsage.from(group("""{"has_info":true,"total":100,"remaining":50,"used":50,"no_expiry":false,"expired":true,"days_left":-3,"seconds_left":-100}"""))!!
        assertEquals(0L, u.daysLeft)
        assertEquals("expired", u.timeHeadline(t))
        assertEquals("0", u.timeBadge)
        assertEquals(0.0, u.timeRatio, 0.0)
        assertEquals(SubscriptionUsage.Level.Critical, u.timeLevel)
    }
}
