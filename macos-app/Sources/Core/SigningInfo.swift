import Foundation

struct SigningInfo: Equatable {
    var kind: String
    var authority: String
    var teamID: String
    var spctlAccepted: Bool
    var staplerValid: Bool

    /// Shown until the real check finishes.
    static let pending = SigningInfo(kind: "checking", authority: "…", teamID: "…", spctlAccepted: false, staplerValid: false)

    /// The app's signing state, computed once per launch off the main thread. The check runs
    /// codesign, spctl and `stapler` (which may ask Apple's servers), so it can take seconds.
    static func cached() async -> SigningInfo {
        await SigningInfoCache.shared.value()
    }

    static func current(appURL: URL = Bundle.main.bundleURL) -> SigningInfo {
        let path = appURL.path
        let codesign = run("/usr/bin/codesign", ["-dv", "--verbose=4", path]) ?? ""
        var authority = ""
        var team = ""
        for line in codesign.split(separator: "\n") {
            let text = String(line)
            if text.hasPrefix("Authority=") {
                authority = String(text.dropFirst("Authority=".count))
            }
            if text.hasPrefix("TeamIdentifier=") {
                team = String(text.dropFirst("TeamIdentifier=".count))
            }
        }
        let spctl = run("/usr/sbin/spctl", ["--assess", "--type", "execute", path]) != nil
        let stapler = run("/usr/bin/xcrun", ["stapler", "validate", path]) != nil

        let kind: String
        if authority.contains("Developer ID Application"), stapler, spctl {
            kind = "notarized"
        } else if authority.contains("Developer ID Application") {
            kind = "developer-id"
        } else if authority == "-" || authority.isEmpty || team == "not set" {
            kind = "adhoc"
        } else if authority.contains("Apple Development") || authority.contains("Mac Developer") {
            kind = "development"
        } else {
            kind = "signed"
        }

        return SigningInfo(
            kind: kind,
            authority: authority.isEmpty ? "—" : authority,
            teamID: team.isEmpty ? "—" : team,
            spctlAccepted: spctl,
            staplerValid: stapler
        )
    }

    /// Runs a tool directly (no login shell) and returns stdout+stderr, or nil on failure.
    private static func run(_ tool: String, _ args: [String]) -> String? {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = args
        let pipe = Pipe()
        process.standardOutput = pipe
        process.standardError = pipe
        do {
            try process.run()
            // Read before waiting: a full pipe would otherwise block the tool forever.
            let data = pipe.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            guard process.terminationStatus == 0 else { return nil }
            return String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines)
        } catch {
            return nil
        }
    }
}

private actor SigningInfoCache {
    static let shared = SigningInfoCache()
    private var stored: SigningInfo?

    func value() -> SigningInfo {
        if let stored { return stored }
        let info = SigningInfo.current()
        stored = info
        return info
    }
}
