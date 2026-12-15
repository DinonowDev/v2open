import Combine
import Foundation
import SwiftUI

struct PendingLock: Equatable {
    var kind: String
    var payload: String
}

@MainActor
final class Model: ObservableObject {
    let liveRuntime = LiveRuntime()
    @Published var state: [String: Any] = [:]
    @Published var page = "home"
    @Published var stack: [String] = []
    @Published var draft: [String: Any] = [:]
    @Published var toast: AppToastItem?
    /// Number of bottom sheets on screen; the tab bar hides while any is open.
    @Published var openSheets = 0
    private var toastAction: (() -> Void)?
    @Published var pingingIds: Set<String> = []
    @Published var about: [String: Any] = [:]
    @Published var pendingNote: String?
    @Published var pendingLock: PendingLock?
    @Published private(set) var connectBusy = false
    /// Debounced `reload_routing` after App tunnel edits while connected.
    private var routingReloadTask: Task<Void, Never>?

    private var booted = false
    private var pingLoopTask: Task<Void, Never>?
    private let tickActivity = TickActivity()
    private var tickTimer: AnyCancellable?
    private var tickInFlight = false
    private var lastSessionTick = Date.distantPast
    private var connectionMonitor: ConnectionMonitor?
    private var autoPinging = false
    private var refreshQueued = false
    private var lastAutoPing: Date?
    private static let sessionTickInterval: TimeInterval = 1
    private static let idleTickInterval: TimeInterval = 4

    @Published var systemLight = false

    var language: String { settings["language"] as? String ?? "en" }
    var fa: Bool { language == "fa" }
    var rtl: Bool { language == "fa" || language == "ar" }
    var themeLight: Bool {
        switch settings["theme"] as? String ?? "dark" {
        case "light": return true
        case "system": return systemLight
        default: return false
        }
    }
    var glassy: Bool { settings["glassy"] as? Bool == true }
    var settings: [String: Any] { state["settings"] as? [String: Any] ?? [:] }
    var groups: [[String: Any]] { state["groups"] as? [[String: Any]] ?? [] }
    var routes: [[String: Any]] { state["routes"] as? [[String: Any]] ?? [] }
    var routeSets: [[String: Any]] { state["route_sets"] as? [[String: Any]] ?? [] }
    var geoAssets: [[String: Any]] { state["geo_assets"] as? [[String: Any]] ?? [] }
    var backups: [[String: Any]] { state["backups"] as? [[String: Any]] ?? [] }
    var runtime: [String: Any] {
        if !liveRuntime.values.isEmpty { return liveRuntime.values }
        return state["runtime"] as? [String: Any] ?? [:]
    }

    func t(_ key: String) -> String {
        LocaleStore.string(key, language: language)
    }

    func t(_ key: String, vars: [String: String]) -> String {
        var text = t(key)
        for (name, value) in vars {
            text = text.replacingOccurrences(of: "{\(name)}", with: value)
        }
        return text
    }

