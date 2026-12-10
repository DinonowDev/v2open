import AVFoundation
import AppKit
import SwiftUI
import Vision

/// Camera QR scanner. Uses Vision on video frames: `AVCaptureMetadataOutput`
/// often has no `.qr` type on macOS and throws when asked for it, which
/// crashed the app. The preview is a sublayer of a view we own, never a
/// replacement for a SwiftUI-managed layer.
final class ScanCoordinator: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    var onCode: (String) -> Void
    let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "v2open.qr-scan")
    private var delivered = false
    private var lastScan = Date.distantPast
    private var configured = false

    init(onCode: @escaping (String) -> Void) { self.onCode = onCode }

    func stop() {
        let session = session
        queue.async { if session.isRunning { session.stopRunning() } }
    }

    func start(in view: ScanPreviewView) {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            configure(view)
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { [weak self, weak view] granted in
                DispatchQueue.main.async {
                    guard granted, let self, let view else { return }
                    self.configure(view)
                }
            }
        default:
            return
        }
    }

    private func configure(_ view: ScanPreviewView) {
        guard !configured else { return }
        configured = true
        guard let device = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: device) else { return }
        session.beginConfiguration()
        guard session.canAddInput(input) else { session.commitConfiguration(); return }
        session.addInput(input)
        let output = AVCaptureVideoDataOutput()
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: queue)
        guard session.canAddOutput(output) else { session.commitConfiguration(); return }
        session.addOutput(output)
        session.commitConfiguration()
        view.attach(session: session)
        let session = session
        queue.async { session.startRunning() }
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard !delivered, Date().timeIntervalSince(lastScan) > 0.2,
              let pixels = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }
        lastScan = Date()
        let request = VNDetectBarcodesRequest()
        request.symbologies = [.qr]
        try? VNImageRequestHandler(cvPixelBuffer: pixels, options: [:]).perform([request])
        guard let value = request.results?.compactMap(\.payloadStringValue).first(where: { !$0.isEmpty }) else { return }
        delivered = true
        session.stopRunning()
        DispatchQueue.main.async { [weak self] in self?.onCode(value) }
    }
}

final class ScanPreviewView: NSView {
    private var preview: AVCaptureVideoPreviewLayer?

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
    }

    required init?(coder: NSCoder) { nil }

    func attach(session: AVCaptureSession) {
        let layer = AVCaptureVideoPreviewLayer(session: session)
        layer.videoGravity = .resizeAspectFill
        layer.frame = bounds
        self.layer?.addSublayer(layer)
        preview = layer
    }

    override func layout() {
        super.layout()
        preview?.frame = bounds
    }
}

struct ScanView: NSViewRepresentable {
    var onCode: (String) -> Void
    func makeCoordinator() -> ScanCoordinator { ScanCoordinator(onCode: onCode) }
    func makeNSView(context: Context) -> ScanPreviewView {
        let view = ScanPreviewView(frame: .zero)
        let coordinator = context.coordinator
        DispatchQueue.main.async { coordinator.start(in: view) }
        return view
    }
    func updateNSView(_ nsView: ScanPreviewView, context: Context) {
        context.coordinator.onCode = onCode
    }
    static func dismantleNSView(_ nsView: ScanPreviewView, coordinator: ScanCoordinator) {
        coordinator.stop()
    }
}
