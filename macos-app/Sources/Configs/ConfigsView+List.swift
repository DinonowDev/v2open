import AppKit
import SwiftUI

extension ConfigsView {

    func groupCard(_ group: [String: Any]) -> some View {
        let profiles = group["profiles"] as? [[String: Any]] ?? []
        let gid = group["id"] as? String ?? ""
        let name = {
            let raw = group["name"] as? String ?? ""
            return raw.isEmpty ? model.t("local") : raw
        }()
        let subtitle = groupSubtitle(group)
        let expanded = !collapsedGroups.contains(gid)
        return VStack(alignment: .leading, spacing: 0) {
            Button { toggleGroup(gid) } label: {
                HStack(spacing: 10) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 12, weight: .bold))
                        .foregroundStyle(C.cyan)
                        .rotationEffect(.degrees(expanded ? 90 : 0))
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 8) {
                            Mix(text: name, size: 15, weight: .bold)
                            if group["pinned"] as? Bool == true {
                                Image(systemName: "pin.fill")
                                    .font(.system(size: 10, weight: .bold))
                                    .foregroundStyle(C.cyan)
                            }
                            Text("\(profiles.count)")
                                .font(.custom("Inter", size: 11).weight(.bold))
                                .foregroundStyle(C.cyan)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background(C.cyan.opacity(0.14))
                                .clipShape(Capsule())
                            ForEach(group["families"] as? [String] ?? [], id: \.self) { family in
                                Text(familyLabel(family))
                                    .font(.custom("Inter", size: 10).weight(.semibold))
                                    .foregroundStyle(C.muted)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .overlay(Capsule().stroke(C.line, lineWidth: 1))
                                    .lineLimit(1)
                                    .fixedSize()
                            }
                        }
                        if !subtitle.isEmpty {
                            Mix(text: subtitle, size: 12, color: C.muted)
                                .lineLimit(1)
                        }
                    }
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            if let usage = SubscriptionUsage(group: group) {
                SubscriptionUsageView(usage: usage)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 10)
            }

            HStack(spacing: 8) {
                ConfigRowIconButton(systemName: "dot.radiowaves.left.and.right", label: model.t("pingAll")) {
                    runPing(profileIds: profileIds(in: group), args: pingArgs(groupId: gid))
                }
                ConfigRowIconButton(systemName: "arrow.triangle.2.circlepath", label: model.t("update")) {
                    updateGroup(gid: gid)
                }
                if let web = group["web_page"] as? String, !web.isEmpty, let link = URL(string: web) {
                    ConfigRowIconButton(systemName: "person.crop.circle", label: model.t("openWebPage")) {
                        NSWorkspace.shared.open(link)
                    }
                }
                if let support = group["support_url"] as? String, !support.isEmpty, let link = URL(string: support) {
                    ConfigRowIconButton(systemName: "lifepreserver", label: model.t("openSupport")) {
                        NSWorkspace.shared.open(link)
                    }
                }
                ConfigRowIconButton(systemName: "pencil", label: model.t("renameGroup")) {
                    openGroupRename(group)
                }
                ConfigRowIconButton(systemName: group["pinned"] as? Bool == true ? "pin.slash" : "pin", label: model.t("pinGroup")) {
                    _ = model.call("pin_group", ["id": gid, "pinned": !(group["pinned"] as? Bool == true)])
                    model.refresh()
                }
                ConfigRowIconButton(systemName: "doc.on.doc", label: model.t("copyAllLinks")) {
                    copyGroupLinks(gid: gid)
                }
                ConfigRowMoreMenu(systemName: "square.and.arrow.up", label: model.t("shareGroup"), closeOnTap: true) {
                    groupShareMenu(gid: gid, name: name)
                }
                ConfigRowIconButton(systemName: "trash", label: clearGroupActionTitle(group)) {
                    clearGroup(gid: gid, group: group)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 12)
            .padding(.bottom, 8)
            .contextMenu {
                Button(group["pinned"] as? Bool == true ? model.t("unpinGroup") : model.t("pinGroup")) {
                    _ = model.call("pin_group", ["id": gid, "pinned": !(group["pinned"] as? Bool == true)])
                    model.refresh()
                }
                Button(model.t("renameGroup")) { openGroupRename(group) }
                Button(model.t("copyAllLinks")) { copyGroupLinks(gid: gid) }
                Button(model.t("exportGroup")) { exportGroup(gid: gid, name: name) }
                Button(model.t("update")) { updateGroup(gid: gid) }
                Button(model.t("setGroupUrl")) { openGroupUrl(group) }
                if let web = group["web_page"] as? String, !web.isEmpty, let link = URL(string: web) {
                    Button(model.t("openWebPage")) { NSWorkspace.shared.open(link) }
                }
                if let support = group["support_url"] as? String, !support.isEmpty, let link = URL(string: support) {
                    Button(model.t("openSupport")) { NSWorkspace.shared.open(link) }
                }
                Divider()
                Button(clearGroupActionTitle(group), role: .destructive) { clearGroup(gid: gid, group: group) }
            }

            if expanded {
                Rectangle().fill(C.line).frame(height: 1)
                if profiles.isEmpty {
                    Mix(text: model.t("empty"), size: 13, color: C.muted)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 12)
                } else {
                    ForEach(profiles.indices, id: \.self) { i in
                        profileRow(profiles[i], groupId: gid, last: i == profiles.count - 1)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background {
            if model.glassy {
                RoundedRectangle(cornerRadius: 16, style: .continuous).fill(.ultraThinMaterial)
            } else {
                RoundedRectangle(cornerRadius: 16, style: .continuous).fill(C.card)
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(C.line, lineWidth: 1))
    }

    func toggleGroup(_ id: String) {
        if collapsedGroups.contains(id) { collapsedGroups.remove(id) }
        else { collapsedGroups.insert(id) }
    }

    func profileRow(_ profile: [String: Any], groupId: String, last: Bool) -> some View {
        let proto = ((profile["protocol"] as? String) ?? "").uppercased()
        let ping = jsonInt(profile["ping"])
        let down = jsonInt(profile["download_bps"])
        let up = jsonInt(profile["upload_bps"])
        let selected = (model.settings["selected_id"] as? String) == (profile["id"] as? String)
        let pid = profile["id"] as? String ?? ""
        let port = jsonInt(profile["port"])
        return VStack(spacing: 0) {
            HStack(spacing: 0) {
                RoundedRectangle(cornerRadius: 2, style: .continuous)
                    .fill(selected ? C.cyan : Color.clear)
                    .frame(width: 3)
                    .padding(.vertical, 6)
                    .padding(.trailing, 10)

                Button {
                    let current = model.settings["selected_id"] as? String ?? ""
                    let connected = model.runtime["connected"] as? Bool == true
                    let smart = model.runtime["smart"] as? Bool == true
                    _ = model.call("select", ["id": pid])
                    model.refresh()
                    if SelectSwitch.shouldSwitch(connected: connected, smart: smart, current: current, picked: pid) {
                        model.connectTunnel(id: pid)
                    }
                } label: {
                    HStack(spacing: 10) {
                        Text(protocolBadge(proto))
                            .font(.custom("Inter", size: 10).weight(.heavy))
                            .foregroundStyle(selected ? C.cyan : C.muted)
                            .frame(width: 34, height: 34)
                            .background(selected ? C.cyan.opacity(0.18) : C.overlay.opacity(0.06))
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        VStack(alignment: .leading, spacing: 2) {
                            Mix(text: profile["remark"] as? String ?? "", size: 12, weight: .medium)
                                .lineLimit(1)
                            Mix(
                                text: "\(profile["address"] as? String ?? ""):\(port > 0 ? port : 0)",
                                size: 11,
                                color: C.muted
                            )
                            .lineLimit(1)
                            if let created = createdLabel(profile) {
                                Mix(text: created, size: 10, color: C.muted.opacity(0.8))
                                    .lineLimit(1)
                            }
                            // Share of pings / connects that worked lately (core `profile.reliability`).
                            if let reliability = profile["reliability"] as? Int {
                                Mix(text: "\(model.t("reliability")) \(reliability)%", size: 10, color: C.muted.opacity(0.85))
                                    .lineLimit(1)
                            }
                            if down > 0 || up > 0 {
                                Mix(text: "↓ \(formatBps(down))  ↑ \(formatBps(up))", size: 10, color: C.muted.opacity(0.85))
                                    .lineLimit(1)
                            }
                        }
                        Spacer(minLength: 4)
                        Group {
                            if model.pingingIds.contains(pid) {
                                ProgressView()
                                    .controlSize(.small)
                                    .frame(width: 36, height: 16)
                            } else {
                                Mix(
                                    text: PingMark.label(ping, timeout: model.t("pingTimeout")),
                                    size: 11,
                                    weight: .bold,
                                    color: PingMark.color(ping)
                                )
                                .lineLimit(1)
                                .minimumScaleFactor(0.7)
                                .frame(minWidth: 36, alignment: .trailing)
                            }
                        }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)

                HStack(spacing: 10) {
                    ConfigRowIconButton(
                        systemName: "dot.radiowaves.left.and.right",
                        label: model.t("ping"),
                        active: model.pingingIds.contains(pid)
                    ) {
                        runPing(profileIds: [pid], args: pingArgs(profileId: pid))
                    }
                    .disabled(model.pingingIds.contains(pid))

                    ConfigRowMoreMenu {
                        profileMenu(profile, groupId: groupId)
                    }
                }
                .padding(.leading, 8)
                .padding(.trailing, 10)
            }
            .padding(.leading, 8)
            .padding(.vertical, 7)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(selected ? C.cyan.opacity(0.1) : Color.clear)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .stroke(selected ? C.cyan.opacity(0.28) : Color.clear, lineWidth: 1)
            )
            .padding(.horizontal, 8)
            .padding(.vertical, 2)

            if !last {
                Rectangle()
                    .fill(C.line.opacity(0.85))
                    .frame(height: 1)
                    .padding(.leading, 58)
                    .padding(.trailing, 12)
            }
        }
        .contextMenu {
            profileMenu(profile, groupId: groupId)
        }
    }

    @ViewBuilder
    func profileMenu(_ profile: [String: Any], groupId: String) -> some View {
        let pid = profile["id"] as? String ?? ""
        Button(model.t("ping")) { runPing(profileIds: [pid], args: pingArgs(profileId: pid)) }
        Button(model.t("copyLink")) {
            ShareKit.copy(profile["link"] as? String ?? "")
        }
        Button(model.t("copyJsonXray")) { copyProfileJSON(pid, key: "xray") }
        Button(model.t("copyJsonSing")) { copyProfileJSON(pid, key: "singbox") }
        if (profile["protocol"] as? String) == "openvpn" {
            Button(model.t("exportOvpn")) { ShareKit.exportOvpn(model: model, profile: profile) }
        }
        if let source = profile["source_file"] as? String, !source.isEmpty {
            Button("\(model.t("exportOriginalFile")): \(source)") { saveProfileFile(pid: pid, fileName: source) }
        }
        Button(model.t("showQr")) { qrProfile = profile }
        Button(model.t("copyQr")) { ShareKit.copyQR(profile["link"] as? String ?? "") }
        Button(model.t("share")) {
            shareGroupId = groupId
            shareProfile = profile
        }
        Button(model.t("lockShare")) {
            shareGroupId = groupId
            shareProfile = profile
        }
        Button(model.t("edit")) {
            model.draft = (profile["data"] as? [String: Any]) ?? profile
            model.draft["id"] = profile["id"] as Any
            model.push("editor")
        }
        Divider()
        Button(model.t("delete"), role: .destructive) {
            _ = model.call("delete", ["id": pid])
            model.refresh()
        }
    }

    func copyProfileJSON(_ id: String, key: String) {
        let data = model.call("profile_json", ["id": id])["data"] as? [String: Any] ?? [:]
        ShareKit.copy(data[key] as? String ?? "")
        model.showToast(model.t("saved"), tone: .success)
    }

    func createdLabel(_ profile: [String: Any]) -> String? {
        let raw = jsonInt(profile["created_at"])
        guard raw > 0 else { return nil }
        let date = Date(timeIntervalSince1970: TimeInterval(raw))
        let fmt = DateFormatter()
        fmt.dateStyle = .short
        fmt.timeStyle = .short
        return "\(model.t("createdAt")) · \(fmt.string(from: date))"
    }

    func exportGroup(gid: String, name: String) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "\(name).txt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let response = model.call("export_group", ["id": gid, "path": url.path])
        model.showToast(response["ok"] as? Bool == false ? (response["error"] as? String ?? model.t("failed")) : model.t("saved"), tone: response["ok"] as? Bool == false ? .error : .success)
    }

    /// Rows of the group share popover: subscription URL, current links, original files.
    @ViewBuilder
    func groupShareMenu(gid: String, name: String) -> some View {
        let share = model.call("group_share", ["id": gid])["data"] as? [String: Any] ?? [:]
        let url = share["url"] as? String ?? ""
        let count = jsonInt(share["count"])
        let files = share["files"] as? [[String: Any]] ?? []
        if !url.isEmpty {
            Button(model.t("copySubscriptionLink")) {
                ShareKit.copy(url)
                model.showToast(model.t("copied"), tone: .success)
            }
        }
        if count > 0 {
            Button("\(model.t("copyAllLinks")) (\(count))") { copyGroupLinks(gid: gid) }
            Button(model.t("exportGroup")) { exportGroup(gid: gid, name: name) }
        }
        ForEach(files.indices, id: \.self) { i in
            let fileName = files[i]["name"] as? String ?? "config"
            Button("\(model.t("exportOriginalFile")): \(fileName)") {
                saveGroupFile(gid: gid, index: jsonInt(files[i]["index"]), fileName: fileName)
            }
        }
        if url.isEmpty && count == 0 && files.isEmpty {
            Mix(text: model.t("nothingToShare"), size: 12, color: C.muted).padding(8)
        }
    }

    func saveGroupFile(gid: String, index: Int, fileName: String) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = fileName
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let response = model.call("save_group_file", ["id": gid, "index": index, "path": url.path])
        let failed = response["ok"] as? Bool == false
        model.showToast(failed ? (response["error"] as? String ?? model.t("failed")) : model.t("saved"), tone: failed ? .error : .success)
    }

    func saveProfileFile(pid: String, fileName: String) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = fileName
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let response = model.call("save_profile_file", ["id": pid, "path": url.path])
        let failed = response["ok"] as? Bool == false
        model.showToast(failed ? (response["error"] as? String ?? model.t("failed")) : model.t("saved"), tone: failed ? .error : .success)
    }

    func copyGroupLinks(gid: String) {
        let response = model.call("export_group", ["id": gid])
        let text = (response["data"] as? [String: Any])?["text"] as? String ?? ""
        ShareKit.copy(text)
        model.showToast(model.t("copied"), tone: .success)
    }

    func isRemoteGroup(_ group: [String: Any]) -> Bool {
        if group["kind"] as? String == "remote" { return true }
        let url = (group["url"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        return !url.isEmpty
    }

    func clearGroupActionTitle(_ group: [String: Any]) -> String {
        isRemoteGroup(group) ? model.t("deleteSubscription") : model.t("deleteGroup")
    }

    func clearGroup(gid: String, group: [String: Any]) {
        let remote = isRemoteGroup(group)
        let alert = NSAlert()
        alert.messageText = clearGroupActionTitle(group)
        alert.informativeText = model.t(remote ? "confirmDeleteSubscription" : "confirmDeleteGroup")
        alert.addButton(withTitle: model.t("delete"))
        alert.addButton(withTitle: model.t("cancel"))
        guard alert.runModal() == .alertFirstButtonReturn else { return }
        let snapshot = group
        let displayName = {
            let raw = group["name"] as? String ?? ""
            return raw.isEmpty ? model.t("local") : raw
        }()
        let response = model.call("clear_group", ["id": gid])
        guard response["ok"] as? Bool != false else {
            model.showToast(response["error"] as? String ?? model.t("failed"), tone: .error)
            return
        }
        model.refresh()
        let message = model.t(remote ? "subscriptionDeleted" : "groupDeleted", vars: ["name": displayName])
        model.showToast(message, tone: .info, action: {
            if let err = model.invoke("restore_group", ["group": snapshot]) {
                model.showToast(err, tone: .error)
                return
            }
            model.showToast(model.t("groupRestored"), tone: .success)
        })
    }
}
