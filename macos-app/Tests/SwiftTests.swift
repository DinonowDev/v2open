import AppKit
import Foundation

@main
enum SwiftTests {
    static func main() {
        var failed = 0
        failed += check("jsonInt nil", jsonInt(nil) == -1)
        failed += check("jsonInt int", jsonInt(8) == 8)
        failed += check("jsonInt nsnumber", jsonInt(NSNumber(value: 12)) == 12)
        failed += check("jsonUInt zero", jsonUInt(nil) == 0)
        let pingRows: [[String: Any]] = [
            ["id": "a", "ping": -1], ["id": "b", "ping": 120], ["id": "c", "ping": 0],
            ["id": "d", "ping": NSNumber(value: 40)], ["id": "e"], ["id": "f", "ping": 120],
        ]
        let byPing = ProfileSort.sorted(pingRows, by: "ping").compactMap { $0["id"] as? String }
        failed += check("profile sort ping fastest first, stable, failed last", byPing == ["d", "b", "f", "a", "c", "e"])
        failed += check("profile sort default keeps order", ProfileSort.sorted(pingRows, by: "default").compactMap { $0["id"] as? String } == ["a", "b", "c", "d", "e", "f"])
        let named: [[String: Any]] = [["id": "1", "remark": "b"], ["id": "2", "remark": "a"]]
        failed += check("profile sort name", ProfileSort.sorted(named, by: "name").compactMap { $0["id"] as? String } == ["2", "1"])
        failed += check("jsonUInt uint", jsonUInt(UInt64(9)) == 9)
        failed += check("link preview short", ImportURL.preview("  vless://a@example.com:443  \n") == "vless://a@example.com:443")
        failed += check("link preview long", ImportURL.preview("vless://" + String(repeating: "x", count: 200) + "\n\ntrojan://b@example.com:443\n", max: 20) == "vless://xxxxxxxxxxx… (+1)")
        let opened = Date(timeIntervalSince1970: 1_700_000_000)
        failed += check("auto ping on first open", AutoPing.dueOnOpen(lastRound: nil, now: opened))
        failed += check("auto ping skips a quick return", !AutoPing.dueOnOpen(lastRound: opened, now: opened.addingTimeInterval(5)))
        failed += check("auto ping on a later return", AutoPing.dueOnOpen(lastRound: opened, now: opened.addingTimeInterval(AutoPing.openGap)))
        failed += check("formatBytes zero", formatBytes(0) == "0 B")
        failed += check("formatBps idle", formatBps(0) == "—")
        failed += check("formatBps bytes", formatBps(42) == "42 B/s")
        failed += check("formatBps kb", formatBps(2_000) == "2 KB/s")
        failed += check("formatSpeedRate megabit", formatSpeedRate(1_000_000, megabit: true) == "8.00 Mbps")
        failed += check("formatSpeedRate mega", formatSpeedRate(1_000_000, megabit: false) == "1.00 MB/s")
        failed += check("locale en home", LocaleStore.string("home", language: "en") == "Home")
        failed += check("locale en app", LocaleStore.string("app", language: "en") == "V2OPEN")
        failed += check("locale unknown key falls back to key", LocaleStore.string("definitelyMissingKey", language: "en") == "definitelyMissingKey")
        failed += check("locale options count", LocaleStore.options.count == 10)
        failed += check("locale options include fa", LocaleStore.options.contains(where: { $0.0 == "fa" }))
        failed += check("tunnel parse skips blanks", TunnelAppList.parse("Safari\n\n Chrome \nSafari") == ["Safari", "Chrome"])
        failed += check("tunnel serialize unique", TunnelAppList.serialize(["Safari", "safari", "Notes"]) == "Safari\nNotes")
        failed += check("tunnel canonicalize alias", TunnelAppList.canonicalize(["Chrome", "Safari"]) { $0 == "Chrome" ? "Google Chrome" : nil } == ["Google Chrome", "Safari"])
        failed += check("tunnel host ide includes process", TunnelAppList.hostIDE.contains(ProcessInfo.processInfo.processName))
        failed += check("tunnel browser by bundle id", TunnelAppList.isBrowser(processName: "Whatever", bundleID: "com.google.Chrome"))
        failed += check("tunnel site rules apply live", TunnelAppList.appliesLive("per_app_domains") && TunnelAppList.appliesLive("per_app_mode") && TunnelAppList.appliesLive("per_app_text"))
        failed += check("tunnel unrelated keys do not reload", !TunnelAppList.appliesLive("theme") && !TunnelAppList.appliesLive("mode"))
        failed += check("tunnel browser by name", TunnelAppList.isBrowser(processName: "firefox") && !TunnelAppList.isBrowser(processName: "Telegram"))
        failed += check("tunnel domain normalize url", TunnelAppList.normalizeDomain(" HTTPS://User@Www.Example.com:8443/a?b#c ") == "www.example.com")
        failed += check("tunnel domain normalize wildcard", TunnelAppList.normalizeDomain("*.example.com.") == "example.com")
        failed += check("tunnel domain rules read case-insensitive", TunnelAppList.domainRules(in: ["google chrome": [["value": "YouTube.com", "action": "direct"], ["value": " "]]], for: "Google Chrome") == [AppDomainRule(value: "youtube.com", action: "direct")])
        failed += check("tunnel domain rules replace and drop", TunnelAppList.settingDomains(["google chrome": [["value": "a.com"]], "Safari": [["value": "b.com"]]], name: "Google Chrome", rules: []).keys.sorted() == ["Safari"])
        failed += check("tunnel domain rules dedupe", (TunnelAppList.settingDomains(nil, name: "Arc", rules: [AppDomainRule(value: "a.com"), AppDomainRule(value: "a.com", action: "direct")])["Arc"] as? [[String: Any]])?.count == 1)
        failed += check("tunnel domain default action", TunnelAppList.defaultDomainAction(mode: "include") == "direct" && TunnelAppList.defaultDomainAction(mode: "exclude") == "proxy")
        failed += check("tunnel process routing needed", TunnelAppList.needsProcessRouting(mode: "exclude", text: "Safari") && !TunnelAppList.needsProcessRouting(mode: "off", text: "Safari") && !TunnelAppList.needsProcessRouting(mode: "include", text: " \n"))
        failed += check("tunnel bundle paths", TunnelAppList.bundlePaths(for: ["A", "B"]) { $0 == "A" ? "/Applications/A.app" : nil } == ["A": "/Applications/A.app"])
        failed += check("version newer patch", AppVersion.parse("1.2.0").isNewer(than: AppVersion.parse("1.1.9")))
        failed += check("version not newer same", !AppVersion.parse("1.2.0", build: 3).isNewer(than: AppVersion.parse("1.2.0", build: 3)))
        failed += check("version newer build", AppVersion.parse("1.2.0", build: 4).isNewer(than: AppVersion.parse("1.2.0", build: 3)))
        failed += check("update prompt for newer release", v2openShouldPromptUpdate(found: AppVersion.parse("1.7.0", build: 15), current: AppVersion.parse("1.6.0", build: 14), skipped: "", snoozed: false))
        failed += check("update prompt not for same version", !v2openShouldPromptUpdate(found: AppVersion.parse("1.6.0", build: 14), current: AppVersion.parse("1.6.0", build: 14), skipped: "", snoozed: false))
        failed += check("update prompt not after remind later", !v2openShouldPromptUpdate(found: AppVersion.parse("1.7.0", build: 15), current: AppVersion.parse("1.6.0", build: 14), skipped: "", snoozed: true))
        failed += check("update prompt not for skipped version", !v2openShouldPromptUpdate(found: AppVersion.parse("1.7.0", build: 15), current: AppVersion.parse("1.6.0", build: 14), skipped: AppVersion.parse("1.7.0", build: 15).display, snoozed: false))
        failed += check("update prompt again for release after skipped", v2openShouldPromptUpdate(found: AppVersion.parse("1.7.1", build: 16), current: AppVersion.parse("1.6.0", build: 14), skipped: AppVersion.parse("1.7.0", build: 15).display, snoozed: false))
        failed += check("asset build", v2openAssetBuild("V2Open-1.2.0-build12-macos-arm64.zip") == 12)
        failed += check(
            "pick arm64 asset",
            v2openPickReleaseAsset(
                names: ["V2Open-1.2.0-build3-macos-x86_64.zip", "V2Open-1.2.0-build3-macos-arm64.zip", "notes.txt"],
                arch: "arm64"
            ) == "V2Open-1.2.0-build3-macos-arm64.zip"
        )
        failed += check(
            "pick higher intel build",
            v2openPickReleaseAsset(
                names: ["V2Open-1.2.0-build2-macos-x86_64.zip", "V2Open-1.2.0-build9-macos-x86_64.zip"],
                arch: "x86_64"
            ) == "V2Open-1.2.0-build9-macos-x86_64.zip"
        )
        failed += check("locale appsChoose en", LocaleStore.string("appsChoose", language: "en") == "Choose apps")

        if let hiddify = URL(string: "hiddify://import/https://example.com/sub#MyName") {
            let t = ImportURL.linkText(from: hiddify)
            failed += check("import url hiddify https", t == "hiddify://import/https://example.com/sub#MyName")
        }
        if let hiddifyVless = URL(string: "hiddify://import/vless://uuid@host:443#n") {
            let t = ImportURL.linkText(from: hiddifyVless)
            failed += check("import url hiddify vless", t.hasPrefix("hiddify://import/vless://"))
        }
        if let sub = URL(string: "sub://https://example.com/a") {
            failed += check("import url sub", ImportURL.linkText(from: sub).hasPrefix("sub://https://"))
        }
        if let clash = URL(string: "clash://install-config?url=https://example.com/sub") {
            failed += check("import url clash", ImportURL.linkText(from: clash).hasPrefix("clash://"))
        }

        let enc = RouteMatcherKind.domainSuffix.encode("google.com")
        failed += check("matcher suffix encode", enc.domains == ["suffix:google.com"])
        let rows = RouteMatcherKind.rows(
            domains: ["suffix:test.com", "geosite:cn"],
            ips: ["geoip:ir"],
            port: "443",
            network: "tcp",
            protocolName: ""
        )
        failed += check("matcher rows count", rows.count == 5)
        let flat = RouteMatcherKind.flatten([
            MatcherRow(kind: .geosite, value: "google"),
            MatcherRow(kind: .geoip, value: "ir")
        ])
        failed += check("matcher flatten geosite", flat.domains.contains("geosite:google"))
        failed += check("matcher flatten geoip", flat.ips.contains("geoip:ir"))
        failed += ovpnChecks()
        failed += formattingChecks()
        failed += localeChecks()
        failed += importURLChecks()
        failed += matcherChecks()
        failed += logClassifierChecks()
        failed += clashYAMLChecks()
        failed += uiSnapshotChecks()
        if failed > 0 {
            fputs("swift-tests: \(failed) failed\n", stderr)
            exit(1)
        }
        print("swift-tests: ok")
    }

