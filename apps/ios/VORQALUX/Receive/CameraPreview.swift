import AVFoundation
import SwiftUI
import UIKit

/// Aperçu de la caméra (image entière, bandes noires) avec le cadre de visée posé sur l'image.
struct CameraPreview: UIViewRepresentable {
    let session: AVCaptureSession
    /// Taille de l'image de la caméra (capteur, paysage) ; nil tant qu'elle n'est pas connue.
    let captureSize: CGSize?

    func makeUIView(context: Context) -> PreviewUIView {
        let v = PreviewUIView()
        v.previewLayer.session = session
        v.previewLayer.videoGravity = .resizeAspect
        v.backgroundColor = .black
        return v
    }

    func updateUIView(_ uiView: PreviewUIView, context: Context) {
        uiView.captureSize = captureSize
        uiView.setNeedsLayout()
    }
}

final class PreviewUIView: UIView {
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }

    var previewLayer: AVCaptureVideoPreviewLayer {
        // swiftlint:disable:next force_cast
        layer as! AVCaptureVideoPreviewLayer
    }

    var captureSize: CGSize?
    private let frameLayer = CAShapeLayer()

    override init(frame: CGRect) {
        super.init(frame: frame)
        frameLayer.fillColor = UIColor.clear.cgColor
        frameLayer.strokeColor = UIColor(red: 0x43 / 255.0, green: 0xDD / 255.0, blue: 1, alpha: 0.8).cgColor
        frameLayer.lineWidth = 2
        layer.addSublayer(frameLayer)
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        // Interface en portrait : l'image du capteur (paysage) est montrée tournée d'un quart de tour.
        if let c = previewLayer.connection {
            if #available(iOS 17.0, *) {
                if c.isVideoRotationAngleSupported(90) { c.videoRotationAngle = 90 }
            } else if c.isVideoOrientationSupported {
                c.videoOrientation = .portrait
            }
        }
        frameLayer.frame = bounds
        guard let size = captureSize else {
            frameLayer.path = nil
            return
        }
        let shown = CGSize(width: size.height, height: size.width)
        let r = OverlayGeometry.aimFrame(imageSize: shown, in: bounds.size)
        frameLayer.path = r.isEmpty ? nil : UIBezierPath(roundedRect: r, cornerRadius: 12).cgPath
    }
}
