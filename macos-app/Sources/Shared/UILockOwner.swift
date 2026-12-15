import Foundation

/// Who owns `ui.lock` (a pid on one line). The data folder can be shared by two V2Open copies
/// (the installed app and a dev build); one must not delete the lock the other holds.
enum UILockOwner {
    static func pid(in text: String?) -> Int32? {
        guard let text else { return nil }
        return Int32(text.trimmingCharacters(in: .whitespacesAndNewlines))
    }

    /// Whether the process `me` may delete the lock: it is ours, or holds no readable pid.
    static func mayRelease(text: String?, me: Int32) -> Bool {
        guard let owner = pid(in: text) else { return true }
        return owner == me
    }
}
