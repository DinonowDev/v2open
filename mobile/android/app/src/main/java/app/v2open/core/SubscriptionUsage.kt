package app.v2open.core

import app.v2open.ui.formatBytes
import org.json.JSONObject

/**
 * Port of the Mac's `SubscriptionUsage`: traffic and time left, read from the `usage` object the
 * core adds to each group in `state` (built from the panel's `subscription-userinfo` header).
 */
data class SubscriptionUsage(
    val used: Long,
    val total: Long,
    val remaining: Long,
    val unlimited: Boolean,
    val exhausted: Boolean,
    val noExpiry: Boolean,
    val expired: Boolean,
    val secondsLeft: Long,
    val daysLeft: Long,
    val expire: Long,
) {
    enum class Level { Ok, Warn, Critical }

    /** Share of the data plan still left, 0…1 (1 for unlimited plans). */
    val remainingRatio: Double
        get() = when {
            unlimited -> 1.0
            total == 0L || exhausted -> 0.0
            else -> (remaining.toDouble() / total.toDouble()).coerceIn(0.0, 1.0)
        }

    /** Whole percent left, for the ring label. */
    val remainingPercent: Int get() = Math.floor(remainingRatio * 100).toInt()

    val dataLevel: Level
        get() = when {
            unlimited -> Level.Ok
            exhausted || remainingRatio < 0.1 -> Level.Critical
            remainingRatio < 0.25 -> Level.Warn
            else -> Level.Ok
        }

    val timeLevel: Level
        get() = when {
            noExpiry -> Level.Ok
            expired || daysLeft < 3 -> Level.Critical
            daysLeft < 7 -> Level.Warn
            else -> Level.Ok
        }

    /** Worst of data and time, for the card tint. */
    val level: Level
        get() = when {
            dataLevel == Level.Critical || timeLevel == Level.Critical -> Level.Critical
            dataLevel == Level.Warn || timeLevel == Level.Warn -> Level.Warn
            else -> Level.Ok
        }

    /** The time ring empties over the last 30 days; plans without expiry stay full. */
    val timeRatio: Double
        get() = when {
            noExpiry -> 1.0
            expired -> 0.0
            else -> (secondsLeft.toDouble() / (30 * 86_400)).coerceAtMost(1.0)
        }

    /** "143.6 GB left", "Unlimited" or "Data used up". */
    fun dataHeadline(t: (String) -> String): String = when {
        unlimited -> t("usageUnlimited")
        exhausted -> t("usageExhausted")
        else -> "${formatBytes(remaining)} ${t("usageLeft")}"
    }

    /** "6.3 GB / 150 GB used", or "6.3 GB used" for unlimited plans. */
    fun dataDetail(t: (String) -> String): String =
        if (unlimited) "${formatBytes(used)} ${t("usageUsed")}"
        else "${formatBytes(used)} / ${formatBytes(total)} ${t("usageUsed")}"

    /** "94 days left", "Expires today", "Expired" or "No expiry". */
    fun timeHeadline(t: (String) -> String): String = when {
        noExpiry -> t("usageNoExpiry")
        expired -> t("expired")
        daysLeft == 0L -> t("expiresToday")
        else -> "$daysLeft ${t("daysLeft")}"
    }

    /** Number inside the time ring: days left, "∞" with no expiry, "0" when expired. */
    val timeBadge: String
        get() = when {
            noExpiry -> "∞"
            expired -> "0"
            daysLeft == 0L -> "<1"
            else -> "$daysLeft"
        }

    companion object {
        /** `null` when the group has no usage info (local groups, panels without the header). */
        fun from(group: JSONObject): SubscriptionUsage? {
            val u = group.optJSONObject("usage") ?: return null
            if (!u.optBoolean("has_info")) return null
            val total = maxOf(0L, u.optLong("total"))
            return SubscriptionUsage(
                used = maxOf(0L, u.optLong("used")),
                total = total,
                remaining = maxOf(0L, u.optLong("remaining")),
                unlimited = if (u.has("unlimited")) u.optBoolean("unlimited") else total == 0L,
                exhausted = u.optBoolean("exhausted"),
                noExpiry = u.optBoolean("no_expiry", true),
                expired = u.optBoolean("expired"),
                secondsLeft = maxOf(0L, u.optLong("seconds_left")),
                daysLeft = maxOf(0L, u.optLong("days_left")),
                expire = maxOf(0L, u.optLong("expire")),
            )
        }
    }
}
