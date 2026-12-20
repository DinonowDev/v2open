import SwiftUI

/// Tools → Clean IP scanner: finds CDN edge IPs (Cloudflare by default) that answer fast from this
/// network, then puts one into the selected config (`scan_clean_ips`, `clean_ip_apply`).
struct CleanIPView: View {
    @EnvironmentObject var model: Model
    @State private var count = "100"
    @State private var port = "443"
    @State private var ranges = ""
    @State private var busy = false
    @State private var results: [[String: Any]] = []
    @State private var summary = ""

    var body: some View {
        sub(model.t("cleanIpTitle")) {
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 16) {
                    Mix(text: model.t("cleanIpHint"), size: 13, color: C.muted)
                        .fixedSize(horizontal: false, vertical: true)

                    SettingsCard {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 10) {
                                V2Field(label: model.t("cleanIpCount"), placeholder: "100", text: $count, latin: true, icon: "number")
                                V2Field(label: model.t("cleanIpPort"), placeholder: "443", text: $port, latin: true, icon: "point.3.connected.trianglepath.dotted")
                            }
                            V2Field(label: model.t("cleanIpRanges"), placeholder: "104.16.0.0/13", text: $ranges, latin: true, hint: model.t("cleanIpRangesHint"), axis: .vertical, lineLimit: 2...5)
                        }
                        .padding(14)
                    }
                    SheetActionButton(title: busy ? model.t("testing") : model.t("cleanIpScan"), primary: true, icon: "dot.radiowaves.left.and.right") { scan() }
                        .disabled(busy)

                    if !summary.isEmpty {
                        Mix(text: summary, size: 12, color: C.muted)
                    }
                    if !results.isEmpty {
                        SettingsSectionLabel(text: model.t("cleanIpResults"))
                        SettingsCard {
                            ForEach(Array(results.enumerated()), id: \.offset) { index, item in
                                if index > 0 { SettingsDivider() }
                                row(item)
                            }
                        }
                    }
                }
                .padding(.horizontal, PageLayout.horizontal)
                .padding(.top, 8)
                .padding(.bottom, PageLayout.bottom + PageLayout.tabBarClearance)
            }
            .scrollIndicators(.hidden)
        }
    }

    private func row(_ item: [String: Any]) -> some View {
        let ip = item["ip"] as? String ?? ""
        let ms = jsonInt(item["ms"])
        let colo = item["colo"] as? String ?? ""
        return HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Mix(text: ip, size: 14, weight: .semibold)
                Mix(text: colo.isEmpty ? "\(ms) ms" : "\(ms) ms · \(colo)", size: 12, color: PingMark.color(ms))
            }
            Spacer(minLength: 6)
            SheetActionButton(title: model.t("copyIp"), compact: true, quiet: true, icon: "doc.on.doc") {
                ShareKit.copy(ip)
                model.showToast(model.t("copied"), tone: .success)
            }
            .fixedSize()
            SheetActionButton(title: model.t("cleanIpUse"), compact: true, primary: true, icon: "checkmark") { apply(ip) }
                .fixedSize()
                .disabled(model.selectedProfile == nil)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
    }

    private func scan() {
        busy = true
        summary = ""
        var args: [String: Any] = ["count": Int(count) ?? 100, "port": Int(port) ?? 443]
        let custom = ranges.trimmingCharacters(in: .whitespacesAndNewlines)
        if !custom.isEmpty { args["ranges"] = custom }
        Task {
            let response = await model.callAsync("scan_clean_ips", args)
            busy = false
            guard response["ok"] as? Bool == true, let data = response["data"] as? [String: Any] else {
                model.showToast(response["error"] as? String ?? model.t("failed"), tone: .error)
                return
            }
            results = data["results"] as? [[String: Any]] ?? []
            summary = model.t("cleanIpSummary")
                .replacingOccurrences(of: "{ok}", with: "\(jsonInt(data["ok"]))")
                .replacingOccurrences(of: "{tested}", with: "\(jsonInt(data["tested"]))")
        }
    }

    private func apply(_ ip: String) {
        guard let id = model.selectedProfile?["id"] as? String else { return }
        let response = model.call("clean_ip_apply", ["id": id, "ip": ip])
        guard response["ok"] as? Bool == true else {
            model.showToast(response["error"] as? String ?? model.t("failed"), tone: .error)
            return
        }
        model.mergeState(from: response)
        model.showToast(model.t("cleanIpApplied"), tone: .success)
    }
}
