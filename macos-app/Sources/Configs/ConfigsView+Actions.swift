import AppKit
import SwiftUI
import UniformTypeIdentifiers

enum ConfigFileKind {
    static func isNpvText(_ text: String) -> Bool {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.hasPrefix("NPVT1") || trimmed.hasPrefix("NPVTSUB1") || trimmed.hasPrefix("NPVO1") || trimmed.hasPrefix("NPVS")
    }

    static func isNpv(_ data: Data, pathExtension: String) -> Bool {
        let ext = pathExtension.lowercased()
        if ext == "npvt" || ext == "npvs" { return true }
        if data.starts(with: Data("NPVT".utf8)) || data.starts(with: Data("NPVS".utf8)) || data.starts(with: Data("NPVO".utf8)) {
            return true
        }
        if let text = String(data: data, encoding: .utf8) {
            return isNpvText(text)
        }
        return false
    }
}

extension ConfigsView {

    func profileIds(in group: [String: Any]) -> Set<String> {
        Set((group["profiles"] as? [[String: Any]] ?? []).compactMap { $0["id"] as? String })
    }

    func pingArgs(groupId: String? = nil, profileId: String? = nil) -> [String: Any] {
        var args: [String: Any] = [:]
        if let groupId { args["group_id"] = groupId }
        if let profileId { args["id"] = profileId }
        if model.settings["throughput_test"] as? Bool == true {
            args["throughput"] = true
        }
        return args
    }

    func runPing(profileIds: Set<String>, args: [String: Any]) {
        let throughput = args["throughput"] as? Bool == true
        // Ping all / ping group: show the results fastest-first while they come in.
        if args["id"] == nil, model.settings["sort_by"] as? String != "ping" {
            model.set("sort_by", "ping")
        }
        Task { await model.pingProfiles(profileIds, throughput: throughput, toast: true) }
    }

    func sortLabel() -> String {
        switch model.settings["sort_by"] as? String ?? "default" {
        case "name": return model.t("sortName")
        case "ping": return model.t("sortPing")
        case "download": return model.t("sortDownload")
        case "upload": return model.t("sortUpload")
        case "time": return model.t("sortTime")
        default: return model.t("sortDefault")
        }
    }

    func cycleSort() {
        let order = ProfileSort.modes
        let current = model.settings["sort_by"] as? String ?? "default"
        let index = order.firstIndex(of: current) ?? 0
        model.set("sort_by", order[(index + 1) % order.count])
    }

