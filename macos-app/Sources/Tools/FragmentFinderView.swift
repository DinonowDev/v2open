import SwiftUI

/// Tools → Find fragment settings: tries TLS fragment candidates against the selected config's
/// server and offers the best one (`find_fragment`, `fragment_apply`).
struct FragmentFinderView: View {
    @EnvironmentObject var model: Model
    @State private var busy = false
    @State private var report: [String: Any]? = nil

    var body: some View {
        sub(model.t("fragmentFinder")) {
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 16) {
                    Mix(text: model.t("fragmentFinderHint"), size: 13, color: C.muted)
                        .fixedSize(horizontal: false, vertical: true)

                    SettingsCard {
                        SettingsNavRow(icon: "server.rack", title: model.t("selectedConfig"), value: model.selectedProfile?["remark"] as? String ?? model.t("none"), chevron: false) {}
                        SettingsDivider()
                        SettingsNavRow(icon: "scissors", title: model.t("fragmentCurrent"), value: currentLabel, chevron: false) {}
                    }
                    SheetActionButton(title: busy ? model.t("testing") : model.t("fragmentFind"), primary: true, icon: "wand.and.stars") { find() }
                        .disabled(busy || model.selectedProfile == nil)

                    if let report { resultCard(report) }
                }
                .padding(.horizontal, PageLayout.horizontal)
                .padding(.top, 8)
                .padding(.bottom, PageLayout.bottom + PageLayout.tabBarClearance)
            }
            .scrollIndicators(.hidden)
        }
    }

    private var currentLabel: String {
        guard model.settings["fragment_enabled"] as? Bool == true else { return model.t("fragmentOff") }
        let length = model.settings["fragment_length"] as? String ?? ""
        let interval = model.settings["fragment_interval"] as? String ?? ""
        return "\(length) · \(interval) ms"
    }

    @ViewBuilder
    private func resultCard(_ report: [String: Any]) -> some View {
        let baseline = report["baseline"] as? [String: Any] ?? [:]
        let needed = report["needed"] as? Bool ?? true
        let best = report["best"] as? [String: Any]
        let results = report["results"] as? [[String: Any]] ?? []
        Mix(
            text: needed ? model.t("fragmentNeeded") : model.t("fragmentNotNeeded"),
            size: 13,
            weight: .semibold,
            color: needed ? C.pingWarn : C.green
        )
        .fixedSize(horizontal: false, vertical: true)
        SettingsCard {
            candidateRow(model.t("fragmentPlain"), ok: jsonInt(baseline["ok"]), tries: jsonInt(baseline["tries"]), ms: jsonInt(baseline["ms"]), highlight: false)
            ForEach(Array(results.enumerated()), id: \.offset) { _, item in
                SettingsDivider()
                candidateRow(
                    "\(item["packets"] as? String ?? "") · \(item["length"] as? String ?? "") · \(item["interval"] as? String ?? "") ms",
                    ok: jsonInt(item["ok"]),
                    tries: jsonInt(item["tries"]),
                    ms: jsonInt(item["ms"]),
                    highlight: best.map { NSDictionary(dictionary: $0).isEqual(to: item) } ?? false
                )
            }
        }
        if let best {
            SheetActionButton(title: model.t("fragmentApply"), primary: true, icon: "checkmark") { apply(best) }
        } else {
            Mix(text: model.t("fragmentNone"), size: 13, color: C.muted)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func candidateRow(_ title: String, ok: Int, tries: Int, ms: Int, highlight: Bool) -> some View {
        HStack(spacing: 10) {
            Image(systemName: ok > 0 ? "checkmark.circle.fill" : "xmark.circle")
                .foregroundStyle(ok > 0 ? C.green : C.muted)
            Mix(text: title, size: 13, weight: highlight ? .bold : .regular, color: highlight ? C.cyan : C.text)
                .lineLimit(1)
            Spacer(minLength: 6)
            Mix(text: ms > 0 ? "\(ok)/\(tries) · \(ms) ms" : "\(ok)/\(tries)", size: 12, color: C.muted)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
    }

    private func find() {
        guard let id = model.selectedProfile?["id"] as? String else { return }
        busy = true
        report = nil
        Task {
            let response = await model.callAsync("find_fragment", ["id": id])
            busy = false
            guard response["ok"] as? Bool == true, let data = response["data"] as? [String: Any] else {
                model.showToast(response["error"] as? String ?? model.t("failed"), tone: .error)
                return
            }
            report = data
        }
    }

    private func apply(_ best: [String: Any]) {
        let response = model.call("fragment_apply", [
            "packets": best["packets"] as? String ?? "",
            "length": best["length"] as? String ?? "",
            "interval": best["interval"] as? String ?? "",
        ])
        guard response["ok"] as? Bool == true else {
            model.showToast(response["error"] as? String ?? model.t("failed"), tone: .error)
            return
        }
        model.mergeState(from: response)
        model.showToast(model.t("fragmentApplied"), tone: .success)
    }
}
