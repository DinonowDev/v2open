import Foundation

/// Builds a one-proxy Clash YAML snippet for a profile. Pure (no UI), so it is unit tested.
enum ClashYAML {
    /// Quotes a scalar so names/passwords with `:`, `#`, quotes, leading spaces or YAML
    /// keywords stay a plain string. Always uses double quotes with JSON-style escapes.
    static func quote(_ value: String) -> String {
        var out = "\""
        for scalar in value.unicodeScalars {
            switch scalar {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case "\n": out += "\\n"
            case "\r": out += "\\r"
            case "\t": out += "\\t"
            default:
                if scalar.value < 0x20 {
                    out += String(format: "\\x%02X", scalar.value)
                } else {
                    out.unicodeScalars.append(scalar)
                }
            }
        }
        return out + "\""
    }

    static func make(_ profile: [String: Any]) -> String {
        let str = { (key: String) in profile[key] as? String ?? "" }
        let name = quote(profile["remark"] as? String ?? "proxy")
        let proto = str("protocol").lowercased()
        let server = quote(str("address"))
        let port = jsonInt(profile["port"])
        let tls = str("tls") != "none" && !str("tls").isEmpty
        let network = quote(str("network").isEmpty ? "tcp" : str("network"))
        var lines = ["proxies:", "  - name: \(name)"]
        switch proto {
        case "ss", "shadowsocks":
            lines += [
                "    type: ss",
                "    server: \(server)",
                "    port: \(port)",
                "    cipher: \(quote(str("method").isEmpty ? "aes-128-gcm" : str("method")))",
                "    password: \(quote(str("password")))",
            ]
        case "vmess":
            lines += [
                "    type: vmess",
                "    server: \(server)",
                "    port: \(port)",
                "    uuid: \(quote(str("uuid")))",
                "    alterId: 0",
                "    cipher: auto",
                "    tls: \(tls)",
                "    network: \(network)",
            ]
        case "trojan":
            let password = profile["password"] as? String ?? str("uuid")
            let sni = str("sni").isEmpty ? str("address") : str("sni")
            lines += [
                "    type: trojan",
                "    server: \(server)",
                "    port: \(port)",
                "    password: \(quote(password))",
                "    sni: \(quote(sni))",
            ]
        default:
            lines += [
                "    type: \(proto.isEmpty ? "vless" : proto)",
                "    server: \(server)",
                "    port: \(port)",
                "    uuid: \(quote(str("uuid")))",
                "    tls: \(tls)",
                "    network: \(network)",
            ]
        }
        return lines.joined(separator: "\n")
    }
}
