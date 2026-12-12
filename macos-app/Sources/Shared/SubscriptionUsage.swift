import Foundation

/// Subscription traffic and time left, read from the `usage` object the core adds to each
/// group in `state` (built from the panel's `subscription-userinfo` header).
struct SubscriptionUsage: Equatable {
    enum Level: Equatable { case ok, warn, critical }

    var used: UInt64
    var total: UInt64
    var remaining: UInt64
    var unlimited: Bool
    var exhausted: Bool
    var noExpiry: Bool
    var expired: Bool
    var secondsLeft: Int64
    var daysLeft: Int64
    var expire: UInt64

    /// `nil` when the group has no usage info (local groups, panels without the header).
    init?(group: [String: Any]) {
        guard let usage = group["usage"] as? [String: Any], usage["has_info"] as? Bool == true else { return nil }
        used = jsonUInt(usage["used"])
        total = jsonUInt(usage["total"])
        remaining = jsonUInt(usage["remaining"])
        unlimited = usage["unlimited"] as? Bool ?? (total == 0)
        exhausted = usage["exhausted"] as? Bool ?? false
        noExpiry = usage["no_expiry"] as? Bool ?? true
        expired = usage["expired"] as? Bool ?? false
        secondsLeft = Int64(max(0, jsonInt(usage["seconds_left"])))
        daysLeft = Int64(max(0, jsonInt(usage["days_left"])))
        expire = jsonUInt(usage["expire"])
    }

    /// Share of the data plan still left, 0…1 (1 for unlimited plans).
    var remainingRatio: Double {
        if unlimited { return 1 }
        if total == 0 || exhausted { return 0 }
        return min(1, max(0, Double(remaining) / Double(total)))
    }

    /// Whole percent left, for the ring label.
    var remainingPercent: Int { Int((remainingRatio * 100).rounded(.down)) }

    var dataLevel: Level {
        if unlimited { return .ok }
        if exhausted || remainingRatio < 0.1 { return .critical }
        if remainingRatio < 0.25 { return .warn }
        return .ok
    }

    var timeLevel: Level {
        if noExpiry { return .ok }
        if expired || daysLeft < 3 { return .critical }
        if daysLeft < 7 { return .warn }
        return .ok
    }

    /// Worst of data and time, for the card tint.
    var level: Level {
        if dataLevel == .critical || timeLevel == .critical { return .critical }
        if dataLevel == .warn || timeLevel == .warn { return .warn }
        return .ok
    }

    /// "143.6 GB left", "Unlimited" or "Data used up".
    func dataHeadline(_ t: (String) -> String) -> String {
        if unlimited { return t("usageUnlimited") }
        if exhausted { return t("usageExhausted") }
        return "\(formatBytes(remaining)) \(t("usageLeft"))"
    }

    /// "6.3 GB / 150 GB used", or "6.3 GB used" for unlimited plans.
    func dataDetail(_ t: (String) -> String) -> String {
        if unlimited { return "\(formatBytes(used)) \(t("usageUsed"))" }
        return "\(formatBytes(used)) / \(formatBytes(total)) \(t("usageUsed"))"
    }

    /// "94 days left", "Expires today", "Expired" or "No expiry".
    func timeHeadline(_ t: (String) -> String) -> String {
        if noExpiry { return t("usageNoExpiry") }
        if expired { return t("expired") }
        if daysLeft == 0 { return t("expiresToday") }
        return "\(daysLeft) \(t("daysLeft"))"
    }

    /// Number shown inside the time badge: days left, "∞" with no expiry, "0" when expired.
    var timeBadge: String {
        if noExpiry { return "∞" }
        if expired { return "0" }
        if daysLeft == 0 { return "<1" }
        return "\(daysLeft)"
    }
}
