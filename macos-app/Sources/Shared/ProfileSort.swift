import Foundation

/// Orders profile rows by the `sort_by` setting. Shared by the Configs list and the menu bar
/// so every server list shows the same order.
enum ProfileSort {
    static let modes = ["default", "name", "ping", "download", "upload", "time"]

    /// Lowest ping first; failed (-1) and untested (0) rows go last, keeping their order.
    static func sorted(_ profiles: [[String: Any]], by mode: String) -> [[String: Any]] {
        let indexed = Array(profiles.enumerated())
        let ordered: [(offset: Int, element: [String: Any])]
        switch mode {
        case "name":
            ordered = indexed.sorted { a, b in
                let r = (a.element["remark"] as? String ?? "").localizedCompare(b.element["remark"] as? String ?? "")
                return r == .orderedSame ? a.offset < b.offset : r == .orderedAscending
            }
        case "ping":
            ordered = indexed.sorted { a, b in
                let av = pingKey(a.element), bv = pingKey(b.element)
                return av == bv ? a.offset < b.offset : av < bv
            }
        case "download":
            ordered = indexed.sorted { a, b in
                let av = jsonInt(a.element["download_bps"]), bv = jsonInt(b.element["download_bps"])
                return av == bv ? a.offset < b.offset : av > bv
            }
        case "upload":
            ordered = indexed.sorted { a, b in
                let av = jsonInt(a.element["upload_bps"]), bv = jsonInt(b.element["upload_bps"])
                return av == bv ? a.offset < b.offset : av > bv
            }
        case "time":
            ordered = indexed.sorted { a, b in
                let av = jsonInt(a.element["created_at"]), bv = jsonInt(b.element["created_at"])
                return av == bv ? a.offset < b.offset : av > bv
            }
        default:
            return profiles
        }
        return ordered.map(\.element)
    }

    private static func pingKey(_ profile: [String: Any]) -> Int {
        let ms = jsonInt(profile["ping"])
        return ms > 0 ? ms : Int.max
    }
}
