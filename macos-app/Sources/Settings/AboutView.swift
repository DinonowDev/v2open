import AppKit
import SwiftUI

struct AboutView: View {
    @EnvironmentObject var model: Model
    @ObservedObject private var updater = AppUpdater.shared
    @State private var enginesInfo: [String: Any] = [:]
    @State private var engineBusy = false

    private var about: [String: Any] { model.about }
    private var appVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
            ?? (about["app_version"] as? String)
            ?? "—"
    }
    private var build: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "1"
    }
    private var singBoxRaw: String {
        let value = str("sing_box")
        if !value.isEmpty { return value }
        return model.runtime["core"] as? String ?? ""
    }
    private var xrayRaw: String { str("xray") }
    private var engineName: String {
        let value = str("engine")
        if !value.isEmpty { return value }
        return model.runtime["engine"] as? String ?? "sing-box"
    }
    private var doqOn: Bool { about["doq"] as? Bool == true }

    var body: some View {
        sub(model.t("about")) {
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 16) {
                    heroCard
                    UpdateBanner()

                    SettingsSectionLabel(text: model.t("versions"))
                    versionsCard

                    SettingsSectionLabel(text: model.t("engineUpdates"))
                    enginesCard

                    SettingsSectionLabel(text: model.t("signingStatus"))
                    signingCard

                    SettingsSectionLabel(text: model.t("developer"))
                    SettingsCard {
                        row(model.t("developedBy"), "Amirhossein Rezaei")
                        SettingsDivider()
                        linkRow("GitHub", "github.com/DinonowDev", "https://github.com/DinonowDev")
                        SettingsDivider()
                        linkRow(model.t("sourceRepo"), "github.com/DinonowDev/v2open", "https://github.com/DinonowDev/v2open")
                        SettingsDivider()
                        row(model.t("copyright"), "© 2026 Amirhossein Rezaei")
                    }

                    SettingsSectionLabel(text: model.t("urlSchemes"))
                    schemesCard

                    SettingsSectionLabel(text: model.t("legal"))
                    SettingsCard {
                        SettingsNavRow(icon: "doc.text", title: model.t("termsOfUse"), action: { model.push("terms") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "hand.raised", title: model.t("privacyPolicy"), action: { model.push("privacy") })
                    }
                }
                .padding(.horizontal, PageLayout.horizontal)
                .padding(.top, 8)
                .padding(.bottom, PageLayout.bottom + PageLayout.tabBarClearance)
            }
            .scrollIndicators(.hidden)
            .onAppear {
                model.refreshAbout()
                refreshEngines()
            }
            .task { signingInfo = await SigningInfo.cached() }
        }
    }

    /// Identity, version, signing and the update check in one place.
    private var heroCard: some View {
        SettingsCard {
            VStack(spacing: 14) {
                Image(nsImage: NSApp.applicationIconImage ?? NSImage())
                    .resizable()
                    .interpolation(.high)
                    .frame(width: 76, height: 76)
                    .shadow(color: C.cyan.opacity(0.25), radius: 12, y: 4)
                VStack(spacing: 6) {
                    Mix(text: model.t("app"), size: 22, weight: .bold)
                    Mix(text: model.t("aboutTagline"), size: 12, color: C.muted)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                }
                HStack(spacing: 6) {
                    Button { copyValue(versionLine) } label: {
                        HStack(spacing: 5) {
                            Text("v\(appVersion)")
                                .font(.custom("Inter", size: 12).weight(.bold))
                                .monospacedDigit()
                            Text("(\(build))")
                                .font(.custom("Inter", size: 11).weight(.medium))
                                .foregroundStyle(C.muted)
                            Image(systemName: "doc.on.doc")
                                .font(.system(size: 9, weight: .semibold))
                                .foregroundStyle(C.muted.opacity(0.7))
                        }
                        .foregroundStyle(C.text)
                        .padding(.horizontal, 10)
                        .frame(height: 24)
                        .background(C.overlay.opacity(0.06))
                        .clipShape(Capsule())
                        .overlay(Capsule().strokeBorder(C.line, lineWidth: 1))
                    }
                    .buttonStyle(QuietPressStyle())
                    .help(model.t("appVersion"))
                    .environment(\.layoutDirection, .leftToRight)

                    HStack(spacing: 4) {
                        Image(systemName: signingTrusted ? "checkmark.seal.fill" : "exclamationmark.shield.fill")
                            .font(.system(size: 10, weight: .bold))
                        Text(signingBadge)
                            .font(.custom("Inter", size: 11).weight(.semibold))
                    }
                    .foregroundStyle(signingTint)
                    .padding(.horizontal, 10)
                    .frame(height: 24)
                    .background(signingTint.opacity(0.12))
                    .clipShape(Capsule())
                }

                VStack(spacing: 6) {
                    HStack(spacing: 8) {
                        SheetActionButton(title: model.t("checkForUpdates"), icon: "arrow.clockwise") {
                            updater.check(interactive: true)
                        }
                        SheetActionButton(title: model.t("copyVersions"), icon: "doc.on.clipboard") {
                            ShareKit.copy(fullVersionReport)
                            model.showToast(model.t("copied"), tone: .success)
                        }
                    }
                    updateStatus
                }
                if updater.release?.notes.isEmpty == false, let notes = updater.release?.notes {
                    VStack(alignment: .leading, spacing: 4) {
                        Mix(text: model.t("releaseNotes"), size: 12, weight: .semibold, color: C.muted)
                        Mix(text: notes, size: 12, color: C.muted)
                            .fixedSize(horizontal: false, vertical: true)
                            .lineLimit(8)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .frame(maxWidth: .infinity)
            .padding(18)
        }
    }

    @ViewBuilder private var updateStatus: some View {
        switch updater.phase {
        case .upToDate:
            Mix(text: model.t("upToDate"), size: 12, color: C.green)
        case .checking:
            Mix(text: model.t("checkingUpdates"), size: 12, color: C.muted)
        case .failed(let message) where updater.release == nil:
            Mix(text: message, size: 12, color: Color(red: 1, green: 0.36, blue: 0.45))
                .fixedSize(horizontal: false, vertical: true)
        default:
            EmptyView()
        }
    }

    private var versionLine: String { "V2Open v\(appVersion) (\(build))" }

    private var fullVersionReport: String {
        [
            versionLine,
            "sing-box \(AboutCoreVersion.parse(singBoxRaw, kind: .singBox).headline)",
            "Xray \(AboutCoreVersion.parse(xrayRaw, kind: .xray).headline)",
            "macOS \(ProcessInfo.processInfo.operatingSystemVersionString)",
            "https://github.com/DinonowDev/v2open"
        ].joined(separator: "\n")
    }

    /// Short Apple term for the header badge; the full sentence stays in the signing card.
    private var signingBadge: String {
        switch signingInfo.kind {
        case "notarized": return "Notarized"
        case "developer-id": return "Developer ID"
        case "development": return "Development"
        case "checking": return "…"
        default: return "Ad-hoc"
        }
    }

    private var signingTrusted: Bool {
        signingInfo.kind == "notarized" || signingInfo.kind == "developer-id"
    }

    private var signingTint: Color {
        switch signingInfo.kind {
        case "notarized", "developer-id": return C.green
        case "checking": return C.muted
        default: return C.pingWarn
        }
    }

    private func refreshEngines() {
        Task {
            let response = await model.callAsync("engines_status")
            enginesInfo = (response["data"] as? [String: Any]) ?? [:]
        }
    }

    private func updateEngine(_ target: String) {
        guard !engineBusy else { return }
        engineBusy = true
        Task {
            let resp = await model.callAsync("engines_update", ["target": target])
            engineBusy = false
            if resp["ok"] as? Bool == true {
                refreshEngines()
                model.refreshAbout()
                model.showToast(model.t("engineUpdateDone"), tone: .success)
            } else {
                model.showToast(resp["error"] as? String ?? model.t("failed"), tone: .error)
            }
        }
    }

    private var enginesCard: some View {
        let sing = enginesInfo["singbox"] as? [String: Any] ?? [:]
        let xray = enginesInfo["xray"] as? [String: Any] ?? [:]
        let mode = sing["engine_mode"] as? String ?? "bundled"
        let upstreamInstalled = sing["upstream_installed"] as? Bool == true
        let bundledExtended = sing["bundled_is_extended"] as? Bool == true
        return SettingsCard {
            VStack(alignment: .leading, spacing: 10) {
                Mix(text: model.t("engineUpdateHint"), size: 12, color: C.muted)
                    .fixedSize(horizontal: false, vertical: true)
                if bundledExtended {
                    Mix(text: model.t("engineExtendedKept"), size: 11, color: C.green)
                        .fixedSize(horizontal: false, vertical: true)
                }
                row(model.t("engineBundled"), sing["bundled_version"] as? String ?? "—")
                SettingsDivider()
                if upstreamInstalled {
                    row(model.t("engineUpstream"), sing["upstream_version"] as? String ?? "—")
                    SettingsDivider()
                }
                row(model.t("engineUser"), sing["active_version"] as? String ?? singBoxRaw)
                SettingsDivider()
                row("Xray", xray["active_version"] as? String ?? xrayRaw)
                SettingsDivider()
                SettingsSelectRow(
                    title: model.t("singboxEngineMode"),
                    value: mode == "upstream" ? model.t("singboxEngineUpstream") : model.t("singboxEngineBundled"),
                    options: [
                        ("bundled", model.t("singboxEngineBundled")),
                        ("upstream", model.t("singboxEngineUpstream"))
                    ]
                ) { pick in
                    setSingboxEngine(pick)
                }
                if engineBusy {
                    Mix(text: model.t("engineUpdating"), size: 12, color: C.muted)
                }
                HStack(spacing: 8) {
                    SheetActionButton(title: model.t("updateSingBox"), icon: "arrow.down.circle") {
                        updateEngine("sing-box")
                    }
                    SheetActionButton(title: model.t("updateXray"), icon: "arrow.down.circle") {
                        updateEngine("xray")
                    }
                }
            }
            .padding(12)
        }
    }

    private func setSingboxEngine(_ mode: String) {
        let resp = model.call("set_singbox_engine", ["mode": mode])
        if resp["ok"] as? Bool == true {
            enginesInfo = (resp["data"] as? [String: Any]) ?? enginesInfo
            refreshEngines()
            model.refreshAbout()
            model.showToast(model.t("saved"), tone: .success)
        } else {
            model.showToast(resp["error"] as? String ?? model.t("failed"), tone: .error)
        }
    }

    @State private var signingInfo = SigningInfo.pending

    private var signingCard: some View {
        SettingsCard {
            row(model.t("signingStatus"), signingLabel)
            SettingsDivider()
            row(model.t("signingTeam"), signingInfo.teamID)
            SettingsDivider()
            Mix(text: signingInfo.authority, size: 11, color: C.muted)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 14)
                .padding(.bottom, 10)
        }
    }

    private var signingLabel: String {
        switch signingInfo.kind {
        case "notarized": return model.t("signingNotarized")
        case "developer-id": return model.t("signingDeveloperID")
        case "development": return model.t("signingDevelopment")
        case "checking": return "…"
        default: return model.t("signingAdhoc")
        }
    }

    private var versionsCard: some View {
        SettingsCard {
            VStack(spacing: 8) {
                AboutCoreTile(
                    title: "sing-box",
                    icon: "cube.fill",
                    tint: C.cyan,
                    parsed: AboutCoreVersion.parse(singBoxRaw, kind: .singBox)
                ) {
                    copyValue(singBoxRaw)
                }

                AboutCoreTile(
                    title: "Xray",
                    icon: "bolt.fill",
                    tint: C.speedUp,
                    parsed: AboutCoreVersion.parse(xrayRaw, kind: .xray)
                ) {
                    copyValue(xrayRaw)
                }

                HStack(spacing: 8) {
                    AboutStatusTile(
                        icon: "gearshape.2.fill",
                        title: model.t("engine"),
                        value: engineName.isEmpty ? "—" : engineName,
                        tint: C.cyan
                    )
                    AboutStatusTile(
                        icon: doqOn ? "checkmark.seal.fill" : "xmark.seal.fill",
                        title: "DoQ",
                        value: doqOn ? model.t("supported") : model.t("notSupported"),
                        tint: doqOn ? C.green : C.muted
                    )
                }
            }
            .padding(12)
        }
    }

    private var schemesCard: some View {
        SettingsCard {
            VStack(alignment: .leading, spacing: 14) {
                HStack(alignment: .top, spacing: 10) {
                    ZStack {
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .fill(C.cyan.opacity(0.14))
                        Image(systemName: "link.badge.plus")
                            .font(.system(size: 13, weight: .bold))
                            .foregroundStyle(C.cyan)
                    }
                    .frame(width: 32, height: 32)
                    Mix(text: model.t("urlSchemesHint"), size: 12, color: C.muted)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, 4)
                }

                LazyVGrid(
                    columns: [GridItem(.adaptive(minimum: 96), spacing: 8)],
                    spacing: 8
                ) {
                    ForEach(AboutSchemeItem.all) { item in
                        AboutSchemeChip(item: item) {
                            copyValue(item.scheme)
                        }
                    }
                }
                .environment(\.layoutDirection, .leftToRight)
            }
            .padding(14)
        }
    }

    func str(_ key: String) -> String {
        about[key] as? String ?? ""
    }

    func copyValue(_ text: String) {
        let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty, value != "—" else { return }
        ShareKit.copy(value)
        model.showToast(model.t("copied"), tone: .success)
    }

    func row(_ title: String, _ value: String) -> some View {
        HStack {
            Mix(text: title, size: 13, color: C.muted)
            Spacer()
            Mix(text: value.isEmpty ? "—" : value, size: 13, weight: .semibold)
                .textSelection(.enabled)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
    }

    func linkRow(_ title: String, _ label: String, _ url: String) -> some View {
        Button {
            if let link = URL(string: url) { NSWorkspace.shared.open(link) }
        } label: {
            HStack {
                Mix(text: title, size: 13, color: C.muted)
                Spacer()
                Mix(text: label, size: 13, weight: .semibold, color: C.cyan)
                Image(systemName: "arrow.up.right")
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(C.cyan)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

private struct AboutCoreTile: View {
    @Environment(\.themeLight) private var themeLight
    var title: String
    var icon: String
    var tint: Color
    var parsed: AboutCoreVersion
    var onCopy: () -> Void

    var body: some View {
        let _ = themeLight
        Button(action: onCopy) {
            HStack(alignment: .top, spacing: 10) {
                ZStack {
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(tint.opacity(0.14))
                    Image(systemName: icon)
                        .font(.system(size: 13, weight: .bold))
                        .foregroundStyle(tint)
                }
                .frame(width: 32, height: 32)

                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 6) {
                        Mix(text: title, size: 12, weight: .semibold)
                        Spacer(minLength: 0)
                        Image(systemName: "doc.on.doc")
                            .font(.system(size: 10, weight: .semibold))
                            .foregroundStyle(C.muted.opacity(0.55))
                    }
                    Text(parsed.headline)
                        .font(.custom("Inter", size: 13).weight(.semibold))
                        .foregroundStyle(C.text)
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                    if !parsed.detail.isEmpty {
                        Text(parsed.detail)
                            .font(.custom("Inter", size: 11).weight(.medium))
                            .foregroundStyle(C.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(C.overlay.opacity(themeLight ? 0.035 : 0.045))
            }
            .overlay(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .strokeBorder(C.line, lineWidth: 1)
            )
            .contentShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .buttonStyle(QuietPressStyle())
        .accessibilityLabel("\(title) \(parsed.headline)")
    }
}

private struct AboutStatusTile: View {
    @Environment(\.themeLight) private var themeLight
    var icon: String
    var title: String
    var value: String
    var tint: Color

    var body: some View {
        let _ = themeLight
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Image(systemName: icon)
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(tint)
                Mix(text: title, size: 11, weight: .medium, color: C.muted)
            }
            Mix(text: value, size: 13, weight: .semibold)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(12)
        .frame(maxWidth: .infinity, minHeight: 64, alignment: .topLeading)
        .background {
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(tint.opacity(themeLight ? 0.07 : 0.10))
        }
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .strokeBorder(tint.opacity(0.22), lineWidth: 1)
        )
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(title) \(value)")
    }
}

private struct AboutSchemeItem: Identifiable {
    var id: String { scheme }
    var scheme: String
    var tint: Color
    var brand: Bool = false

    static let all: [AboutSchemeItem] = [
        .init(scheme: "v2open://", tint: C.cyan, brand: true),
        .init(scheme: "vless://", tint: Color(red: 0.39, green: 0.72, blue: 1.0)),
        .init(scheme: "vmess://", tint: Color(red: 0.45, green: 0.62, blue: 1.0)),
        .init(scheme: "trojan://", tint: C.speedUp),
        .init(scheme: "ss://", tint: C.green),
        .init(scheme: "ssr://", tint: Color(red: 0.20, green: 0.72, blue: 0.58)),
        .init(scheme: "hy2://", tint: C.pingWarn),
        .init(scheme: "hysteria://", tint: Color(red: 1.0, green: 0.62, blue: 0.28)),
        .init(scheme: "wireguard://", tint: C.ping),
        .init(scheme: "v2box://", tint: C.cyan),
        .init(scheme: "hiddify://", tint: C.green, brand: true),
        .init(scheme: "sub://", tint: C.ping),
        .init(scheme: "clash://", tint: C.pingWarn),
        .init(scheme: "clashx://", tint: C.pingWarn)
    ]
}

private struct AboutSchemeChip: View {
    var item: AboutSchemeItem
    var action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            Text(item.scheme)
                .font(.system(size: 11, weight: .semibold, design: .monospaced))
                .foregroundStyle(item.brand ? C.onAccent : item.tint)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .frame(maxWidth: .infinity)
                .frame(height: 30)
                .background {
                    if item.brand {
                        LinearGradient(
                            colors: [C.cyan, C.accent],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                    } else {
                        item.tint.opacity(hovering ? 0.20 : 0.12)
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .strokeBorder(item.brand ? Color.clear : item.tint.opacity(hovering ? 0.55 : 0.28), lineWidth: 1)
                )
                .shadow(color: item.brand ? C.cyan.opacity(0.28) : .clear, radius: item.brand ? 8 : 0, y: 1)
        }
        .buttonStyle(QuietPressStyle())
        .onHover { hovering = $0 }
        .help(item.scheme)
        .accessibilityLabel(item.scheme)
    }
}

private struct AboutCoreVersion {
    enum Kind { case singBox, xray }
    var headline: String
    var detail: String

    static func parse(_ raw: String, kind: Kind) -> AboutCoreVersion {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return AboutCoreVersion(headline: "—", detail: "") }
        switch kind {
        case .singBox:
            var text = trimmed
            let prefix = "sing-box version "
            if text.lowercased().hasPrefix(prefix) {
                text = String(text.dropFirst(prefix.count))
            }
            return AboutCoreVersion(headline: text, detail: "")
        case .xray:
            let version = firstMatch(#"Xray\s+([\d.]+)"#, in: trimmed, group: 1)
            let commit = firstMatch(#"\b([0-9a-f]{7,40})\b"#, in: trimmed, group: 1)
            let runtime = firstMatch(#"\((go[^)]+)\)"#, in: trimmed, group: 1)
            let headline = version ?? trimmed
            var parts: [String] = []
            if let commit { parts.append(commit) }
            if let runtime {
                parts.append(runtime.replacingOccurrences(of: " ", with: " · "))
            }
            let detail = parts.joined(separator: " · ")
            if version == nil { return AboutCoreVersion(headline: trimmed, detail: "") }
            return AboutCoreVersion(headline: headline, detail: detail)
        }
    }

    private static func firstMatch(_ pattern: String, in text: String, group: Int) -> String? {
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return nil }
        let range = NSRange(text.startIndex..., in: text)
        guard let match = regex.firstMatch(in: text, range: range),
              match.numberOfRanges > group,
              let swiftRange = Range(match.range(at: group), in: text) else { return nil }
        return String(text[swiftRange])
    }
}

