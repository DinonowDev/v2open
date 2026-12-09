import Foundation

/// `.ovpn` files often point to `ca.crt`, `ta.key` or a credentials file next to them.
/// The core only runs self-contained configs, so on import those files are read and inlined.
enum OvpnFile {
    private static let fileDirectives: Set<String> = ["ca", "cert", "key", "tls-auth", "tls-crypt", "tls-crypt-v2", "extra-certs", "pkcs12", "auth-user-pass"]

    static func isOvpn(_ text: String, pathExtension: String) -> Bool {
        let ext = pathExtension.lowercased()
        if ext == "ovpn" { return true }
        let lines = text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces).lowercased() }
        let hasRemote = lines.contains { $0.hasPrefix("remote ") }
        let isClient = lines.contains { $0 == "client" || $0 == "tls-client" || $0.hasPrefix("dev tun") || $0 == "<ca>" }
        return hasRemote && isClient && !text.contains("[Interface]")
    }

    /// Inline every file the config references and add a name hint from the file name.
    static func inlined(_ text: String, url: URL) -> String {
        let folder = url.deletingLastPathComponent()
        var out: [String] = []
        if !text.contains("V2Open-Name:") {
            out.append("# V2Open-Name: \(url.deletingPathExtension().lastPathComponent)")
        }
        var insideBlock = false
        for raw in text.components(separatedBy: .newlines) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            if line.hasPrefix("<"), line.hasSuffix(">") {
                insideBlock = !line.hasPrefix("</")
                out.append(raw)
                continue
            }
            if insideBlock || line.hasPrefix("#") || line.hasPrefix(";") {
                out.append(raw)
                continue
            }
            let words = split(line)
            guard let first = words.first else {
                out.append(raw)
                continue
            }
            let key = first.hasPrefix("--") ? String(first.dropFirst(2)).lowercased() : first.lowercased()
            guard fileDirectives.contains(key), words.count > 1, words[1].lowercased() != "[inline]",
                  let body = read(words[1], key: key, folder: folder) else {
                out.append(raw)
                continue
            }
            out.append("<\(key)>")
            out.append(body.trimmingCharacters(in: .newlines))
            out.append("</\(key)>")
            if key == "tls-auth", words.count > 2, words[2] == "0" || words[2] == "1" {
                out.append("key-direction \(words[2])")
            }
        }
        return out.joined(separator: "\n") + "\n"
    }

    private static func read(_ path: String, key: String, folder: URL) -> String? {
        let file = path.hasPrefix("/") ? URL(fileURLWithPath: path) : folder.appendingPathComponent(path)
        guard let data = try? Data(contentsOf: file), !data.isEmpty, data.count < 512 * 1024 else { return nil }
        if key == "pkcs12" {
            return data.base64EncodedString(options: [.lineLength64Characters])
        }
        return String(data: data, encoding: .utf8)
    }

    /// Split a config line into words, honoring double quotes.
    private static func split(_ line: String) -> [String] {
        var words: [String] = []
        var current = ""
        var quoted = false
        var started = false
        for char in line {
            if char == "\"" {
                quoted.toggle()
                started = true
            } else if char.isWhitespace && !quoted {
                if started {
                    words.append(current)
                    current = ""
                    started = false
                }
            } else {
                current.append(char)
                started = true
            }
        }
        if started { words.append(current) }
        return words
    }
}
