// QR code d'Admin, lu à la caméra (AVCaptureMetadataOutput) : le lien
// `kybernow://adresse:port?name=…&fp=…` donne l'adresse, le port et
// l'empreinte, vérifiée ensuite toute seule. Caméra arrière sur iPhone,
// avant sur iPad (l'iPad posé face à l'écran de l'ordinateur). Un lien copié
// depuis Admin se colle aussi.

import AVFoundation
import KyberKit
import SwiftUI
import UIKit

// MARK: - Caméra

final class AddHostCamera: NSObject, ObservableObject, AVCaptureMetadataOutputObjectsDelegate {
    enum State { case idle, running, denied, unavailable }

    let session = AVCaptureSession()
    @Published private(set) var state: State = .idle
    /// La caméra retenue (pour tenir l'image droite quand l'appareil tourne).
    @Published private(set) var device: AVCaptureDevice?
    /// Appelé sur le fil principal à chaque code lu.
    var onCode: ((String) -> Void)?
    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.qr")

    /// L'autorisation n'est demandée qu'ici, quand la personne a choisi la caméra.
    func start() {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            configure()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { ok in
                DispatchQueue.main.async {
                    if ok { self.configure() } else { self.state = .denied }
                }
            }
        default:
            state = .denied
        }
    }

    private func configure() {
        if device != nil {
            state = .running
            queue.async { self.session.startRunning() }
            return
        }
        let position: AVCaptureDevice.Position = UIDevice.current.userInterfaceIdiom == .pad ? .front : .back
        guard let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: position) ?? AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: device)
        else {
            state = .unavailable
            return
        }
        session.beginConfiguration()
        if session.canAddInput(input) { session.addInput(input) }
        let output = AVCaptureMetadataOutput()
        if session.canAddOutput(output) {
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self, queue: .main)
            if output.availableMetadataObjectTypes.contains(.qr) { output.metadataObjectTypes = [.qr] }
        }
        session.commitConfiguration()
        self.device = device
        state = .running
        queue.async { self.session.startRunning() }
    }

    func stop() {
        queue.async { self.session.stopRunning() }
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput metadataObjects: [AVMetadataObject], from connection: AVCaptureConnection) {
        for case let object as AVMetadataMachineReadableCodeObject in metadataObjects {
            if let value = object.stringValue { onCode?(value) }
        }
    }
}

/// L'image de la caméra, tenue droite quelle que soit l'orientation.
final class AddHostPreviewView: UIView {
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
    var preview: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }
    private var coordinator: AVCaptureDevice.RotationCoordinator?
    private var observation: NSKeyValueObservation?

    func attach(_ device: AVCaptureDevice?) {
        guard coordinator == nil, let device else { return }
        let c = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: preview)
        coordinator = c
        observation = c.observe(\.videoRotationAngleForHorizonLevelPreview, options: [.new]) { [weak self] _, _ in
            DispatchQueue.main.async { self?.level() }
        }
        level()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        level()
    }

    private func level() {
        guard let coordinator, let connection = preview.connection else { return }
        let angle = coordinator.videoRotationAngleForHorizonLevelPreview
        if connection.isVideoRotationAngleSupported(angle) { connection.videoRotationAngle = angle }
    }
}

struct AddHostCameraPreview: UIViewRepresentable {
    @ObservedObject var camera: AddHostCamera

    func makeUIView(context: Context) -> AddHostPreviewView {
        let view = AddHostPreviewView()
        view.preview.session = camera.session
        view.preview.videoGravity = .resizeAspectFill
        return view
    }

    func updateUIView(_ view: AddHostPreviewView, context: Context) {
        view.attach(camera.device)
    }
}
