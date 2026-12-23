import SwiftUI
import Combine
import AppKit

struct HomeView: View {
    @EnvironmentObject var model: Model
    var isActive = true

    var body: some View {
        if isActive {
            HomeViewBody()
        } else {
            Color.clear
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

struct HomeViewBody: View {
    @EnvironmentObject var model: Model
    @EnvironmentObject var liveRuntime: LiveRuntime

    var body: some View {
        let runtime = liveRuntime.values.isEmpty ? model.runtime : liveRuntime.values
        let connected = runtime["connected"] as? Bool ?? false
        let phase = runtime["phase"] as? String ?? "idle"
        let connecting = phase == "connecting"
        VStack(alignment: .leading, spacing: 0) {
            PageHeader(title: model.t("app"), subtitle: selectedName, caption: ssidCaption)
            UpdateBanner()
            if let error = runtime["error"] as? String, !error.isEmpty {
                Mix(text: error, size: 13, color: Color(red: 1, green: 0.36, blue: 0.45))
                    .padding(.top, 8)
                    .lineLimit(2)
            }
            ForEach(MovedPorts.lines(runtime, text: { model.t($0, vars: $1) }), id: \.self) { line in
                Mix(text: line, size: 12, color: C.muted)
                    .padding(.top, 6)
                    .lineLimit(3)
            }

            Spacer(minLength: 6)

            VStack(spacing: 8) {
                if connected {
                    ConnectionTimer(connectedAt: jsonUInt(runtime["connected_at"]))
                }
                if model.settings["legacy_slider"] as? Bool == true {
                    ConnectSlider(
                        connected: connected,
                        connecting: connecting,
                        action: {
                            if connected { model.disconnectTunnel() }
                            else { model.connectTunnel() }
                        }
                    )
                    .frame(height: 56)
                    .padding(.horizontal, 8)
                } else {
                    PowerConnectButton(
                        connected: connected,
                        connecting: connecting,
                        action: {
                            if connected { model.disconnectTunnel() }
                            else { model.connectTunnel() }
                        }
                    )
                }
            }
            .frame(maxWidth: .infinity)

            Spacer(minLength: 6)

            smartConnectRow
                .padding(.bottom, 10)

            if let profile = model.selectedProfile {
                SelectedConfigCard(profile: profile)
                    .padding(.bottom, 10)
            }

            HomeStatsGrid(
                memory: homeMemoryLabel(runtime: runtime),
                upload: homeTrafficSpeed(runtime: runtime, kind: .upload),
                uploadTotal: homeTrafficTotal(runtime: runtime, kind: .upload),
                download: homeTrafficSpeed(runtime: runtime, kind: .download),
                downloadTotal: homeTrafficTotal(runtime: runtime, kind: .download)
            )
        }
        .padding(.horizontal, PageLayout.horizontal)
        .padding(.bottom, PageLayout.bottom + PageLayout.tabBarClearance)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    private enum HomeTrafficKind { case upload, download }

    private func homeMemoryLabel(runtime: [String: Any]) -> String {
        let bytes = jsonInt(runtime["memory"])
        return bytes > 0 ? amount(bytes) : model.t("zero")
    }

    private func homeTrafficSpeed(runtime: [String: Any], kind: HomeTrafficKind) -> String {
        let speed = kind == .upload ? jsonInt(runtime["upload_speed"]) : jsonInt(runtime["download_speed"])
        return formatBps(speed)
    }

    private func homeTrafficTotal(runtime: [String: Any], kind: HomeTrafficKind) -> String {
        let key = kind == .upload ? "upload_total" : "download_total"
        return formatBytes(jsonUInt(runtime[key]))
    }

    private var smartConnectRow: some View {
        HStack(spacing: 6) {
            Mix(text: model.t("smartConnect"), size: 13, weight: .medium)
            InfoTip(text: model.t("smartConnectHint"))
            Spacer(minLength: 8)
            SoftSwitch(
                isOn: Binding(
                    get: { model.settings["smart_connect"] as? Bool ?? false },
                    set: { model.set("smart_connect", $0) }
                )
            )
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background {
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(C.cardElevated)
        }
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(C.line, lineWidth: 1)
        )
    }

    var selectedName: String {
        model.selectedProfile?["remark"] as? String ?? model.t("none")
    }

    private var ssidCaption: String? {
        let runtime = liveRuntime.values.isEmpty ? model.runtime : liveRuntime.values
        guard let ssid = runtime["ssid"] as? String, !ssid.isEmpty else { return nil }
        return "\(model.t("ssid")): \(ssid)"
    }

    func amount(_ bytes: Int) -> String {
        bytes <= 0 ? model.t("zero") : ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .binary)
    }
}

struct HomeStatsGrid: View {
    @EnvironmentObject var model: Model
    var memory: String
    var upload: String
    var uploadTotal: String
    var download: String
    var downloadTotal: String

    var body: some View {
        HStack(spacing: 0) {
            HomeStatTile(icon: "memorychip", title: model.t("memory"), value: memory, accent: C.cyan)
            statsDivider
            HomeStatTile(
                icon: "arrow.up",
                title: model.t("upload"),
                value: upload,
                detail: uploadTotal,
                accent: C.speedUp
            )
            statsDivider
            HomeStatTile(
                icon: "arrow.down",
                title: model.t("download"),
                value: download,
                detail: downloadTotal,
                accent: C.speedDown
            )
        }
        .padding(.vertical, 10)
        .background {
            ZStack {
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .fill(C.cardElevated)
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .fill(
                        LinearGradient(
                            colors: [C.shine, Color.clear],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
            }
        }
        .overlay(
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .stroke(C.line, lineWidth: 1)
        )
    }

    private var statsDivider: some View {
        Rectangle()
            .fill(C.line)
            .frame(width: 1, height: 62)
    }
}

struct HomeStatTile: View {
    @Environment(\.themeLight) private var themeLight
    var icon: String
    var title: String
    var value: String
    var detail: String? = nil
    var accent: Color

    private var metric: (number: String, unit: String?) {
        guard let space = value.lastIndex(of: " ") else { return (value, nil) }
        let unit = String(value[value.index(after: space)...])
        return (String(value[..<space]), unit.isEmpty ? nil : unit)
    }

    var body: some View {
        let _ = themeLight
        VStack(spacing: 6) {
            Capsule()
                .fill(accent)
                .frame(width: 14, height: 3)
            HStack(alignment: .firstTextBaseline, spacing: 3) {
                Text(metric.number)
                    .font(.custom("Inter", size: 17).weight(.bold))
                    .monospacedDigit()
                    .foregroundStyle(C.text)
                    .lineLimit(1)
                    .minimumScaleFactor(0.65)
                if let unit = metric.unit {
                    Text(unit)
                        .font(.custom("Inter", size: 10).weight(.semibold))
                        .foregroundStyle(C.muted)
                        .lineLimit(1)
                }
            }
            Group {
                if let detail {
                    Text(detail)
                        .font(.custom("Inter", size: 11).weight(.medium))
                        .monospacedDigit()
                        .foregroundStyle(accent.opacity(0.9))
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                } else {
                    Color.clear.frame(height: 13)
                }
            }
            .frame(height: 13)
            HStack(spacing: 4) {
                Image(systemName: icon)
                    .font(.system(size: 9, weight: .bold))
                    .foregroundStyle(accent)
                Mix(text: title, size: 10, weight: .medium, color: C.muted)
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
            }
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(detail.map { "\(title) \(value), \($0)" } ?? "\(title) \(value)")
    }
}

struct ConnectionTimer: View {
    @Environment(\.themeLight) private var themeLight
    /// Unix seconds from core (`runtime.connected_at`), set at connect / mark_connected.
    var connectedAt: UInt64

    var body: some View {
        let _ = themeLight
        // TimelineView, not `onReceive(Timer.publish(...))`: Home redraws on every runtime
        // update (about once a second), and a timer publisher made in `body` restarts on each
        // redraw before it fires, so the clock froze for many seconds at a time.
        TimelineView(.periodic(from: .now, by: 1)) { context in
            let elapsed = connectedAt > 0
                ? max(0, context.date.timeIntervalSince1970 - Double(connectedAt))
                : 0
            Text(formatElapsed(elapsed))
                .font(.custom("Inter", size: 24).weight(.bold))
                .monospacedDigit()
                .foregroundStyle(C.text)
        }
    }

    private func formatElapsed(_ t: TimeInterval) -> String {
        let s = max(0, Int(t))
        let h = s / 3600
        let m = (s % 3600) / 60
        let sec = s % 60
        return String(format: "%02d:%02d:%02d", h, m, sec)
    }
}

struct ConnectSlider: View {
    @EnvironmentObject var model: Model
    var connected: Bool
    var connecting: Bool
    var action: () -> Void
    @State private var drag: CGFloat = 0

    var body: some View {
        GeometryReader { geo in
            let travel = max(geo.size.width - 52, 1)
            ZStack(alignment: .leading) {
                Capsule()
                    .fill(connected ? C.lime.opacity(0.22) : C.fieldFill)
                Mix(
                    text: connecting ? model.t("connecting") : (connected ? model.t("slideOff") : model.t("slideOn")),
                    size: 13,
                    weight: .semibold,
                    color: C.muted
                )
                .frame(maxWidth: .infinity)
                Circle()
                    .fill(LinearGradient(colors: connected ? [C.lime, C.accent] : [C.cyan, C.accent], startPoint: .topLeading, endPoint: .bottomTrailing))
                    .frame(width: 44, height: 44)
                    .overlay(Image(systemName: "power").font(.system(size: 16, weight: .bold)).foregroundStyle(.white))
                    .offset(x: 6 + drag)
                    .gesture(
                        DragGesture()
                            .onChanged { value in
                                drag = min(max(0, value.translation.width), travel)
                            }
                            .onEnded { _ in
                                if drag > travel * 0.72 && !connecting { action() }
                                drag = 0
                            }
                    )
            }
        }
        .disabled(connecting)
        .animation(.easeOut(duration: 0.18), value: drag)
    }
}

struct PowerConnectButton: View {
    @EnvironmentObject var model: Model
    @Environment(\.themeLight) private var themeLight
    var connected: Bool
    var connecting: Bool
    var compact = false
    /// Inline power control for the configs floating dock (matches left column height).
    var dock = false
    /// Fixed connect button docked next to the tab bar: as tall as the bar, no halo rings.
    var tabBar = false
    var action: () -> Void

    private var diameter: CGFloat {
        if dock { return 34 }
        if tabBar { return 60 }
        if compact { return 58 }
        switch model.settings["connect_button_size"] as? String ?? "medium" {
        case "small": return 86
        case "large": return 132
        default: return 108
        }
    }
    private var iconSize: CGFloat {
        if dock { return 14 }
        if tabBar { return 20 }
        if compact { return 22 }
        return 32
    }
    private var ringCount: Int { dock || tabBar ? 0 : 3 }
    private var ringStep: CGFloat { dock ? 0 : (compact ? 14 : 16) }

    var body: some View {
        Button(action: action) {
            VStack(spacing: (compact || dock || tabBar) ? 0 : 10) {
                ZStack {
                    ForEach(0..<ringCount, id: \.self) { ring in
                        Circle()
                            .stroke(
                                (connected ? C.lime : C.muted).opacity(0.22 - Double(ring) * 0.06),
                                lineWidth: 1
                            )
                            .frame(
                                width: diameter + CGFloat(ring + 1) * ringStep,
                                height: diameter + CGFloat(ring + 1) * ringStep
                            )
                    }
                    Circle()
                        .fill(
                            RadialGradient(
                                colors: connected
                                    ? [C.accent, C.accentDeep]
                                    : [C.powerOffTop, C.powerOffBottom],
                                center: .center,
                                startRadius: 2,
                                endRadius: diameter * 0.55
                            )
                        )
                        .frame(width: diameter, height: diameter)
                        .shadow(color: connected ? C.lime.opacity(dock ? 0.35 : 0.55) : .clear, radius: dock ? 4 : (compact || tabBar ? 8 : 22))
                        .shadow(color: tabBar && !connected ? .black.opacity(C.light ? 0.10 : 0.28) : .clear, radius: 16, y: 6)
                        .overlay(
                            Circle()
                                .stroke(
                                    (connected ? C.lime : C.overlay).opacity(dock ? 0.35 : (connected ? 0.25 : 0.08)),
                                    lineWidth: dock ? 1 : 1
                                )
                        )
                    if connecting {
                        ProgressView()
                            .controlSize(dock ? .mini : (compact ? .small : .regular))
                            .scaleEffect(dock ? 0.65 : 1)
                            .tint(connected || !themeLight ? .white : C.text)
                    } else {
                        Image(systemName: "power")
                            .font(.system(size: iconSize, weight: .bold))
                            .foregroundStyle(connected || !themeLight ? .white : C.text)
                    }
                }
                .frame(width: dock || tabBar ? diameter : nil, height: dock || tabBar ? diameter : nil)
                if !compact && !dock && !tabBar {
                    Mix(
                        text: connecting
                            ? model.t("connecting")
                            : (connected ? model.t("disconnect") : model.t("connect")),
                        size: 15,
                        weight: .semibold,
                        color: connected ? C.lime : C.muted
                    )
                }
            }
        }
        .buttonStyle(.plain)
        .disabled(connecting)
        .animation(.easeOut(duration: 0.2), value: connected)
    }
}

struct SpeedUnitSwitch: View {
    @Binding var useMegabit: Bool
    var mbps: String
    var mBps: String
    var toggleLabel: String
    var mbpsHelp: String
    var mBpsHelp: String
    @Namespace private var unitNS

    var body: some View {
        HStack(spacing: 0) {
            chip(mbps, icon: "antenna.radiowaves.left.and.right", megabit: true, help: mbpsHelp)
            chip(mBps, icon: "arrow.down.circle", megabit: false, help: mBpsHelp)
        }
        .padding(3)
        .background(C.fieldFill)
        .clipShape(Capsule())
        .overlay(
            Capsule()
                .strokeBorder(C.line, lineWidth: 1)
        )
        .fixedSize(horizontal: true, vertical: false)
        .layoutPriority(0)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(toggleLabel)
        .accessibilityValue(useMegabit ? mbps : mBps)
    }

    private func chip(_ title: String, icon: String, megabit: Bool, help: String) -> some View {
        let on = useMegabit == megabit
        return Button {
            withAnimation(.easeOut(duration: 0.16)) { useMegabit = megabit }
        } label: {
            HStack(spacing: 5) {
                Image(systemName: icon)
                    .font(.system(size: 10, weight: .bold))
                Text(title)
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
            }
            .foregroundStyle(on ? C.onAccent : C.muted)
            .padding(.horizontal, 9)
            .frame(height: 28)
            .background {
                if on {
                    Capsule()
                        .fill(LinearGradient(colors: [C.cyan, C.accent], startPoint: .topLeading, endPoint: .bottomTrailing))
                        .matchedGeometryEffect(id: "unitThumb", in: unitNS)
                        .shadow(color: C.cyan.opacity(0.28), radius: 6, y: 1)
                }
            }
            .contentShape(Capsule())
        }
        .buttonStyle(QuietPressStyle())
        .help(help)
        .accessibilityLabel("\(title). \(help)")
        .accessibilityAddTraits(on ? .isSelected : AccessibilityTraits())
    }
}
