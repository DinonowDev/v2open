import Foundation

/// When opening the app pings every config (same rule as Android's `autoPingDueOnOpen`).
enum AutoPing {
    /// Opening the app pings again unless the last round was this recent (a quick app switch).
    static let openGap: TimeInterval = 30
    /// The quiet round repeats this often while the app runs.
    static let interval: TimeInterval = 60

    static func dueOnOpen(lastRound: Date?, now: Date) -> Bool {
        guard let lastRound else { return true }
        return now.timeIntervalSince(lastRound) >= openGap
    }
}