    static func ovpnChecks() -> Int {
        var failed = 0
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("v2open-ovpn-\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        try? "CA-PEM\n".write(to: dir.appendingPathComponent("ca.crt"), atomically: true, encoding: .utf8)
        try? "TA-KEY\n".write(to: dir.appendingPathComponent("ta key.key"), atomically: true, encoding: .utf8)
        try? "alice\npw\n".write(to: dir.appendingPathComponent("login.txt"), atomically: true, encoding: .utf8)
        let conf = "client\nremote vpn.example.com 1194\nca ca.crt\ntls-auth \"ta key.key\" 1\nauth-user-pass login.txt\ncert missing.crt\n<key>\nca inside-block\n</key>\n"
        let url = dir.appendingPathComponent("Office.ovpn")
        let out = OvpnFile.inlined(conf, url: url)
        failed += check("family labels", familyLabel("v2ray") == "V2Ray" && familyLabel("openvpn") == "OpenVPN" && familyLabel("npv") == "NPV" && familyLabel("wireguard") == "WireGuard" && familyLabel("dnstt") == "DNSTT")
        failed += check("family label unknown", familyLabel("foo") == "FOO")
        failed += check("protocol badge openvpn", protocolBadge("openvpn") == "OVPN")
        failed += check("protocol badge default", protocolBadge("shadowsocks") == "SHAD" && protocolBadge("vless") == "VLES")
        failed += check("ovpn detect by extension", OvpnFile.isOvpn("x", pathExtension: "ovpn"))
        failed += check("ovpn detect conf text", OvpnFile.isOvpn(conf, pathExtension: "conf"))
        failed += check("ovpn wireguard is not ovpn", !OvpnFile.isOvpn("[Interface]\nremote x\nclient", pathExtension: "conf"))
        failed += check("ovpn name hint", out.hasPrefix("# V2Open-Name: Office\n"))
        failed += check("ovpn inline ca", out.contains("<ca>\nCA-PEM\n</ca>"))
        failed += check("ovpn inline tls-auth", out.contains("<tls-auth>\nTA-KEY\n</tls-auth>\nkey-direction 1"))
        failed += check("ovpn inline credentials", out.contains("<auth-user-pass>\nalice\npw\n</auth-user-pass>"))
        failed += check("ovpn keeps missing file", out.contains("cert missing.crt"))
        failed += check("ovpn block body untouched", out.contains("<key>\nca inside-block\n</key>"))
        return failed
    }


    static func formattingChecks() -> Int {
        var failed = 0
        failed += check("jsonInt string", jsonInt("443") == 443 || jsonInt("443") == -1)
        failed += check("formatBytes kb", formatBytes(2_048).contains("KB") || formatBytes(2_048).contains("kB"))
        failed += check("formatBytes mb", formatBytes(5 * 1_048_576).contains("MB"))
        failed += check("formatBps mb", formatBps(3_000_000).contains("MB/s"))
        failed += check("formatSpeedRate zero", !formatSpeedRate(0, megabit: true).isEmpty)
        failed += check("version numeric not lexical", AppVersion.parse("1.10.0").isNewer(than: AppVersion.parse("1.9.9")))
        failed += check("version older", !AppVersion.parse("1.2.9").isNewer(than: AppVersion.parse("1.3.0")))
        failed += check("asset build missing", v2openAssetBuild("V2Open-1.2.0-macos-arm64.zip") == 0 || v2openAssetBuild("V2Open-1.2.0-macos-arm64.zip") == -1)
        failed += check("pick asset none", v2openPickReleaseAsset(names: ["notes.txt"], arch: "arm64") == nil)
        return failed
    }

    static func localeChecks() -> Int {
        var failed = 0
        for (code, _) in LocaleStore.options {
            failed += check("locale \(code) has home", !LocaleStore.string("home", language: code).isEmpty)
        }
        failed += check("locale fa differs from en", LocaleStore.string("home", language: "fa") != LocaleStore.string("home", language: "en"))
        failed += check("locale unknown language falls back", !LocaleStore.string("home", language: "xx").isEmpty)
        return failed
    }

    static func importURLChecks() -> Int {
        var failed = 0
        if let v2open = URL(string: "v2open://import/vless://uuid@host:443#n") {
            failed += check("import url v2open not empty", !ImportURL.linkText(from: v2open).isEmpty)
        }
        if let plain = URL(string: "vless://uuid@host:443#n") {
            failed += check("import url plain vless kept", ImportURL.linkText(from: plain).hasPrefix("vless://"))
        }
        return failed
    }

    static func matcherChecks() -> Int {
        var failed = 0
        let full = RouteMatcherKind.flatten([
            MatcherRow(kind: .domainSuffix, value: "a.test"),
            MatcherRow(kind: .geoip, value: "cn")
        ])
        failed += check("matcher flatten suffix", full.domains.contains("suffix:a.test"))
        let back = RouteMatcherKind.rows(domains: full.domains.components(separatedBy: "\n"), ips: full.ips.components(separatedBy: "\n"), port: "", network: "", protocolName: "")
        failed += check("matcher round trip count", back.count == 2)
        let rowsBlank = RouteMatcherKind.rows(domains: ["  ", ""], ips: [], port: "", network: "", protocolName: "")
        failed += check("matcher rows skip blank", rowsBlank.isEmpty)
        return failed
    }

    static func logClassifierChecks() -> Int {
        // No prepare(): the model is not trained, so classify() uses the deterministic heuristic.
        let c = LogClassifier.shared
        var failed = 0
        failed += check("log empty is info", c.classify("   ") == "info")
        failed += check("log dns", c.classify("dns: query A google.com") == "dns")
        failed += check("log access", c.classify("inbound/socks accepted connection") == "access")
        failed += check("log error", c.classify("fatal: core exited") == "error")
        failed += check("log warning", c.classify("deprecated option mux") == "warning")
        failed += check("log debug", c.classify("trace packet 52 bytes") == "debug")
        failed += check("log info", c.classify("core started with 2 outbounds") == "info")
        failed += check("log labels", LogClassifier.labels.count == 6)
        let lines = c.classifyLines("error one\nwarn two\n", limit: 1)
        failed += check("log lines limit", lines.count <= 1)
        return failed
    }

    static func clashYAMLChecks() -> Int {
        var failed = 0
        failed += check("yaml quote plain", ClashYAML.quote("abc") == "\"abc\"")
        failed += check("yaml quote escapes", ClashYAML.quote("a\"b\\c\nd") == "\"a\\\"b\\\\c\\nd\"")
        let ss = ClashYAML.make(["remark": "DE #1: fast", "protocol": "ss", "address": "example.com", "port": 8388, "method": "aes-128-gcm", "password": "p:a#ss"])
        failed += check("yaml ss name quoted", ss.contains("  - name: \"DE #1: fast\""))
        failed += check("yaml ss password quoted", ss.contains("    password: \"p:a#ss\""))
        failed += check("yaml ss port numeric", ss.contains("    port: 8388"))
        let vless = ClashYAML.make(["remark": "x", "protocol": "vless", "address": "example.com", "port": "443", "uuid": "11111111-2222-3333-4444-555555555555", "tls": "tls"])
        failed += check("yaml vless tls true", vless.contains("    tls: true"))
        failed += check("yaml vless default network", vless.contains("    network: \"tcp\""))
        let none = ClashYAML.make(["protocol": "vmess", "tls": "none"])
        failed += check("yaml default name", none.contains("  - name: \"proxy\""))
        failed += check("yaml vmess tls false", none.contains("    tls: false"))
        return failed
    }

    static func uiSnapshotChecks() -> Int {
        var failed = 0
        let frame = CGSize(width: 418, height: 684)
        failed += check("ui ok page", UISnapshotCheck.verdict(width: 418, height: 684, colors: 40, expected: frame).0)
        failed += check("ui blank page fails", !UISnapshotCheck.verdict(width: 418, height: 684, colors: 3, expected: frame).0)
        failed += check("ui small window fails", !UISnapshotCheck.verdict(width: 200, height: 684, colors: 40, expected: frame).0)
        let plain = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 64, pixelsHigh: 64, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        for x in 0..<64 { for y in 0..<64 { plain.setColor(NSColor(deviceRed: 0, green: 0, blue: 0, alpha: 1), atX: x, y: y) } }
        failed += check("ui plain image has one color", UISnapshotCheck.distinctColors(plain, grid: 16) == 1)
        for x in 0..<64 { for y in 0..<64 { plain.setColor(NSColor(deviceRed: CGFloat(x) / 63, green: CGFloat(y) / 63, blue: 0.5, alpha: 1), atX: x, y: y) } }
        failed += check("ui gradient has many colors", UISnapshotCheck.distinctColors(plain, grid: 16) > 12)
        let gradient = UISnapshotCheck.fingerprint(plain, grid: 8)
        failed += check("ui fingerprint size", gradient.count == 64)
        for x in 0..<64 { for y in 0..<64 { plain.setColor(NSColor(deviceRed: 0, green: 0, blue: 0, alpha: 1), atX: x, y: y) } }
        failed += check("ui fingerprint changes with content", UISnapshotCheck.fingerprint(plain, grid: 8) != gradient)
        failed += subscriptionUsageChecks()
        return failed
    }

    static func subscriptionUsageChecks() -> Int {
        var failed = 0
        let t: (String) -> String = { key in
            ["usageUnlimited": "Unlimited", "usageExhausted": "Data used up", "usageLeft": "left", "usageUsed": "used",
             "usageNoExpiry": "No expiry", "expired": "Expired", "expiresToday": "Expires today", "daysLeft": "days left"][key] ?? key
        }
        let gib = UInt64(1) << 30
        failed += check("usage nil without info", SubscriptionUsage(group: ["name": "Local"]) == nil)
        failed += check("usage nil when has_info false", SubscriptionUsage(group: ["usage": ["has_info": false]]) == nil)
        let limited = SubscriptionUsage(group: ["usage": [
            "has_info": true, "used": NSNumber(value: 5 * gib), "total": NSNumber(value: 20 * gib), "remaining": NSNumber(value: 15 * gib),
            "unlimited": false, "exhausted": false, "no_expiry": false, "expired": false,
            "seconds_left": 10 * 86_400, "days_left": 10, "expire": 2_000_000_000,
        ] as [String: Any]])
        failed += check("usage limited parses", limited != nil)
        failed += check("usage remaining percent", limited?.remainingPercent == 75)
        failed += check("usage data headline", limited?.dataHeadline(t) == "\(formatBytes(15 * gib)) left")
        failed += check("usage data detail", limited?.dataDetail(t) == "\(formatBytes(5 * gib)) / \(formatBytes(20 * gib)) used")
        failed += check("usage time headline", limited?.timeHeadline(t) == "10 days left")
        failed += check("usage time badge", limited?.timeBadge == "10")
        failed += check("usage level ok", limited?.level == .ok)
        let unlimited = SubscriptionUsage(group: ["usage": [
            "has_info": true, "used": 1000, "total": 0, "remaining": 0, "unlimited": true,
            "no_expiry": true, "expired": false, "seconds_left": 0, "days_left": 0, "expire": 0,
        ] as [String: Any]])
        failed += check("usage unlimited headline", unlimited?.dataHeadline(t) == "Unlimited")
        failed += check("usage unlimited ratio full", unlimited?.remainingRatio == 1)
        failed += check("usage no expiry headline", unlimited?.timeHeadline(t) == "No expiry")
        failed += check("usage no expiry badge", unlimited?.timeBadge == "∞")
        let expired = SubscriptionUsage(group: ["usage": [
            "has_info": true, "used": 30, "total": 20, "remaining": 0, "unlimited": false, "exhausted": true,
            "no_expiry": false, "expired": true, "seconds_left": 0, "days_left": 0, "expire": 1,
        ] as [String: Any]])
        failed += check("usage exhausted headline", expired?.dataHeadline(t) == "Data used up")
        failed += check("usage expired headline", expired?.timeHeadline(t) == "Expired")
        failed += check("usage expired critical", expired?.level == .critical)
        let soon = SubscriptionUsage(group: ["usage": [
            "has_info": true, "used": 85, "total": 100, "remaining": 15, "unlimited": false,
            "no_expiry": false, "expired": false, "seconds_left": 3_600, "days_left": 0, "expire": 5,
        ] as [String: Any]])
        failed += check("usage expires today", soon?.timeHeadline(t) == "Expires today")
        failed += check("usage low data warns", soon?.dataLevel == .warn)
        failed += check("usage last day critical", soon?.timeLevel == .critical)
        failed += check("ui lock: own pid releases", UILockOwner.mayRelease(text: "42\n", me: 42))
        failed += check("ui lock: other copy's pid is kept", !UILockOwner.mayRelease(text: "7\n", me: 42))
        failed += check("ui lock: missing file releases", UILockOwner.mayRelease(text: nil, me: 42))
        failed += check("ui lock: junk releases", UILockOwner.mayRelease(text: "junk", me: 42))
        failed += check("ui lock: pid parse", UILockOwner.pid(in: " 99\n") == 99)
failed += check("select: switches a running tunnel", SelectSwitch.shouldSwitch(connected: true, smart: false, current: "a", picked: "b"))
failed += check("select: not connected", !SelectSwitch.shouldSwitch(connected: false, smart: false, current: "a", picked: "b"))
failed += check("select: smart connect keeps its pick", !SelectSwitch.shouldSwitch(connected: true, smart: true, current: "a", picked: "b"))
failed += check("select: same config", !SelectSwitch.shouldSwitch(connected: true, smart: false, current: "a", picked: "a"))
        let portText: (String, [String: String]) -> String = { key, vars in
            key == "portMovedOtherApp" ? "another app" : "\(vars["from"] ?? "")>\(vars["to"] ?? "") \(vars["app"] ?? "")"
        }
        let moved: [String: Any] = ["moved_ports": [
            ["key": "socks_port", "from": 10808, "to": 10810, "program": "xray"],
            ["key": "http_port", "from": 10807, "to": 10811, "program": ""],
            ["key": "clash_port", "from": 9097, "to": 9098, "program": "x"],
        ] as [[String: Any]]]
        failed += check("moved ports: SOCKS and HTTP lines", MovedPorts.lines(moved, text: portText) == ["10808>10810 xray", "10807>10811 another app"])
        failed += check("moved ports: none", MovedPorts.lines([:], text: portText).isEmpty)
        return failed
    }

    static func check(_ name: String, _ ok: Bool) -> Int {
        if ok {
            print("  pass  \(name)")
            return 0
        }
        print("  FAIL  \(name)")
        return 1
    }
}
