// Les surfaces de la session tracées dans l'image de la vidéo (docs/surimpressions-mac.md) : ce que
// l'app peint, et ce que `VideoRenderer` pose. À part du rendu, pour que tests/peintre les compile seules.

import CoreGraphics
import Foundation
import Metal
import simd

#if os(macOS)
/// Une surface de la session tracée dans l'image, par la passe de la vidéo (docs/surimpressions-mac.md) :
/// une peinture, sa place, et son geste. macOS ne voit qu'une couche, la nôtre.
public struct OverlayPiece: @unchecked Sendable {
    public struct Gesture: @unchecked Sendable {
        /// `CACurrentMediaTime` du début, et la durée en millisecondes.
        public var start: Double, duration: Double
        /// Le front part du coin bas droit, sinon du haut gauche.
        public var fromEnd: Bool
        public var opening: Bool
        /// La distance du front, et l'opacité (du trait à l'ouverture, de la surface à la fermeture).
        public var at: @Sendable (_ ms: Double) -> (distance: Double, fade: Double)
        public init(start: Double, duration: Double, fromEnd: Bool, opening: Bool, at: @escaping @Sendable (Double) -> (distance: Double, fade: Double)) {
            (self.start, self.duration, self.fromEnd, self.opening, self.at) = (start, duration, fromEnd, opening, at)
        }
        /// Fini à cet instant : le trait est éteint, ou la surface partie.
        func over(_ now: Double) -> Bool { (now - start) * 1000 >= duration }
    }
    /// Tenue tant que la surface se montre ou qu'une commande la lit.
    public let sheet: OverlaySheet
    public var texture: MTLTexture { sheet.texture }
    /// En points, dans la vue, origine en haut à gauche.
    public var frame: CGRect
    public var gesture: Gesture?
    /// L'image se voit floue à travers l'encre, comme sur les maquettes (26 points, couleurs un peu plus vives).
    public var frosted = true
    /// Le trait de lumière du front : son cœur et sa lueur (sRGB), le retrait et l'épaisseur en points.
    public var beam: (core: SIMD3<Float>, glow: SIMD3<Float>, inset: Float, thickness: Float)
    public init(sheet: OverlaySheet, frame: CGRect, gesture: Gesture? = nil,
                beam: (core: SIMD3<Float>, glow: SIMD3<Float>, inset: Float, thickness: Float) = (.one, .one, 0, 2)) {
        (self.sheet, self.frame, self.gesture, self.beam) = (sheet, frame, gesture, beam)
    }
}

/// Une feuille peinte : la mémoire que la puce graphique lira, sans copie.
public final class OverlaySheet: @unchecked Sendable {
    public let context: CGContext, texture: MTLTexture
    fileprivate init(_ context: CGContext, _ texture: MTLTexture) { (self.context, self.texture) = (context, texture) }
}

/// Les feuilles d'une surface. Celle qu'un autre tient encore (la surface montrée, une commande
/// graphique en cours) n'est jamais rendue pour être repeinte : elle clignoterait.
public final class OverlayCanvas {
    /// La même puce graphique que le rendu.
    private static let device = MTLCreateSystemDefaultDevice()
    private var sheets: [OverlaySheet] = []
    private var size = (0, 0)
    public init() {}
    /// Combien il en existe (essais).
    public var count: Int { sheets.count }

    /// Une feuille libre et vide de `width` × `height` pixels ; nil sans Metal.
    public func sheet(_ width: Int, _ height: Int) -> OverlaySheet? {
        guard width > 0, height > 0, let device = Self.device else { return nil }
        if size != (width, height) { (sheets, size) = ([], (width, height)) }
        for i in sheets.indices where isKnownUniquelyReferenced(&sheets[i]) {
            let s = sheets[i]
            if let data = s.context.data { memset(data, 0, s.context.bytesPerRow * height) }
            return s
        }
        let row = (width * 4 + 255) / 256 * 256
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
        d.usage = .shaderRead
        d.storageMode = .shared
        guard let buffer = device.makeBuffer(length: row * height, options: .storageModeShared), let texture = buffer.makeTexture(descriptor: d, offset: 0, bytesPerRow: row),
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: buffer.contents(), width: width, height: height, bitsPerComponent: 8, bytesPerRow: row, space: space,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue) else { return nil }
        let s = OverlaySheet(context, texture)
        sheets.append(s)
        return s
    }
}
#endif
