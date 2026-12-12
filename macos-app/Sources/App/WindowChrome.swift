import SwiftUI
import AppKit

final class HairlineScroller: NSScroller {
    static let thickness: CGFloat = 2

    override class func scrollerWidth(for controlSize: NSControl.ControlSize, scrollerStyle: NSScroller.Style) -> CGFloat {
        0
    }

    override func drawKnobSlot(in slotRect: NSRect, highlight flag: Bool) {}

    override func draw(_ dirtyRect: NSRect) {
        drawKnob()
    }

    override func drawKnob() {
        let knob = rect(for: .knob)
        let width = Self.thickness
        let body = NSRect(
            x: max(knob.maxX - width - 1, knob.minX),
            y: knob.minY + 2,
            width: width,
            height: max(knob.height - 4, 12)
        )
        C.scrollerKnob.setFill()
        NSBezierPath(roundedRect: body, xRadius: width / 2, yRadius: width / 2).fill()
    }
}

enum HairlineScrollbars {
    private static var applying = false

    static func apply(in window: NSWindow?) {
        guard !applying, let root = window?.contentView else { return }
        applying = true
        defer { applying = false }
        walk(root)
    }

    private static func walk(_ view: NSView) {
        if let scroll = view as? NSScrollView {
            configure(scroll)
        }
        for child in view.subviews { walk(child) }
    }

    private static func configure(_ scroll: NSScrollView) {
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.scrollerKnobStyle = C.light ? .dark : .light
        scroll.hasHorizontalScroller = false
        scroll.horizontalScroller?.alphaValue = 0
        scroll.horizontalScroller?.isHidden = true
        scroll.automaticallyAdjustsContentInsets = false
        scroll.contentInsets = NSEdgeInsets()
        scroll.scrollerInsets = NSEdgeInsets()
        scroll.contentView.automaticallyAdjustsContentInsets = false
        scroll.contentView.contentInsets = NSEdgeInsets()
        if !(scroll.verticalScroller is HairlineScroller) {
            let mini = HairlineScroller()
            mini.controlSize = .mini
            mini.scrollerStyle = .overlay
            mini.knobStyle = C.light ? .dark : .light
            if let current = scroll.verticalScroller {
                mini.floatValue = current.floatValue
                mini.knobProportion = current.knobProportion
            }
            scroll.verticalScroller = mini
        }
        scroll.hasVerticalScroller = true
        scroll.verticalScroller?.scrollerStyle = .overlay
        scroll.verticalScroller?.knobStyle = C.light ? .dark : .light
        scroll.verticalScroller?.controlSize = .mini
        scroll.verticalScroller?.alphaValue = 1
        reclaimGutter(scroll)
    }

    private static func reclaimGutter(_ scroll: NSScrollView) {
        let gutter = NSScroller.scrollerWidth(for: .regular, scrollerStyle: .legacy)
        guard gutter > 0 else { return }
        scroll.contentInsets.right = 0
        scroll.scrollerInsets.right = 0
        scroll.contentView.contentInsets.right = 0
        let clip = scroll.contentView.bounds.width
        guard let document = scroll.documentView else { return }
        if document.frame.width + 0.5 < clip {
            var frame = document.frame
            frame.size.width = clip
            document.frame = frame
        }
    }
}

final class HairlineScrollHost: NSView {
    private weak var styledWindow: NSWindow?

    override var mouseDownCanMoveWindow: Bool { true }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        window?.isMovableByWindowBackground = true
        applyScrollbarsIfNeeded()
    }

    private func applyScrollbarsIfNeeded() {
        guard let window, styledWindow !== window else { return }
        styledWindow = window
        HairlineScrollbars.apply(in: window)
    }
}

struct HairlineScrollInstaller: NSViewRepresentable, Equatable {
    func makeNSView(context: Context) -> HairlineScrollHost { HairlineScrollHost() }
    func updateNSView(_ nsView: HairlineScrollHost, context: Context) {}
}

struct WindowChrome: NSViewRepresentable, Equatable {
    var light: Bool

    final class Coordinator {
        var lastLight: Bool?
        var didConfigureWindow = false
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView { HairlineScrollHost() }

    private static func roundCorners(_ window: NSWindow, radius: CGFloat) {
        if window.responds(to: NSSelectorFromString("setCornerRadius:")) {
            window.setValue(radius, forKey: "cornerRadius")
        }
        window.invalidateShadow()
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        let themeChanged = context.coordinator.lastLight != light
        if themeChanged {
            context.coordinator.lastLight = light
            C.apply(light: light)
        }
        let appearance = NSAppearance(named: light ? .aqua : .darkAqua)
        if themeChanged {
            nsView.window?.appearance = appearance
            nsView.window?.backgroundColor = C.windowBackground
        }
        guard themeChanged || !context.coordinator.didConfigureWindow else { return }
        DispatchQueue.main.async {
            C.apply(light: light)
            guard let window = nsView.window else { return }
            window.title = "V2Open"
            window.titlebarAppearsTransparent = true
            window.titleVisibility = .hidden
            window.styleMask.insert(.fullSizeContentView)
            window.isOpaque = true
            window.appearance = appearance
            window.backgroundColor = C.windowBackground
            window.hasShadow = true
            window.isMovableByWindowBackground = true
            // Width: today's width is the minimum, the user may drag wider. Height stays fixed.
            window.minSize = NSSize(width: AppFrame.width, height: AppFrame.height)
            window.maxSize = NSSize(width: AppFrame.maxWidth, height: AppFrame.height)
            window.styleMask.insert(.resizable)
            Self.roundCorners(window, radius: AppFrame.cornerRadius)
            if themeChanged || !context.coordinator.didConfigureWindow {
                context.coordinator.didConfigureWindow = true
                HairlineScrollbars.apply(in: window)
            }
        }
    }
}
