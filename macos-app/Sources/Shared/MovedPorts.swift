import Foundation

/// `runtime.moved_ports`: the listeners this connection moved because another program (often
/// another VPN client) holds their port. Home shows one line per SOCKS / HTTP port.
enum MovedPorts {
    static func lines(_ runtime: [String: Any], text: (String, [String: String]) -> String) -> [String] {
        let rows = runtime["moved_ports"] as? [[String: Any]] ?? []
        return rows.filter { $0["key"] as? String != "clash_port" }.map { row in
            let program = row["program"] as? String ?? ""
            return text("portMoved", [
                "from": String(jsonInt(row["from"])),
                "to": String(jsonInt(row["to"])),
                "app": program.isEmpty ? text("portMovedOtherApp", [:]) : program,
            ])
        }
    }
}
