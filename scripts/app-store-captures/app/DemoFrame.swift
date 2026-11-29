// Captures de la fiche App Store (scripts/app-store-captures) : l'image d'un
// vrai bureau Windows à la place de la mire de la session de démonstration.
// Compilé seulement dans la copie des apps faite par build-apps.sh, jamais
// dans le dépôt. KN_DEMO_FRAME=/chemin/image.png (SIMCTL_CHILD_KN_DEMO_FRAME
// au lancement par simctl).
#if DEBUG
import CoreVideo
import ImageIO
import VideoToolbox

enum DemoFrame {
    static let buffer: CVPixelBuffer? = {
        guard let path = ProcessInfo.processInfo.environment["KN_DEMO_FRAME"],
              let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else { return nil }
        let w = image.width, h = image.height
        let attrs: [CFString: Any] = [kCVPixelBufferIOSurfacePropertiesKey: [CFString: Any](), kCVPixelBufferMetalCompatibilityKey: true]
        var bgra: CVPixelBuffer?
        guard CVPixelBufferCreate(nil, w, h, kCVPixelFormatType_32BGRA, attrs as CFDictionary, &bgra) == kCVReturnSuccess, let bgra else { return nil }
        CVPixelBufferLockBaseAddress(bgra, [])
        let ctx = CGContext(data: CVPixelBufferGetBaseAddress(bgra), width: w, height: h, bitsPerComponent: 8,
                            bytesPerRow: CVPixelBufferGetBytesPerRow(bgra), space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        ctx?.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        CVPixelBufferUnlockBaseAddress(bgra, [])
        var yuv: CVPixelBuffer?
        guard CVPixelBufferCreate(nil, w, h, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, attrs as CFDictionary, &yuv) == kCVReturnSuccess, let yuv else { return nil }
        CVBufferSetAttachment(yuv, kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_709_2, .shouldPropagate)
        CVBufferSetAttachment(yuv, kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2, .shouldPropagate)
        CVBufferSetAttachment(yuv, kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2, .shouldPropagate)
        var session: VTPixelTransferSession?
        guard VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &session) == noErr, let session else { return nil }
        VTSessionSetProperty(session, key: kVTPixelTransferPropertyKey_DestinationYCbCrMatrix, value: kCVImageBufferYCbCrMatrix_ITU_R_709_2)
        guard VTPixelTransferSessionTransferImage(session, from: bgra, to: yuv) == noErr else { return nil }
        return yuv
    }()
}
#endif