    func filteredGroups() -> [[String: Any]] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return model.groups.compactMap { group in
            var profiles = sortedProfiles(group["profiles"] as? [[String: Any]] ?? [])
            if !q.isEmpty {
                profiles = profiles.filter { profile in
                    let hay = "\(profile["remark"] as? String ?? "") \(profile["address"] as? String ?? "") \(profile["protocol"] as? String ?? "")".lowercased()
                    return hay.contains(q)
                }
                let name = (group["name"] as? String ?? model.t("local")).lowercased()
                if profiles.isEmpty && !name.contains(q) { return nil }
            }
            var copy = group
            copy["profiles"] = profiles
            return copy
        }
    }

    func sortedProfiles(_ profiles: [[String: Any]]) -> [[String: Any]] {
        ProfileSort.sorted(profiles, by: model.settings["sort_by"] as? String ?? "default")
    }

    func openManualEditor() {
        addStep = .none
        model.draft = ["protocol": "vless", "remark": "", "address": "", "port": 443, "uuid": "", "network": "tcp", "tls": "reality", "encryption": "none"]
        model.push("editor")
    }

    func importClipboard() {
        addStep = .none
        let text = NSPasteboard.general.string(forType: .string) ?? ""
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            model.showToast(model.t("clipboardEmpty"), tone: .warning)
            return
        }
        finishImport(text: text)
    }

    func importClashFile() {
        addStep = .none
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [UTType(filenameExtension: "yaml") ?? .plainText, .plainText, .item]
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        guard let text = try? String(contentsOf: url, encoding: .utf8) else {
            model.showToast(model.t("wrong"), tone: .warning)
            return
        }
        finishImport(text: text, fileName: url.lastPathComponent)
    }

    func finishImport(text: String, password: String = "", fileName: String = "") {
        var args: [String: Any] = ["text": text]
        if !password.isEmpty { args["password"] = password }
        if !fileName.isEmpty { args["file_name"] = fileName }
        Task { @MainActor in
        let response = await model.importConfirmingLibrary(args)
        if response["ok"] as? Bool == false {
            let err = response["error"] as? String ?? ""
            if err == "password required" {
                filePassword = ""
                lockedImportKind = "npv-text"
                lockedImportB64 = text
                return
            }
            model.showToast(model.importFailure(err), tone: .error)
            return
        }
        model.mergeState(from: response)
        clearLockedImport()
        addStep = .none
        model.showImportedToast(response)
        }
    }

    func finishNpv(data: Data, password: String, fileName: String = "") {
        var args: [String: Any] = ["password": password]
        if !fileName.isEmpty { args["file_name"] = fileName }
        if let text = String(data: data, encoding: .utf8), ConfigFileKind.isNpvText(text) {
            args["text"] = text
        } else {
            args["data"] = data.base64EncodedString()
        }
        // NPV passphrases run PBKDF2 (600k rounds) in the core: off the main thread.
        Task { @MainActor in
        let response = await model.callAsync("import", args)
        if response["ok"] as? Bool == false {
            let err = response["error"] as? String ?? ""
            if err == "password required" {
                filePassword = ""
                lockedImportKind = args["text"] != nil ? "npv-text" : "npv-data"
                lockedImportB64 = (args["text"] as? String) ?? (args["data"] as? String)
                return
            }
            model.showToast(model.importFailure(err), tone: .error)
            return
        }
        model.mergeState(from: response)
        clearLockedImport()
        addStep = .none
        model.showImportedToast(response)
        }
    }

    func clearLockedImport() {
        lockedImportB64 = nil
        lockedImportKind = ""
        filePassword = ""
    }

    func takePendingLock() {
        guard let pending = model.pendingLock else { return }
        lockedImportKind = pending.kind
        lockedImportB64 = pending.payload
        filePassword = ""
        model.pendingLock = nil
    }

    func importQRImage() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        guard panel.runModal() == .OK, let url = panel.url, let image = NSImage(contentsOf: url) else { return }
        guard let text = PhotoQRPicker.decode(image) else {
            model.showToast(model.t("wrong"), tone: .warning)
            return
        }
        finishImport(text: text)
    }

    func importQRFromPhotos() {
        PhotoQRPicker.shared.present { text in
            guard let text, !text.isEmpty else {
                model.showToast(model.t("wrong"), tone: .warning)
                return
            }
            finishImport(text: text)
        }
    }

    func importFile() {
        addStep = .none
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        guard let data = try? Data(contentsOf: url) else {
            model.showToast(model.t("wrong"), tone: .warning)
            return
        }
        if data.starts(with: [0x56, 0x32, 0x4F, 0x50, 0x45, 0x4E, 0x31]) || data.starts(with: [0x50, 0x4B]) {
            filePassword = ""
            lockedImportKind = "v2box"
            lockedImportB64 = data.base64EncodedString()
            return
        }
        if ConfigFileKind.isNpv(data, pathExtension: url.pathExtension) {
            finishNpv(data: data, password: "", fileName: url.lastPathComponent)
            return
        }
        if let text = String(data: data, encoding: .utf8) {
            finishImport(text: OvpnFile.isOvpn(text, pathExtension: url.pathExtension) ? OvpnFile.inlined(text, url: url) : text, fileName: url.lastPathComponent)
            return
        }
        model.showToast(model.t("wrong"), tone: .warning)
    }

    func importOvpnFile() {
        addStep = .none
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [UTType(filenameExtension: "ovpn") ?? .plainText, UTType(filenameExtension: "conf") ?? .plainText, .plainText]
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        guard panel.runModal() == .OK, !panel.urls.isEmpty else { return }
        let files = panel.urls.compactMap { url -> (text: String, name: String)? in
            guard let text = try? String(contentsOf: url, encoding: .utf8), OvpnFile.isOvpn(text, pathExtension: url.pathExtension) else { return nil }
            return (OvpnFile.inlined(text, url: url), url.lastPathComponent)
        }
        let texts = files.map(\.text)
        guard !texts.isEmpty else {
            model.showToast(model.t("wrong"), tone: .warning)
            return
        }
        Task { @MainActor in
            for (index, text) in texts.enumerated() {
                if index == texts.count - 1 {
                    finishImport(text: text, fileName: files[index].name)
                } else {
                    let response = await model.importConfirmingLibrary(["text": text, "file_name": files[index].name])
                    if response["ok"] as? Bool == false {
                        model.showToast(model.importFailure(response["error"] as? String ?? ""), tone: .error)
                        return
                    }
                }
            }
        }
    }

    func confirmLockedImport() {
        guard let payload = lockedImportB64 else { return }
        if lockedImportKind == "npv-text" {
            finishImport(text: payload, password: filePassword)
            return
        }
        if lockedImportKind == "npv-data" {
            guard let data = Data(base64Encoded: payload) else {
                model.showToast(model.t("wrong"), tone: .warning)
                return
            }
            finishNpv(data: data, password: filePassword)
            return
        }
        if let err = model.invoke("unseal", ["text": payload, "password": filePassword]) {
            model.showToast(model.importFailure(err), tone: .error)
            return
        }
        clearLockedImport()
        model.showToast(model.t("imported"), tone: .success)
    }

    func groupSubtitle(_ group: [String: Any]) -> String {
        let url = (group["url"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if url.isEmpty { return model.t("custom") }
        var parts = [model.t("remoteGroup")]
        let expire = jsonUInt(group["expire"])
        // The usage card already shows the days left.
        if expire > 0, SubscriptionUsage(group: group) == nil {
            let left = Int64(expire) - Int64(Date().timeIntervalSince1970)
            if left <= 0 {
                parts.append(model.t("expired"))
            } else {
                parts.append("\(left / 86_400) \(model.t("daysLeft"))")
            }
        }
        let updated = jsonUInt(group["updated_at"])
        if updated > 0 {
            let formatter = DateFormatter()
            formatter.dateStyle = .short
            formatter.timeStyle = .short
            parts.append(formatter.string(from: Date(timeIntervalSince1970: TimeInterval(updated))))
        }
        return parts.joined(separator: " · ")
    }

    func updateGroup(gid: String) {
        if let err = model.invoke("update_group", ["id": gid]) {
            if err == "this group has no update url",
               let group = model.groups.first(where: { ($0["id"] as? String) == gid }) {
                openGroupUrl(group)
            }
            model.showToast(model.importFailure(err), tone: .error)
            return
        }
        model.showToast(model.t("subRefreshed"), tone: .success)
    }

    func updateAllGroups() {
        if let err = model.invoke("update_group", [:]) {
            model.showToast(model.importFailure(err), tone: .error)
            return
        }
        model.showToast(model.t("subRefreshed"), tone: .success)
    }

    func openGroupUrl(_ group: [String: Any]) {
        groupUrlDraft = group["url"] as? String ?? ""
        groupUrlTarget = group
    }

    func openGroupRename(_ group: [String: Any]) {
        groupRenameDraft = group["name"] as? String ?? ""
        groupRenameTarget = group
    }
}
