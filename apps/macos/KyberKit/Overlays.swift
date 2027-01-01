// Les surfaces de la session tracées dans l'image de la vidéo (docs/surimpressions-mac.md) : ce que
// l'app peint, et ce que `VideoRenderer` pose. À part du rendu, pour que tests/peintre les compile seules.

import CoreGraphics
import Foundation
import Metal
import QuartzCore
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

/// L'image du bloc qui s'efface au début d'une session, portée par la passe de la vidéo au lieu
/// d'une couche par-dessus. Le bloc dit son opacité, depuis son fil ; le rendu la lit.
public final class OverlayFade: @unchecked Sendable {
    private let lock = NSLock()
    private var texture: MTLTexture?
    private var frame = CGRect.zero, cover = 0.0, drawn = 0, ended = false
    public init() {}

    /// `image` à la place `frame` (en points, origine en haut à gauche), du noir autour. Vrai : la
    /// vidéo la montre déjà, la couche d'attente peut partir.
    public func step(_ image: CGImage, at frame: CGRect, cover: Double) -> Bool {
        lock.lock()
        let missing = texture == nil && !ended
        lock.unlock()
        let made = missing ? Self.upload(image) : nil
        lock.lock()
        defer { lock.unlock() }
        if let made { texture = made }
        (self.frame, self.cover) = (frame, cover)
        // La seconde image part quand la première a eu un rafraîchissement pour paraître.
        return drawn >= 2
    }
    /// Fini : plus rien, et la mémoire est rendue.
    public func end() {
        lock.lock()
        (texture, cover, ended) = (nil, 0, true)
        lock.unlock()
    }
    /// En cours, même si l'image n'est pas encore prête : le rendu continue de regarder.
    var active: Bool { lock.lock(); defer { lock.unlock() }; return !ended }
    var now: (texture: MTLTexture, frame: CGRect, cover: Double)? {
        lock.lock(); defer { lock.unlock() }
        return texture.map { ($0, frame, cover) }
    }
    func shown() { lock.lock(); drawn += 1; lock.unlock() }

    private static func upload(_ image: CGImage) -> MTLTexture? {
        guard let sheet = OverlayCanvas().sheet(image.width, image.height) else { return nil }
        sheet.context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return sheet.texture
    }
}

/// Les mêmes surfaces, posées sur le bloc de cristal au lieu de la vidéo : la connexion, un échec, la
/// fin. L'app les donne, le fil du bloc les dessine.
public final class OverlayTop: @unchecked Sendable {
    private let lock = NSLock()
    private var pieces: [OverlayPiece] = []
    private var ratio: CGFloat = 1, drawnAt = 0.0
    public init() {}

    public func set(_ pieces: [OverlayPiece]) { lock.lock(); self.pieces = pieces; lock.unlock() }
    /// Pixels par point de l'écran.
    public var scale: CGFloat {
        get { lock.lock(); defer { lock.unlock() }; return ratio }
        set { lock.lock(); ratio = newValue; lock.unlock() }
    }
    /// Un geste compte jusqu'à l'image qui le montre fini.
    public var moving: Bool {
        lock.lock(); defer { lock.unlock() }
        return pieces.contains { p in p.gesture.map { !$0.over(drawnAt) } ?? false }
    }
    /// L'image du bloc, étirée à la cible, puis les surfaces au pixel près.
    public func draw(_ block: MTLTexture, _ target: MTLTexture, _ commands: MTLCommandBuffer) {
        lock.lock()
        let (pieces, scale, now) = (pieces, ratio, CACurrentMediaTime())
        drawnAt = now
        lock.unlock()
        VideoRenderer.compose(block, pieces, scale: Float(scale), now: now, into: target, commands)
        #if DEBUG
        if let shot = shot?(target.width, target.height) { VideoRenderer.compose(block, pieces, scale: Float(scale), now: now, into: shot, commands) }
        #endif
    }
    #if DEBUG
    /// Essai hors écran : la même image, dans une texture que l'on peut lire. Sur le fil du bloc.
    public var shot: ((_ width: Int, _ height: Int) -> MTLTexture?)?
    #endif
}

/// Le bloc de cristal affiche-t-il vraiment ses images ? La garde de la vidéo (`StuckWatch`), pour la connexion,
/// un échec et la fin : deux secondes sans rien de montré, et l'app le sait.
public final class PresentWatch: @unchecked Sendable {
    private let lock = NSLock()
    private var watch = DrawWatch()
    /// Sur le fil du bloc.
    public var onStuck: (() -> Void)?
    public init() {}

    /// Une image va partir ; nil : l'écran n'a pas rendu de surface.
    public func drew(_ drawable: (any MTLDrawable)?) {
        lock.lock()
        let alert = watch.drew(at: CACurrentMediaTime())
        lock.unlock()
        drawable?.addPresentedHandler { [weak self] d in
            guard let self, d.presentedTime > 0 else { return }
            #if DEBUG
            if trialBlind { return }
            #endif
            lock.lock(); watch.seen(); lock.unlock()
        }
        guard alert.tell else { return }
        if alert.log { KyberLog.video.error("bloc : rien de montré en 2 s") }
        onStuck?()
    }
    public func rearm() { lock.lock(); watch.rearm(); lock.unlock() }
    #if DEBUG
    /// Essai : l'écran ne montre plus rien.
    public var trialBlind = false
    #endif
}

/// Le pointeur de l'ordinateur, en mode jeu : peint quand il change de forme, posé où il est.
final class OverlayPointer {
    private let canvas = OverlayCanvas()
    private var sheet: OverlaySheet?, image: CGImage?

    /// `frame` : en points, origine en haut à gauche ; `scale` : pixels par point de l'image.
    func piece(_ shape: CGImage, _ frame: CGRect, scale: CGFloat) -> OverlayPiece? {
        let w = max(1, Int((frame.width * scale).rounded())), h = max(1, Int((frame.height * scale).rounded()))
        if image !== shape || sheet?.texture.width != w || sheet?.texture.height != h {
            guard let s = canvas.sheet(w, h) else { return nil }
            s.context.interpolationQuality = .high
            s.context.draw(shape, in: CGRect(x: 0, y: 0, width: w, height: h))
            (sheet, image) = (s, shape)
        }
        guard let sheet else { return nil }
        var p = OverlayPiece(sheet: sheet, frame: frame)
        p.frosted = false
        return p
    }
}
#endif
