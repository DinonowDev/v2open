import Foundation

/// Picking a config while connected moves the tunnel to it (Android: `switchOnSelect`), so the
/// menu bar and Home show the config that is really in use. Only for a single-config tunnel:
/// Smart Connect picks its own server.
enum SelectSwitch {
    static func shouldSwitch(connected: Bool, smart: Bool, current: String, picked: String) -> Bool {
        connected && !smart && !picked.isEmpty && picked != current
    }
}
