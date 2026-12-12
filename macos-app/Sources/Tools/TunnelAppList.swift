import Foundation

enum TunnelAppList {
    static var hostIDE: [String] {
        let name = ProcessInfo.processInfo.processName
        return [
            name,
            "\(name) Helper",
            "\(name) Helper (Plugin)",
            "\(name) Helper (Renderer)",
            "\(name) Helper (GPU)"
        ]
    }

    static func parse(_ text: String) -> [String] {
        var seen = Set<String>()
        var names: [String] = []
        for raw in text.split(whereSeparator: \.isNewline) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            guard !line.isEmpty, seen.insert(line.lowercased()).inserted else { continue }
            names.append(line)
        }
        return names
    }

    static func serialize(_ names: [String]) -> String {
        parse(names.joined(separator: "\n")).joined(separator: "\n")
    }

    static func canonicalize(_ names: [String], resolve: (String) -> String? = { _ in nil }) -> [String] {
        var seen = Set<String>()
        var result: [String] = []
        for raw in names {
            let name = resolve(raw) ?? raw
            if seen.insert(name.lowercased()).inserted {
                result.append(name)
            }
        }
        return result
    }

    static func addingHostIDE(to text: String) -> String {
        serialize(parse(text) + hostIDE)
    }
}

/// One domain "child" under an app in the per-app list (`per_app_domains` in settings).
/// `match`: suffix (domain and its subdomains), domain (exact host) or keyword. `action`: proxy or direct.
struct AppDomainRule: Equatable, Identifiable {
    var value: String
    var match: String = "suffix"
    var action: String = "proxy"

    var id: String { "\(match):\(value)" }

    init(value: String, match: String = "suffix", action: String = "proxy") {
        self.value = value
        self.match = match
        self.action = action
    }

    init?(json: [String: Any]) {
        let value = TunnelAppList.normalizeDomain(json["value"] as? String ?? "")
        guard !value.isEmpty else { return nil }
        self.value = value
        let match = json["match"] as? String ?? "suffix"
        self.match = ["suffix", "domain", "keyword"].contains(match) ? match : "suffix"
        self.action = (json["action"] as? String) == "direct" ? "direct" : "proxy"
    }

    var json: [String: Any] { ["value": value, "match": match, "action": action] }
}

extension TunnelAppList {
    static let browserBundleIDs: Set<String> = [
        "com.apple.safari", "com.apple.safaritechnologypreview",
        "com.google.chrome", "com.google.chrome.beta", "com.google.chrome.dev", "com.google.chrome.canary",
        "org.chromium.chromium", "org.mozilla.firefox", "org.mozilla.firefoxdeveloperedition", "org.mozilla.nightly",
        "com.microsoft.edgemac", "com.microsoft.edgemac.beta", "com.microsoft.edgemac.dev", "com.microsoft.edgemac.canary",
        "com.brave.browser", "com.brave.browser.beta", "com.brave.browser.nightly",
        "company.thebrowser.browser", "company.thebrowser.dia", "com.operasoftware.opera", "com.operasoftware.operagx",
        "com.vivaldi.vivaldi", "ru.yandex.desktop.yandex-browser", "com.kagi.kagimacos", "app.zen-browser.zen",
        "com.duckduckgo.macos.browser", "org.torproject.torbrowser", "net.waterfox.waterfox", "io.floorp.floorp"
    ]

    /// Executable names, for entries that were typed in or whose app is not installed any more.
    static let browserProcessNames: Set<String> = [
        "safari", "safari technology preview", "google chrome", "google chrome beta", "google chrome dev",
        "google chrome canary", "chromium", "firefox", "microsoft edge", "microsoft edge beta", "microsoft edge dev",
        "brave browser", "arc", "dia", "opera", "opera gx", "vivaldi", "yandex", "orion", "zen", "duckduckgo",
        "tor browser", "waterfox", "floorp"
    ]

    static func isBrowser(processName: String, bundleID: String? = nil) -> Bool {
        if let bundleID, browserBundleIDs.contains(bundleID.lowercased()) { return true }
        return browserProcessNames.contains(processName.trimmingCharacters(in: .whitespaces).lowercased())
    }

    /// Same rules as the core's `normalize_domain`: keep only the host of what was typed or pasted.
    static func normalizeDomain(_ raw: String) -> String {
        var text = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if let range = text.range(of: "://") { text = String(text[range.upperBound...]) }
        if let end = text.firstIndex(where: { "/?#".contains($0) }) { text = String(text[..<end]) }
        if let at = text.lastIndex(of: "@") { text = String(text[text.index(after: at)...]) }
        if let colon = text.lastIndex(of: ":") {
            let port = text[text.index(after: colon)...]
            if port.allSatisfy(\.isNumber), !text[..<colon].contains(":") { text = String(text[..<colon]) }
        }
        while text.hasPrefix("*.") { text.removeFirst(2) }
        while text.hasPrefix(".") { text.removeFirst() }
        while text.hasSuffix(".") { text.removeLast() }
        return text
    }

    /// The domain children stored for one app (keys are process names, matched without case).
    static func domainRules(in setting: Any?, for name: String) -> [AppDomainRule] {
        guard let map = setting as? [String: Any] else { return [] }
        let entry = map[name] ?? map.first { $0.key.caseInsensitiveCompare(name) == .orderedSame }?.value
        return (entry as? [[String: Any]] ?? []).compactMap(AppDomainRule.init(json:))
    }

    /// Returns the whole `per_app_domains` value with one app's children replaced (or removed when empty).
    static func settingDomains(_ setting: Any?, name: String, rules: [AppDomainRule]) -> [String: Any] {
        var map = setting as? [String: Any] ?? [:]
        for key in map.keys where key.caseInsensitiveCompare(name) == .orderedSame { map.removeValue(forKey: key) }
        var seen = Set<String>()
        let unique = rules.filter { !$0.value.isEmpty && seen.insert($0.id).inserted }
        if !unique.isEmpty { map[name] = unique.map(\.json) }
        return map
    }

    /// A new child takes the opposite of what the app-wide mode does to the browser.
    static func defaultDomainAction(mode: String) -> String {
        mode == "include" ? "direct" : "proxy"
    }

    /// Per-app rules match the process that owns each connection. The Packet Tunnel extension
    /// only sees its own process, so a connect with per-app rules must use the sing-box tunnel instead.
    static func needsProcessRouting(mode: String, text: String) -> Bool {
        (mode == "include" || mode == "exclude") && !parse(text).isEmpty
    }

    /// App tunnel settings that only change the running sing-box config. Edited while connected,
    /// the app applies them at once (`reload_routing`) instead of waiting for the next connect.
    static let liveRoutingKeys: Set<String> = ["per_app_mode", "per_app_text", "per_app_list", "per_app_domains", "per_app_paths"]

    static func appliesLive(_ key: String) -> Bool {
        liveRoutingKeys.contains(key)
    }

    /// `per_app_paths`: process name → app bundle path, so the core can match helper processes inside the bundle.
    static func bundlePaths(for names: [String], resolve: (String) -> String?) -> [String: String] {
        var out: [String: String] = [:]
        for name in names {
            if let path = resolve(name), path.hasPrefix("/") { out[name] = path }
        }
        return out
    }
}
