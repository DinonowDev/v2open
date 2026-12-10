import AppKit
import SwiftUI

/// Automated UI check (`scripts/test-ui.sh`). When `V2OPEN_UI_SNAPSHOT=<dir>` is set the app
/// boots on a throw-away library (`V2OPEN_DATA_DIR`), walks every main page in English (LTR),
/// Persian (RTL) and the light theme, captures the real window for each, writes PNGs plus
/// `report.json` to `<dir>` and exits with 1 if any page rendered blank or at the wrong size.
/// Nothing outside the temp folder is touched: no launch agents, no system proxy, no UI lock.
enum UISnapshot {
    static let outputDir: URL? = ProcessInfo.processInfo.environment["V2OPEN_UI_SNAPSHOT"].map { URL(fileURLWithPath: $0, isDirectory: true) }
    static var active: Bool { outputDir != nil }

    /// Library folder for this run; `nil` means the normal Application Support folder.
    static var dataDir: URL? {
        guard active else { return nil }
        if let dir = ProcessInfo.processInfo.environment["V2OPEN_DATA_DIR"], !dir.isEmpty {
            return URL(fileURLWithPath: dir, isDirectory: true)
        }
        return FileManager.default.temporaryDirectory.appendingPathComponent("v2open-ui-\(ProcessInfo.processInfo.processIdentifier)", isDirectory: true)
    }

    static let tabs = ["home", "configs", "speedtest", "settings"]
    /// `V2OPEN_UI_PAGES=about,logs` limits the stacked pages (for debugging one screen).
    static var stacked: [String] {
        if let list = ProcessInfo.processInfo.environment["V2OPEN_UI_PAGES"], !list.isEmpty {
            return list.split(separator: ",").map { String($0).trimmingCharacters(in: .whitespaces) }
        }
        return allStacked
    }

    static let allStacked = [
        "routing", "geo_assets", "dns", "dns_items", "xray_advanced", "warp", "network_settings",
        "speed_settings", "on_demand", "backup_settings", "logs", "advanced", "diagnostics",
        "about", "more", "apps", "terms", "privacy",
    ]

    static let sampleLinks = """
    vless://11111111-2222-3333-4444-555555555555@example.com:443?security=tls&sni=example.com&type=ws&path=%2F#Sample VLESS
    trojan://password@example.com:443?security=tls&sni=example.com#Sample Trojan
    """

    struct Shot: Codable {
        var page: String
        var language: String
        var theme: String
        var file: String
        var width: Int
        var height: Int
        var colors: Int
        var rtl: Bool
        var ok: Bool
        var reason: String
    }

    @MainActor
    static func run(_ model: Model) async {
        guard let out = outputDir else { return }
        try? FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        _ = model.call("import", ["text": sampleLinks])
        model.refresh()
        // Keep rendering live while the window may be behind others (App Nap / occlusion).
        let activity = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .latencyCritical], reason: "UI snapshot")
        defer { ProcessInfo.processInfo.endActivity(activity) }
        NSApp.activate(ignoringOtherApps: true)
        var shots: [Shot] = []
        var previous: [UInt32]?
        let passes: [(String, String, [String])] = [
            ("en", "dark", tabs + stacked),
            ("fa", "dark", tabs + stacked),
            ("en", "light", tabs),
        ]
        for (language, theme, pages) in passes {
            _ = model.call("set", ["key": "language", "value": language])
            _ = model.call("set", ["key": "theme", "value": theme])
            model.refresh()
            for page in pages {
                if tabs.contains(page) {
                    model.go(page)
                } else {
                    model.go("settings")
                    model.push(page)
                }
                try? await Task.sleep(nanoseconds: 700_000_000)
                var shot = capture(Shot(page: page, language: language, theme: theme, file: "", width: 0, height: 0, colors: 0, rtl: model.rtl, ok: false, reason: ""), into: out)
                if shot.ok, let fingerprint = lastFingerprint, fingerprint == previous {
                    (shot.ok, shot.reason) = (false, "screen did not change from the previous page (stale)")
                }
                previous = lastFingerprint
                shots.append(shot)
            }
        }
        let failed = shots.filter { !$0.ok }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? encoder.encode(shots) {
            try? data.write(to: out.appendingPathComponent("report.json"))
        }
        for shot in failed {
            fputs("ui-snapshot: FAIL \(shot.language)/\(shot.theme)/\(shot.page): \(shot.reason)\n", stderr)
        }
        print("ui-snapshot: \(shots.count - failed.count)/\(shots.count) pages ok")
        exit(failed.isEmpty ? 0 : 1)
    }

    /// Colour grid of the last capture, to spot a page that did not change.
    @MainActor static var lastFingerprint: [UInt32]?

    @MainActor
    static func mainWindow() -> NSWindow? {
        NSApp.windows.filter { $0.isVisible && $0.contentView != nil }.max { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }
    }

    @MainActor
    private static func capture(_ base: Shot, into dir: URL) -> Shot {
        var shot = base
        let name = "\(shot.language)-\(shot.theme)-\(shot.page).png"
        shot.file = name
        shot.reason = "no window"
        lastFingerprint = nil
        guard let window = mainWindow(), let view = window.contentView else { return shot }
        window.orderFrontRegardless()
        view.layoutSubtreeIfNeeded()
        view.displayIfNeeded()
        // What the window server shows (own window: no screen-recording permission needed).
        // `cacheDisplay` is not used: it also draws SwiftUI tabs that are only hidden by opacity.
        guard let image = CGWindowListCreateImage(.null, .optionIncludingWindow, CGWindowID(window.windowNumber), [.boundsIgnoreFraming, .bestResolution]) else {
            shot.reason = "window capture failed"
            return shot
        }
        let rep = NSBitmapImageRep(cgImage: image)
        rep.size = window.frame.size
        shot.width = Int(window.frame.width)
        shot.height = Int(window.frame.height)
        lastFingerprint = UISnapshotCheck.fingerprint(rep)
        shot.colors = UISnapshotCheck.distinctColors(rep)
        if let png = rep.representation(using: .png, properties: [:]) {
            try? png.write(to: dir.appendingPathComponent(name))
        }
        (shot.ok, shot.reason) = UISnapshotCheck.verdict(width: shot.width, height: shot.height, colors: shot.colors, expected: CGSize(width: AppFrame.width, height: AppFrame.height))
        if shot.ok, shot.language == "fa", !shot.rtl {
            (shot.ok, shot.reason) = (false, "Persian did not switch to right-to-left")
        }
        return shot
    }
}
