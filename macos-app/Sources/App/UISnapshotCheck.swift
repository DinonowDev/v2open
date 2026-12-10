import AppKit

/// Pure pass/fail rules for the UI snapshot run (`UISnapshot`), unit tested in `SwiftTests.swift`.
enum UISnapshotCheck {
    /// Pure check used by the snapshot run and unit tested in `SwiftTests.swift`.
    static func verdict(width: Int, height: Int, colors: Int, expected: CGSize) -> (Bool, String) {
        if width < Int(expected.width) || height < Int(expected.height) {
            return (false, "size \(width)x\(height) is smaller than \(Int(expected.width))x\(Int(expected.height))")
        }
        if colors < 12 {
            return (false, "looks blank (\(colors) distinct colors)")
        }
        return (true, "")
    }

    /// Distinct colors on a coarse grid; a blank or failed page has only a handful.
    static func distinctColors(_ rep: NSBitmapImageRep, grid: Int = 48) -> Int {
        var seen = Set<UInt32>()
        let w = rep.pixelsWide, h = rep.pixelsHigh
        guard w > 0, h > 0 else { return 0 }
        for gy in 0..<grid {
            for gx in 0..<grid {
                let x = min(w - 1, gx * w / grid), y = min(h - 1, gy * h / grid)
                guard let c = rep.colorAt(x: x, y: y)?.usingColorSpace(.deviceRGB) else { continue }
                let r = UInt32(c.redComponent * 31), g = UInt32(c.greenComponent * 31), b = UInt32(c.blueComponent * 31)
                seen.insert(r << 10 | g << 5 | b)
            }
        }
        return seen.count
    }

    /// Coarse colour grid of an image; equal fingerprints mean the screen did not change.
    static func fingerprint(_ rep: NSBitmapImageRep, grid: Int = 32) -> [UInt32] {
        let w = rep.pixelsWide, h = rep.pixelsHigh
        guard w > 0, h > 0 else { return [] }
        var out: [UInt32] = []
        out.reserveCapacity(grid * grid)
        for gy in 0..<grid {
            for gx in 0..<grid {
                guard let c = rep.colorAt(x: min(w - 1, gx * w / grid), y: min(h - 1, gy * h / grid))?.usingColorSpace(.deviceRGB) else {
                    out.append(0)
                    continue
                }
                out.append(UInt32(c.redComponent * 255) << 16 | UInt32(c.greenComponent * 255) << 8 | UInt32(c.blueComponent * 255))
            }
        }
        return out
    }
}
