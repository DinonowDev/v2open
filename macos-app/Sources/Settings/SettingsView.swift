import AppKit
import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var model: Model
    @State private var muxConcurrency = ""

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: 16) {
                PageHeader(title: model.t("settings"))

                VStack(alignment: .leading, spacing: 8) {
                    SettingsSectionLabel(text: model.t("general"))
                    SettingsCard {
                        SettingsSelectRow(
                            title: model.t("language"),
                            icon: "globe",
                            value: model.language,
                            options: LocaleStore.options
                        ) { model.set("language", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("mode"),
                            icon: "network",
                            value: model.settings["mode"] as? String ?? "tun",
                            options: [("tun", model.t("vpn")), ("proxy", model.t("proxy"))]
                        ) { model.set("mode", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("log"),
                            icon: "text.alignleft",
                            value: model.settings["loglevel"] as? String ?? "none",
                            options: [
                                ("none", model.t("logNone")),
                                ("error", model.t("logError")),
                                ("warning", model.t("logWarning")),
                                ("info", model.t("logInfo")),
                                ("debug", model.t("logDebug"))
                            ]
                        ) { model.set("loglevel", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("theme"),
                            icon: "circle.lefthalf.filled",
                            value: model.settings["theme"] as? String ?? "dark",
                            options: [
                                ("dark", model.t("themeDark")),
                                ("light", model.t("themeLight")),
                                ("system", model.t("themeSystem"))
                            ]
                        ) { model.set("theme", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("glassy"), isOn: model.settings["glassy"] as? Bool ?? false) { model.set("glassy", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("connectButtonSize"),
                            icon: "circle",
                            value: model.settings["connect_button_size"] as? String ?? "medium",
                            options: [
                                ("small", model.t("sizeSmall")),
                                ("medium", model.t("sizeMedium")),
                                ("large", model.t("sizeLarge"))
                            ]
                        ) { model.set("connect_button_size", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("appIcon"),
                            icon: "app",
                            value: model.settings["app_icon"] as? String ?? "default",
                            options: AppIconStore.options.map { ($0.0, model.t($0.1)) }
                        ) { model.set("app_icon", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("legacySlider"), isOn: model.settings["legacy_slider"] as? Bool ?? false) { model.set("legacy_slider", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("fabFixed"), isOn: model.settings["fab_fixed"] as? Bool ?? false) { model.set("fab_fixed", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("fabHomeOnly"), isOn: model.settings["fab_home_only"] as? Bool ?? false) { model.set("fab_home_only", $0) }
                        SettingsDivider()
                        SettingsNavRow(icon: "arrow.counterclockwise", title: model.t("resetAppearance"), chevron: false) {
                            model.set("theme", "dark")
                            model.set("glassy", false)
                            model.set("connect_button_size", "medium")
                            model.set("app_icon", "default")
                            model.set("legacy_slider", false)
                            model.set("fab_fixed", false)
                            model.set("fab_home_only", false)
                            model.showToast(model.t("saved"), tone: .success)
                        }
                    }
                    SettingsCard {
                        SettingsToggleRow(
                            title: model.t("menuBar"),
                            hint: model.t("menuBarHint"),
                            isOn: model.settings["menu_bar"] as? Bool ?? true
                        ) { model.set("menu_bar", $0) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("hideDockIcon"),
                            hint: model.t("hideDockHint"),
                            isOn: model.settings["hide_dock_icon"] as? Bool ?? false
                        ) {
                            guard model.settings["menu_bar"] as? Bool ?? true else { return }
                            model.set("hide_dock_icon", $0)
                        }
                        .opacity((model.settings["menu_bar"] as? Bool ?? true) ? 1 : 0.45)
                        .allowsHitTesting(model.settings["menu_bar"] as? Bool ?? true)
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("autoCheckUpdates"),
                            hint: model.t("autoCheckUpdatesHint"),
                            isOn: model.settings["app_update_check"] as? Bool ?? true
                        ) { model.set("app_update_check", $0) }
                        SettingsDivider()
                        SettingsNavRow(icon: "arrow.down.circle", title: model.t("checkForUpdates"), chevron: false) {
                            AppUpdater.shared.check(interactive: true)
                        }
                    }
                    SettingsSectionLabel(text: model.t("notificationsSection"))
                    SettingsCard {
                        SettingsToggleRow(
                            title: model.t("notifyDisconnect"),
                            hint: model.t("notifyDisconnectHint"),
                            isOn: model.settings["notify_disconnect"] as? Bool ?? true
                        ) { model.set("notify_disconnect", $0) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("notifyErrors"),
                            hint: model.t("notifyErrorsHint"),
                            isOn: model.settings["notify_errors"] as? Bool ?? true
                        ) { model.set("notify_errors", $0) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("notifySubscription"),
                            hint: model.t("notifySubscriptionHint"),
                            isOn: model.settings["notify_subscription"] as? Bool ?? true
                        ) { model.set("notify_subscription", $0) }
                    }
                    SettingsCard {
                        SettingsToggleRow(title: model.t("insecure"), isOn: model.settings["allow_insecure"] as? Bool ?? false) { model.set("allow_insecure", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("ipv6"), isOn: model.settings["prefer_ipv6"] as? Bool ?? false) { model.set("prefer_ipv6", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("sleep"), hint: model.t("sleepSub"), isOn: model.settings["stop_on_sleep"] as? Bool ?? true) { model.set("stop_on_sleep", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("persistReload"), hint: model.t("persistReloadHint"), isOn: model.settings["persist_tunnel"] as? Bool ?? false) { model.set("persist_tunnel", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("reconnectWake"), hint: model.t("reconnectWakeHint"), isOn: model.settings["reconnect_after_wake"] as? Bool ?? false) { model.set("reconnect_after_wake", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: model.t("autoReconnect"), hint: model.t("autoReconnectHint"), isOn: model.settings["auto_reconnect"] as? Bool ?? true) { model.set("auto_reconnect", $0) }
                        SettingsDivider()
                        SettingsNavRow(icon: "number.square", title: model.t("deviceId"), value: String((model.settings["hwid"] as? String ?? "").prefix(10)), chevron: false) {
                            ShareKit.copy(model.settings["hwid"] as? String ?? "")
                            model.showToast(model.t("copied"), tone: .success)
                        }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("sendHwid"),
                            hint: model.t("sendHwidHint"),
                            isOn: model.settings["send_hwid"] as? Bool ?? false
                        ) { model.set("send_hwid", $0) }
                        SettingsDivider()
                        SettingsToggleRow(title: "Mux", isOn: model.settings["mux_enabled"] as? Bool ?? false) { model.set("mux_enabled", $0) }
                        if model.settings["mux_enabled"] as? Bool == true {
                            SettingsDivider()
                            VStack(alignment: .leading, spacing: 12) {
                                V2Field(label: model.t("muxConcurrency"), placeholder: "8", text: $muxConcurrency, latin: true, icon: "number")
                                SheetActionButton(title: model.t("save"), primary: true, icon: "checkmark") {
                                    if let v = Int(muxConcurrency) { model.set("mux_concurrency", v) }
                                    model.showToast(model.t("saved"), tone: .success)
                                }
                                .padding(.top, 4)
                            }
                            .padding(14)
                        }
                    }
                    .onAppear {
                        muxConcurrency = String(model.settings["mux_concurrency"] as? Int ?? Int(model.settings["mux_concurrency"] as? Double ?? 8))
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    SettingsSectionLabel(text: model.t("configs"))
                    SettingsCard {
                        SettingsToggleRow(
                            title: model.t("subAutoUpdate"),
                            hint: model.t("subLastUpdate"),
                            isOn: model.settings["sub_auto_update"] as? Bool ?? false
                        ) { model.set("sub_auto_update", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("subAutoInterval"),
                            icon: "clock",
                            value: String(model.settings["sub_auto_interval_hours"] as? Int ?? Int(model.settings["sub_auto_interval_hours"] as? Double ?? 24)),
                            options: [("6", "6"), ("12", "12"), ("24", "24"), ("48", "48"), ("72", "72")]
                        ) { model.set("sub_auto_interval_hours", Int($0) ?? 24) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("throughputTest"),
                            hint: model.t("benchHint"),
                            isOn: model.settings["throughput_test"] as? Bool ?? false
                        ) { model.set("throughput_test", $0) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("autoConnectBest"),
                            hint: model.t("autoConnectBestHint"),
                            isOn: model.settings["auto_connect_best"] as? Bool ?? false
                        ) { model.set("auto_connect_best", $0) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("smartConnect"),
                            hint: model.t("smartConnectHint"),
                            isOn: model.settings["smart_connect"] as? Bool ?? false
                        ) { model.set("smart_connect", $0) }
                        SettingsDivider()
                        SettingsToggleRow(
                            title: model.t("smartHistory"),
                            hint: model.t("smartHistoryHint"),
                            isOn: model.settings["smart_use_history"] as? Bool ?? true
                        ) { model.set("smart_use_history", $0) }
                        SettingsDivider()
                        SettingsSelectRow(
                            title: model.t("smartStrategy"),
                            icon: "flag.checkered",
                            value: model.settings["smart_strategy"] as? String ?? "winner",
                            options: [
                                ("winner", model.t("smartWinner")),
                                ("urltest", model.t("smartUrltest"))
                            ]
                        ) { model.set("smart_strategy", $0) }
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    SettingsSectionLabel(text: model.t("networkSection"))
                    SettingsCard {
                        SettingsNavRow(icon: "arrow.triangle.branch", title: model.t("routing"), action: { model.push("routing") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "server.rack", title: model.t("dns"), action: { model.push("dns") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "cloud.fill", title: model.t("warpTitle"), value: (model.settings["warp_chain"] as? Bool ?? false) ? model.t("warpChain") : "", action: { model.push("warp") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "antenna.radiowaves.left.and.right", title: model.t("inbounds"), action: { model.push("network_settings") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(
                            icon: "gauge.with.dots.needle.67percent",
                            title: model.t("speedTestSettings"),
                            value: speedMethodLabel,
                            action: { model.push("speed_settings") }
                        )
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "bolt.horizontal.circle", title: model.t("onDemandTitle"), action: { model.push("on_demand") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "point.3.connected.trianglepath.dotted", title: model.t("clashApi"), action: { model.push("clash_status") })
                        SettingsDivider(inset: 58)
                        SettingsNavRow(icon: "square.stack.3d.up.fill", title: model.t("apps"), value: appsModeLabel, action: { model.push("apps") })
                        SettingsDivider(inset: 58)
                        SettingsToggleRow(title: model.t("proxy"), isOn: model.settings["apply_system_proxy"] as? Bool ?? true) { model.set("apply_system_proxy", $0) }
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    SettingsSectionLabel(text: model.t("advancedTitle"))
                    SettingsCard {
                        SettingsNavRow(icon: "slider.horizontal.3", title: model.t("advancedTitle"), action: { model.push("advanced") })
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    SettingsSectionLabel(text: model.t("dataSection"))
                    SettingsCard {
                    SettingsNavRow(icon: "clock.arrow.circlepath", title: model.t("backup"), action: { model.push("backup_settings") })
                    SettingsDivider(inset: 58)
                    SettingsNavRow(icon: "arrow.counterclockwise", title: model.t("reset"), tint: Color(red: 1, green: 0.72, blue: 0.38), chevron: false) {
                        guard confirmDestructive(model.t("reset"), model.t("confirmReset")) else { return }
                        _ = model.call("reset")
                        model.refresh()
                    }
                    SettingsDivider(inset: 58)
                    SettingsNavRow(icon: "trash", title: model.t("erase"), tint: Color(red: 1, green: 0.36, blue: 0.45), chevron: false) {
                        guard confirmDestructive(model.t("erase"), model.t("confirmErase")) else { return }
                        _ = model.call("erase")
                        model.refresh()
                    }
                    SettingsDivider(inset: 58)
                    SettingsNavRow(icon: "wrench.and.screwdriver", title: model.t("more"), action: { model.push("more") })
                    SettingsDivider(inset: 58)
                    SettingsNavRow(icon: "doc.text", title: model.t("logs"), action: { model.push("logs") })
                    SettingsDivider(inset: 58)
                    SettingsNavRow(icon: "stethoscope", title: model.t("diagnostics"), action: { model.push("diagnostics") })
                    SettingsDivider(inset: 58)
                    SettingsNavRow(icon: "info.circle", title: model.t("about"), action: { model.push("about") })
                    }
                }
            }
            .padding(.horizontal, PageLayout.horizontal)
            .padding(.bottom, PageLayout.bottom + PageLayout.tabBarClearance)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollIndicators(.hidden)
        .contentMargins(.trailing, 0, for: .scrollIndicators)
        .background(HairlineScrollInstaller())
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    func confirmDestructive(_ title: String, _ body: String) -> Bool {
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = title
        alert.informativeText = body
        alert.addButton(withTitle: title).hasDestructiveAction = true
        alert.addButton(withTitle: model.t("cancel")).keyEquivalent = "\u{1b}"
        return alert.runModal() == .alertFirstButtonReturn
    }

    var appsModeLabel: String {
        switch model.settings["per_app_mode"] as? String ?? "off" {
        case "include": return model.t("appsOnly")
        case "exclude": return model.t("appsExcept")
        default: return model.t("appsAll")
        }
    }

    var speedMethodLabel: String {
        switch model.settings["speed_mode"] as? String ?? "http" {
        case "tcp": return model.t("speedModeTcp")
        case "icmp": return model.t("speedModeIcmp")
        default: return model.t("speedModeHttp")
        }
    }
}
