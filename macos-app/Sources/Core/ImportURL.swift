import Foundation

enum ImportURL {
    /// What the link-import prompt shows: the first link, shortened, and how many more lines
    /// follow (same rule as Android's `linkPreview`).
    static func preview(_ text: String, max: Int = 80) -> String {
        let lines = text.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        let first = lines.first ?? ""
        let head = first.count > max ? String(first.prefix(max - 1)) + "…" : first
        return lines.count > 1 ? "\(head) (+\(lines.count - 1))" : head
    }

    /// Normalizes deep links before sending them to `v2core` import (Hiddify / sub schemes).
    static func linkText(from url: URL) -> String {
        let scheme = url.scheme?.lowercased() ?? ""
        if scheme == "hiddify" {
            if url.host == "import" {
                var payload = url.path
                if payload.hasPrefix("/") {
                    payload = String(payload.dropFirst())
                }
                if payload.isEmpty {
                    payload = url.pathComponents.filter { $0 != "/" }.dropFirst().joined(separator: "/")
                }
                var link = "hiddify://import/\(payload)"
                if let frag = url.fragment, !frag.isEmpty {
                    link += "#\(frag)"
                }
                return link
            }
        }
        if scheme == "sub" {
            var link = url.absoluteString
            if link.hasPrefix("sub:/") && !link.hasPrefix("sub://") {
                link = "sub://" + link.dropFirst("sub:/".count)
            }
            return link
        }
        return url.absoluteString
    }
}