    func showToast(
        _ text: String,
        tone: ToastTone = .info,
        actionTitle: String? = nil,
        action: (() -> Void)? = nil
    ) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        toastAction = action
        let item = AppToastItem(text: trimmed, tone: tone, actionTitle: action == nil ? actionTitle : (actionTitle ?? t("undo")))
        toast = item
        let token = item.id
        let dwell: UInt64 = action == nil ? 2_400_000_000 : 8_000_000_000
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: dwell)
            if toast?.id == token {
                toast = nil
                toastAction = nil
            }
        }
    }

    func runToastAction() {
        let action = toastAction
        toastAction = nil
        toast = nil
        action?()
    }

    func boot() {
        guard !booted else { return }
        booted = true
        let support = UISnapshot.dataDir ?? FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/V2Open", isDirectory: true)
        try? FileManager.default.createDirectory(at: support, withIntermediateDirectories: true)
        let rules = support.appendingPathComponent("rulesets")
        let bundled = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/sing-box")
        let bin = bundled.path
        let code: Int32 = support.path.withCString { d in
            bin.withCString { b in
                rules.path.withCString { r in v2_init(d, b, r) }
            }
        }
        if code != 0 { DevLog.error("boot", "init failed: \(code)") }
        if UISnapshot.active {
            // Automated UI check: render only, no locks, schedulers, updaters or network.
            refresh()
            Task { await UISnapshot.run(self) }
            return
        }
        UILock.acquire()
        systemLight = NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .aqua
        DistributedNotificationCenter.default().addObserver(forName: Notification.Name("AppleInterfaceThemeChangedNotification"), object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in
                self?.systemLight = NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .aqua
            }
        }
        refresh()
        // A crash or force quit while connected can leave the system proxy on a dead port or the
        // kill switch blocking all traffic; the core undoes that when no session is running.
        Task { _ = await callAsync("recover") }
        refreshSubscriptionGroupsOnLaunch()
        refreshAbout()
        AppIconStore.apply(settings["app_icon"] as? String ?? "default")
        LogClassifier.shared.prepare()
        syncBackgroundScheduler()
        armSystemOnDemand()
        startAutoPing()
        NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.pingOnOpen() }
        }
        MenuBarCenter.shared.attach(self)
        AppUpdater.shared.onToast = { [weak self] message, tone in
            self?.showToast(message, tone: tone)
        }
        AppUpdater.shared.start(auto: settings["app_update_check"] as? Bool ?? true)
        AppNotifications.prepare()
        connectionMonitor = ConnectionMonitor(model: self)
        NotificationCenter.default.addObserver(
            forName: .v2openTunnelDropped,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                self?.connectionMonitor?.tunnelDroppedExternally()
            }
        }
        tickActivity.start { [weak self] in
            Task { await self?.performTick() }
        }
        tickTimer = Timer.publish(every: Self.sessionTickInterval, on: .main, in: .common)
            .autoconnect()
            .sink { [weak self] _ in
                Task { await self?.sessionTickIfDue() }
            }
        DevLog.event("boot", "ready")
    }

    func call(_ method: String, _ args: [String: Any] = [:]) -> [String: Any] {
        v2RPC(method: method, args: args)
    }

    /// Same as `call`, but off the main thread. Use it for anything that may be slow (runs
    /// shell commands, engine binaries or network) so the window keeps drawing meanwhile.
    nonisolated func callAsync(_ method: String, _ args: [String: Any] = [:]) async -> [String: Any] {
        let payload = (try? JSONSerialization.data(withJSONObject: args)) ?? Data("{}".utf8)
        return await Task.detached(priority: .userInitiated) {
            let decoded = (try? JSONSerialization.jsonObject(with: payload) as? [String: Any]) ?? [:]
            return v2RPC(method: method, args: decoded)
        }.value
    }

    private var needsLiveRuntime: Bool {
        guard runtime["connected"] as? Bool == true else { return false }
        if current == "home" { return true }
        if current == "configs", selectedProfile != nil { return true }
        return false
    }

    private func sessionTickIfDue() async {
        let interval = needsLiveRuntime ? Self.sessionTickInterval : Self.idleTickInterval
        let now = Date()
        guard now.timeIntervalSince(lastSessionTick) >= interval - 0.05 else { return }
        lastSessionTick = now
        await performTick()
    }

    func performTick() async {
        guard !tickInFlight else { return }
        tickInFlight = true
        defer { tickInFlight = false }

        let wasConnected = runtime["connected"] as? Bool == true
        let response = await Task.detached(priority: .utility) {
            v2RPC(method: "tick")
        }.value

        if let data = response["data"] as? [String: Any] {
            applyTickPayload(data)
        }
        connectionMonitor?.afterTick(wasConnected: wasConnected)
        if settings["icloud"] as? Bool == true { CloudSync.shared.kick() }
    }

    private func applyTickPayload(_ data: [String: Any]) {
        let newRuntime = data["runtime"] as? [String: Any] ?? [:]
        liveRuntime.replaceIfChanged(newRuntime)

        var incoming = data
        incoming.removeValue(forKey: "runtime")
        var current = state
        current.removeValue(forKey: "runtime")
        guard !NSDictionary(dictionary: current).isEqual(to: incoming) else { return }

        var merged = state
        for (key, value) in incoming {
            merged[key] = value
        }
        merged["runtime"] = newRuntime
        state = merged
    }

    private func setStateIfChanged(_ newState: [String: Any]) {
        if let runtime = newState["runtime"] as? [String: Any] {
            liveRuntime.replaceIfChanged(runtime)
        }
        guard !NSDictionary(dictionary: state).isEqual(to: newState) else { return }
        state = newState
    }

    func refresh() {
        // `connect` holds the core lock for seconds (admin prompt, OpenVPN start): a synchronous
        // `state` then froze the window. Meanwhile read it in the background instead (coalesced).
        if connectBusy {
            refreshInBackground()
            return
        }
        let response = call("state")
        setStateIfChanged(response["data"] as? [String: Any] ?? [:])
    }

    private func refreshInBackground() {
        guard !refreshQueued else { return }
        refreshQueued = true
        Task { @MainActor in
            let response = await callAsync("state")
            refreshQueued = false
            setStateIfChanged(response["data"] as? [String: Any] ?? [:])
        }
    }

    private func refreshSubscriptionGroupsOnLaunch() {
        Task.detached(priority: .utility) { [weak self] in
            let response = v2RPC(method: "update_group")
            let ok = response["ok"] as? Bool != false
            let err = response["error"] as? String
            await MainActor.run { [weak self] in
                guard let self else { return }
                if ok {
                    self.mergeState(from: response)
                } else if let err, err != "no groups with an update url" {
                    DevLog.error("boot", "subscription refresh: \(err)")
                }
            }
        }
    }

    func mergeState(from response: [String: Any]) {
        if let data = response["data"] as? [String: Any] {
            if let note = data["import_note"] as? String {
                let trimmed = note.trimmingCharacters(in: .whitespacesAndNewlines)
                if !trimmed.isEmpty { pendingNote = trimmed }
            }
            setStateIfChanged(data)
        } else if response["ok"] as? Bool != false {
            refresh()
        }
    }

    func pingRPC(_ args: [String: Any], applyResponse: Bool = true) async -> String? {
        let response = await Task.detached(priority: .userInitiated) {
            v2RPC(method: "ping", args: args)
        }.value
        if applyResponse {
            mergeState(from: response)
        }
        guard response["ok"] as? Bool != false else {
            return response["error"] as? String ?? t("failed")
        }
        return nil
    }

    func allProfileIds() -> [String] {
        groups.flatMap { ($0["profiles"] as? [[String: Any]]) ?? [] }.compactMap { $0["id"] as? String }.filter { !$0.isEmpty }
    }

    func pingProfiles(_ ids: Set<String>, throughput: Bool, toast: Bool) async {
        let selected = settings["selected_id"] as? String ?? ""
        var ordered = allProfileIds().filter { ids.contains($0) && !pingingIds.contains($0) }
        if ordered.isEmpty { return }
        if !selected.isEmpty, let index = ordered.firstIndex(of: selected) {
            ordered.remove(at: index)
            ordered.insert(selected, at: 0)
        }
        if toast { showToast(t("pinging"), tone: .info) }
        var failed: String?
        let trackUI = toast
        for id in ordered {
            if Task.isCancelled { break }
            if trackUI { pingingIds.insert(id) }
            var args: [String: Any] = ["id": id]
            if throughput { args["throughput"] = true }
            if let err = await pingRPC(args, applyResponse: trackUI) { failed = err }
            if trackUI { pingingIds.remove(id) }
        }
        if !trackUI { refresh() }
        if toast {
            if let failed { showToast(failed, tone: .error) }
            else { showToast(t("pingDone"), tone: .success) }
        }
    }

    /// (Re)starts the quiet loop: one round now (every config, as soon as the app opens), then
    /// one a minute.
    private func startAutoPing() {
        pingLoopTask?.cancel()
        pingLoopTask = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                let started = Date()
                await self.autoPingRound()
                let elapsed = Date().timeIntervalSince(started)
                let wait = max(0, AutoPing.interval - elapsed)
                let ns = UInt64(wait * 1_000_000_000)
                if ns > 0 {
                    try? await Task.sleep(nanoseconds: ns)
                }
            }
        }
    }

    /// One `ping` for every config: the core probes them in parallel outside its lock and writes
    /// the library once (the quiet round used to ping one config at a time).
    private func autoPingRound() async {
        guard !autoPinging, pingingIds.isEmpty, !allProfileIds().isEmpty else { return }
        autoPinging = true
        lastAutoPing = Date()
        defer { autoPinging = false }
        let response = await callAsync("ping")
        if response["ok"] as? Bool != false { mergeState(from: response) } else { refresh() }
    }

    /// The app came to the front: ping every config again, unless the last round was moments ago.
    func pingOnOpen() {
        guard !UISnapshot.active, AutoPing.dueOnOpen(lastRound: lastAutoPing, now: Date()) else { return }
        startAutoPing()
    }

    @discardableResult
    func invoke(_ method: String, _ args: [String: Any] = [:]) -> String? {
        let response = call(method, args)
        guard response["ok"] as? Bool != false else {
            return response["error"] as? String ?? t("failed")
        }
        refresh()
        return nil
    }

    func set(_ key: String, _ value: Any) {
        _ = call("set", ["key": key, "value": value])
        refresh()
        if key == "app_icon" {
            AppIconStore.apply(value as? String ?? "default")
        }
        if key == "menu_bar", (value as? Bool) != true {
            _ = call("set", ["key": "hide_dock_icon", "value": false])
            refresh()
        }
        if key == "hide_dock_icon", (value as? Bool) == true, settings["menu_bar"] as? Bool == false {
            _ = call("set", ["key": "menu_bar", "value": true])
            refresh()
        }
        if key == "app_update_check" {
            AppUpdater.shared.setAutoCheck(value as? Bool ?? true)
        }
        if ["geo_auto_update", "on_demand", "persist_tunnel", "reconnect_after_wake", "on_demand_text", "sub_auto_update"].contains(key) {
            syncBackgroundScheduler()
            armSystemOnDemand()
        }
        if TunnelAppList.appliesLive(key) {
            scheduleRoutingReload()
        }
    }

    /// App tunnel edits (apps, browser site rules, mode) made while connected used to wait for the
    /// next connect. Apply them to the running tunnel instead: one `reload_routing` after the edits
    /// settle, off the main thread. When only a reconnect can apply them (Packet Tunnel extension,
    /// a tunnel started by an older build), reconnect.
    private func scheduleRoutingReload() {
        guard runtime["connected"] as? Bool == true else { return }
        routingReloadTask?.cancel()
        routingReloadTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 700_000_000)
            guard let self, !Task.isCancelled, !self.connectBusy, self.runtime["connected"] as? Bool == true else { return }
            let response = await self.callAsync("reload_routing")
            guard !Task.isCancelled else { return }
            if response["ok"] as? Bool == true {
                self.mergeState(from: response)
                self.showToast(self.t("coreReloaded"), tone: .success)
                return
            }
            let err = response["error"] as? String ?? self.t("failed")
            if err == "reload needs a reconnect" {
                self.reconnectTunnel()
            } else if err != "not connected" {
                DevLog.error("reload", err)
                self.showToast(err, tone: .error)
            }
        }
    }

    /// Connect again to the same config (or the same Smart group); `connect` replaces the running tunnel.
    private func reconnectTunnel() {
        let smart = runtime["smart"] as? Bool == true
        if smart {
            connectTunnel(id: "", groupId: settings["smart_group_id"] as? String ?? "", smart: true)
        } else {
            connectTunnel(smart: false)
        }
    }

    /// `about` runs the engine binaries for their versions; never block the window on it.
    func refreshAbout() {
        Task {
            let response = await callAsync("about")
            about = response["data"] as? [String: Any] ?? [:]
        }
    }

    func syncBackgroundScheduler() {
        BackgroundScheduler.installIfNeeded(
            geoAuto: settings["geo_auto_update"] as? Bool == true,
            onDemand: settings["on_demand"] as? Bool == true,
            persist: (settings["persist_tunnel"] as? Bool == true) || (settings["reconnect_after_wake"] as? Bool == true),
            groupAuto: settings["sub_auto_update"] as? Bool == true
        )
    }

    func armSystemOnDemand() {
        guard Self.hasPacketTunnelExtension else { return }
        TunnelManager.shared.armOnDemand(
            enabled: settings["on_demand"] as? Bool == true,
            rules: settings["on_demand_text"] as? String ?? ""
        )
    }

    func importFailure(_ err: String) -> String {
        switch err {
        case "wrong password": return t("wrongPassword")
        case "password required": return t("npvPasswordHint")
        case "recipient key required": return t("npvRecipient")
        case "could not read that config": return t("wrong")
        case "this group has no update url": return t("groupNoUpdateUrl")
        case "no groups with an update url": return t("noGroupUpdateUrl")
        case "cancelled": return ""
        default: return err
        }
    }

    func handleOpenURL(_ url: URL) {
        if url.isFileURL {
            guard let data = try? Data(contentsOf: url) else { return }
            if data.starts(with: [0x56, 0x32, 0x4F, 0x50, 0x45, 0x4E, 0x31]) || data.starts(with: [0x50, 0x4B]) || url.pathExtension.lowercased() == "v2box" {
                showToast(t("filePassword"), tone: .warning)
                push("backup_settings")
                return
            }
            if ConfigFileKind.isNpv(data, pathExtension: url.pathExtension) {
                importNpv(data, password: "")
                return
            }
            if var text = String(data: data, encoding: .utf8) {
                if OvpnFile.isOvpn(text, pathExtension: url.pathExtension) {
                    text = OvpnFile.inlined(text, url: url)
                }
                Task { @MainActor in
                    let response = await importConfirmingLibrary(["text": text])
                    if response["ok"] as? Bool == false {
                        showToast(importFailure(response["error"] as? String ?? t("failed")), tone: .error)
                    } else {
                        mergeState(from: response)
                        showImportedToast(response)
                    }
                }
            }
            return
        }
        var text = ImportURL.linkText(from: url)
        if url.scheme == "v2open", let items = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems {
            if let payload = items.first(where: { $0.name == "text" })?.value { text = payload }
        }
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, confirmLinkImport(text) else { return }
        Task { @MainActor in
            let response = await importConfirmingLibrary(["text": text])
            if response["ok"] as? Bool == false {
                let err = response["error"] as? String ?? ""
                if err == "password required" {
                    pendingLock = PendingLock(kind: "npv-text", payload: text)
                    go("configs")
                    return
                }
                showToast(importFailure(err), tone: .error)
            } else {
                mergeState(from: response)
                showImportedToast(response)
            }
        }
    }

    func importNpv(_ data: Data, password: String) {
        var args: [String: Any] = ["password": password]
        if let text = String(data: data, encoding: .utf8), ConfigFileKind.isNpvText(text) {
            args["text"] = text
        } else {
            args["data"] = data.base64EncodedString()
        }
        let response = call("import", args)
        if response["ok"] as? Bool == false {
            let err = response["error"] as? String ?? ""
            if err == "password required" {
                let payload = (args["text"] as? String) ?? (args["data"] as? String ?? "")
                pendingLock = PendingLock(kind: args["text"] != nil ? "npv-text" : "npv-data", payload: payload)
                go("configs")
                return
            }
            showToast(importFailure(err), tone: .error)
            return
        }
        mergeState(from: response)
        showToast(t("imported"), tone: .success)
    }

    func go(_ name: String) {
        page = name
        stack.removeAll()
    }

    func push(_ name: String) { stack.append(name) }
    func pop() { if !stack.isEmpty { stack.removeLast() } }
    var current: String { stack.last ?? page }

    func profile(id: String) -> [String: Any]? {
        guard !id.isEmpty else { return nil }
        for group in groups {
            for profile in group["profiles"] as? [[String: Any]] ?? [] {
                if profile["id"] as? String == id { return profile }
            }
        }
        return nil
    }

    var selectedProfile: [String: Any]? {
        profile(id: settings["selected_id"] as? String ?? "")
    }

    func profile(matchingRemark remark: String) -> [String: Any]? {
        guard !remark.isEmpty else { return nil }
        for group in groups {
            for profile in group["profiles"] as? [[String: Any]] ?? [] {
                if profile["remark"] as? String == remark { return profile }
            }
        }
        return nil
    }

    func activeConnectionProfile() -> [String: Any]? {
        if runtime["connected"] as? Bool == true,
           let remark = runtime["profile_name"] as? String,
           let match = profile(matchingRemark: remark) {
            return match
        }
        return selectedProfile
    }

    private static var hasPacketTunnelExtension: Bool {
        FileManager.default.fileExists(
            atPath: Bundle.main.bundleURL
                .appendingPathComponent("Contents/PlugIns/PacketTunnel.appex")
                .path
        )
    }

    func connectTunnel(id: String? = nil, groupId: String = "", smart: Bool? = nil) {
        guard !connectBusy else { return }
        var id = id ?? (settings["selected_id"] as? String ?? "")
        let smart = smart ?? (settings["smart_connect"] as? Bool == true)
        if !smart, settings["auto_connect_best"] as? Bool == true {
            let pick = call("pick_best")
            if pick["ok"] as? Bool != false, let best = (pick["data"] as? [String: Any])?["id"] as? String, !best.isEmpty {
                id = best
                refresh()
            }
        }
        if id.isEmpty, smart {
            id = firstProfileId(in: groupId)
        }
        if !smart, id.isEmpty {
            DevLog.error("connect", "no config selected")
            showToast(t("none"), tone: .warning)
            refresh()
            return
        }

        connectBusy = true
        showToast(smart ? t("smartConnectProgress") : t("connecting"), tone: .info)
        let connectId = id
        let useSmart = smart
        let gid = groupId
        Task { [weak self] in
            await self?.performConnect(id: connectId, groupId: gid, smart: useSmart)
        }
    }

    /// Per-app rules need sing-box to see which app opened each connection; inside the Packet Tunnel
    /// extension every connection belongs to the extension, so those rules could never match there.
    private var needsProcessRouting: Bool {
        TunnelAppList.needsProcessRouting(
            mode: settings["per_app_mode"] as? String ?? "off",
            text: settings["per_app_text"] as? String ?? ""
        )
    }

    private func performConnect(id: String, groupId: String, smart: Bool) async {
        defer { connectBusy = false }
        if needsProcessRouting, TunnelManager.shared.usingSystem {
            TunnelManager.shared.disconnect()
        }
        guard Self.hasPacketTunnelExtension, !needsProcessRouting else {
            let response = await Task.detached(priority: .userInitiated) {
                var args: [String: Any] = ["id": id, "smart": smart]
                if !groupId.isEmpty { args["group_id"] = groupId }
                return v2RPC(method: "connect", args: args)
            }.value
            applyConnectResponse(response, id: id, smart: smart, groupId: groupId)
            return
        }

        let persist = settings["persist_tunnel"] as? Bool == true
        var prepareArgs: [String: Any] = [
            "id": id,
            "smart": smart,
            "keep_alive": persist && TunnelManager.shared.usingSystem
        ]
        if !groupId.isEmpty { prepareArgs["group_id"] = groupId }

        let prepared = await Task.detached(priority: .userInitiated) {
            v2RPC(method: "prepare", args: prepareArgs)
        }.value

        let data = prepared["data"] as? [String: Any] ?? [:]
        let path = data["path"] as? String ?? ""
        guard (prepared["ok"] as? Bool) == true, !path.isEmpty else {
            if let err = prepared["error"] as? String, !err.isEmpty {
                DevLog.error("connect", "prepare: \(err)")
            }
            let response = await Task.detached(priority: .userInitiated) {
                var args: [String: Any] = ["id": id, "smart": smart]
                if !groupId.isEmpty { args["group_id"] = groupId }
                return v2RPC(method: "connect", args: args)
            }.value
            applyConnectResponse(response, id: id, smart: smart, groupId: groupId)
            return
        }

        let options = TunnelStartOptions(
            configPath: path,
            socksPort: data["socks_port"] as? Int ?? 10808,
            mtu: data["mtu"] as? Int ?? 1500,
            includeLocal: data["include_local"] as? Bool ?? false,
            includeAll: data["include_all_networks"] as? Bool ?? false,
            includeApns: data["include_apns"] as? Bool ?? false,
            killSwitch: data["kill_switch"] as? Bool ?? false,
            combiner: data["combiner"] as? Bool ?? false,
            launchCore: data["launch_core"] as? Bool ?? true,
            dns: data["dns"] as? String ?? "1.1.1.1",
            onDemand: data["on_demand"] as? Bool ?? false,
            rules: data["on_demand_text"] as? String ?? "",
            engine: data["engine"] as? String ?? "sing-box",
            enforceRoutes: settings["enforce_routes"] as? Bool ?? false,
            includeCellular: data["include_cellular_services"] as? Bool ?? false,
            useXrayTun: data["use_xray_tun"] as? Bool ?? (data["engine"] as? String == "xray"),
            singboxBin: data["singbox_bin"] as? String ?? "",
            xrayBin: data["xray_bin"] as? String ?? ""
        )
        let tunnel = TunnelManager.shared
        let system = await withCheckedContinuation { (cont: CheckedContinuation<Bool, Never>) in
            let finish: (Bool) -> Void = { ok in cont.resume(returning: ok) }
            if persist && tunnel.usingSystem {
                tunnel.reload(options, completion: finish)
            } else {
                tunnel.connect(options, completion: finish)
            }
        }
        finishTunnelConnect(id: id, smart: smart, groupId: groupId, system: system)
    }

    private func applyConnectResponse(_ response: [String: Any], id: String, smart: Bool, groupId: String) {
        refresh()
        if response["ok"] as? Bool == false {
            let err = response["error"] as? String ?? t("failed")
            DevLog.error("connect", err)
            showToast(err, tone: .error)
            connectionMonitor?.notifyConnectFailure(err)
        } else if runtime["connected"] as? Bool == true {
            showToast(t("connected"), tone: .success)
        }
    }

    private func firstProfileId(in groupId: String) -> String {
        if !groupId.isEmpty, let group = groups.first(where: { ($0["id"] as? String) == groupId }) {
            let profiles = group["profiles"] as? [[String: Any]] ?? []
            return profiles.first?["id"] as? String ?? ""
        }
        return allProfileIds().first ?? ""
    }

    private func finishTunnelConnect(id: String, smart: Bool, groupId: String, system: Bool) {
        if system {
            _ = call("mark_connected", ["id": id])
            refresh()
            if TunnelManager.shared.lastReloaded {
                showToast(t("coreReloaded"), tone: .success)
            } else {
                showToast(t("connected"), tone: .success)
            }
        } else {
            Task { [weak self] in
                let response = await Task.detached(priority: .userInitiated) {
                    var args: [String: Any] = ["id": id, "smart": smart]
                    if !groupId.isEmpty { args["group_id"] = groupId }
                    return v2RPC(method: "connect", args: args)
                }.value
                await MainActor.run { [weak self] in
                    self?.applyConnectResponse(response, id: id, smart: smart, groupId: groupId)
                }
            }
        }
    }

    func disconnectTunnel() {
        connectionMonitor?.markUserDisconnect()
        if TunnelManager.shared.usingSystem { TunnelManager.shared.disconnect() }
        // `disconnect` can wait seconds for the tunnel to stop (and ask for the admin password):
        // off the main thread, so the window and menu bar stay responsive.
        Task { @MainActor in
            _ = await callAsync("disconnect")
            refresh()
            showToast(t("disconnected"), tone: .info)
        }
    }
}
