import AppKit
import Foundation

/// `import` refuses a whole library (a backup's JSON replaces every config and setting) until the
/// user confirms; a link or a file from another app could otherwise wipe the library silently.
let libraryConfirmError = "library import needs confirmation"

extension Model {
    /// Calls `import`; when the core asks for confirmation, shows the restore alert and repeats the
    /// call with `replace: true`. A cancelled alert returns `{ok: false, error: "cancelled"}`.
    /// Off the main thread: a `sub://` or Clash link fetches its subscription inside `import`.
    func importConfirmingLibrary(_ args: [String: Any]) async -> [String: Any] {
        let response = await callAsync("import", args)
        guard response["ok"] as? Bool == false, response["error"] as? String == libraryConfirmError else { return response }
        let alert = NSAlert()
        alert.messageText = t("restore")
        alert.informativeText = t("confirmRestore")
        alert.addButton(withTitle: t("restore"))
        alert.addButton(withTitle: t("cancel"))
        guard alert.runModal() == .alertFirstButtonReturn else { return ["ok": false, "error": "cancelled"] }
        var again = args
        again["replace"] = true
        return await callAsync("import", again)
    }

    /// A link opened by another app or a web page (`vless://…`, `v2open://import?text=…`, `sub://…`)
    /// imports only after the user says yes: a page could otherwise add configs or make the app
    /// fetch a subscription URL of its choosing. Files the user opens still import directly.
    func confirmLinkImport(_ text: String) -> Bool {
        let alert = NSAlert()
        alert.messageText = t("importLinkTitle")
        alert.informativeText = t("importLinkHint") + "\n\n" + ImportURL.preview(text)
        alert.addButton(withTitle: t("import"))
        alert.addButton(withTitle: t("cancel"))
        return alert.runModal() == .alertFirstButtonReturn
    }

    /// The toast after a successful import: a warning when the subscription came over plain http.
    func showImportedToast(_ response: [String: Any]) {
        let data = response["data"] as? [String: Any]
        if data?["insecure_url"] as? Bool == true {
            showToast(t("insecureSubscription"), tone: .warning)
        } else {
            showToast(t("imported"), tone: .success)
        }
    }
}
