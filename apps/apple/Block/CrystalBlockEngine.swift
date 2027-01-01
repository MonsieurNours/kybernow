// Le moteur Metal du bloc de cristal et de la plongée (docs/plongee.md) : les
// programmes et les textures, une fois pour toute l'app (`CrystalBlockLibrary`),
// puis l'image et l'instantané de chaque bloc (`CrystalBlockEngine`). Il ne sait rien des gestes : le
// calcul commun (kybernow_rules::block, par KyberNowBlock) lui donne chaque
// image. Même programme que partout : brand/v3/source/plongee.

import CoreGraphics
import Foundation
import ImageIO
import KyberNowBlock
import Metal

/// Les programmes et les textures, partagés par tous les blocs de l'app. Sur le fil du bloc seulement.
final class CrystalBlockLibrary {
    /// Une image des produits (brand/v3/produits/plongee, stele) par son nom de fichier, sans extension.
    typealias Assets = (String) -> URL?

    enum Failure: Error { case noMetal, unreadable(String) }

    static let pixelFormat = MTLPixelFormat.bgra8Unorm
    /// Le programme ; un essai le change pour mesurer un tout premier lancement.
    static var source = BlockProgram.source
    private static weak var current: CrystalBlockLibrary?

    /// Celle de l'app, tant qu'un bloc s'en sert.
    static func shared(_ assets: @escaping Assets) throws -> CrystalBlockLibrary {
        if let current { return current }
        let l = try CrystalBlockLibrary(assets: assets)
        current = l
        return l
    }

    let device: MTLDevice
    fileprivate let queue: MTLCommandQueue
    fileprivate let pipelines: [MTLRenderPipelineState]
    fileprivate let veil: MTLRenderPipelineState
    fileprivate let black: MTLTexture
    private let assets: Assets
    private(set) var textures: [String: MTLTexture] = [:]

    /// Compile le programme : jusqu'à une demi-seconde au tout premier lancement, deux millisecondes ensuite (le système le
    /// garde). Jamais sur le fil de l'interface.
    init(device: MTLDevice? = MTLCreateSystemDefaultDevice(), assets: @escaping Assets) throws {
        guard let device, let queue = device.makeCommandQueue() else { throw Failure.noMetal }
        self.device = device
        self.queue = queue
        self.assets = assets
        let library = try device.makeLibrary(source: Self.source, options: nil)
        func pipeline(_ name: String, over: Bool = false) throws -> MTLRenderPipelineState {
            let d = MTLRenderPipelineDescriptor()
            d.vertexFunction = library.makeFunction(name: "bloc_sommets")
            d.fragmentFunction = library.makeFunction(name: name)
            let c = d.colorAttachments[0]!
            c.pixelFormat = Self.pixelFormat
            if over {
                c.isBlendingEnabled = true
                c.sourceRGBBlendFactor = .sourceAlpha
                c.destinationRGBBlendFactor = .oneMinusSourceAlpha
                c.sourceAlphaBlendFactor = .zero
                c.destinationAlphaBlendFactor = .one
            }
            return try device.makeRenderPipelineState(descriptor: d)
        }
        pipelines = [try pipeline("bloc_vivant"), try pipeline("bloc_images")]
        veil = try pipeline("bloc_instantane", over: true)
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 1, height: 1, mipmapped: false)
        guard let t = device.makeTexture(descriptor: d) else { throw Failure.noMetal }
        t.replace(region: MTLRegionMake2D(0, 0, 1, 1), mipmapLevel: 0, withBytes: [0, 0, 0, 255] as [UInt8], bytesPerRow: 4)
        black = t
        // Le système manque de mémoire : les textures se relisent, une trentaine de millisecondes.
        let pressure = DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical], queue: .main)
        pressure.setEventHandler { CrystalBlockClock.shared.perform { CrystalBlockLibrary.current?.trim() } }
        pressure.activate()
        self.pressure = pressure
    }

    private let pressure: DispatchSourceMemoryPressure
    deinit { pressure.cancel() }

    /// Rend les textures ; le prochain dessin les relit.
    func trim() { textures = [:] }

    /// Lit d'avance ce que demandera un bloc.
    func prepare(_ look: CrystalBlockEngine.Look, live: Bool) throws {
        for name in look.names(live: live) where !name.isEmpty { _ = try texture(name) }
    }

    fileprivate func texture(_ name: String) throws -> MTLTexture {
        if let t = textures[name] { return t }
        let exact = name.hasPrefix("carte-")
        guard let image = image(name), let t = Self.raw(image).flatMap({ upload($0, image.width, image.height, mips: !exact) }) else { throw Failure.unreadable(name) }
        textures[name] = t
        return t
    }

    /// Une image des produits, décodée par le système.
    static func image(_ name: String, _ assets: Assets) -> CGImage? {
        assets(name).flatMap { CGImageSourceCreateWithURL($0 as CFURL, nil) }.flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) }
    }
    private func image(_ name: String) -> CGImage? { Self.image(name, assets) }

    /// Les octets du fichier, tels quels : ni alpha multiplié, ni conversion de couleur.
    private static func raw(_ image: CGImage) -> [UInt8]? {
        let w = image.width, h = image.height, row = image.bytesPerRow, step = image.bitsPerPixel / 8
        guard image.bitsPerComponent == 8, step == 3 || step == 4, let data = image.dataProvider?.data as Data?, data.count >= row * (h - 1) + w * step else { return nil }
        let little = image.byteOrderInfo == .order32Little
        let first: Bool, alpha: Bool
        switch image.alphaInfo {
        case .first, .premultipliedFirst: (first, alpha) = (true, true)
        case .noneSkipFirst: (first, alpha) = (true, false)
        case .last, .premultipliedLast: (first, alpha) = (false, true)
        default: (first, alpha) = (false, false)
        }
        let multiplied = image.alphaInfo == .premultipliedFirst || image.alphaInfo == .premultipliedLast
        // Place du rouge, du vert, du bleu et de l'alpha dans un pixel.
        var at = first ? [1, 2, 3, 0] : [0, 1, 2, 3]
        if little { at = at.map { 3 - $0 } }
        var out = [UInt8](repeating: 255, count: w * h * 4)
        data.withUnsafeBytes { (p: UnsafeRawBufferPointer) in
            for y in 0 ..< h {
                for x in 0 ..< w {
                    let i = y * row + x * step, o = (y * w + x) * 4
                    let a = alpha ? Int(p[i + at[3]]) : 255
                    for k in 0 ..< 3 {
                        let v = Int(p[i + at[k]])
                        out[o + k] = UInt8(multiplied && a > 0 ? min(255, (v * 255 + a / 2) / a) : v)
                    }
                    out[o + 3] = UInt8(a)
                }
            }
        }
        return out
    }

    private func upload(_ bytes: [UInt8], _ w: Int, _ h: Int, mips: Bool) -> MTLTexture? {
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: w, height: h, mipmapped: mips)
        guard let t = device.makeTexture(descriptor: d) else { return nil }
        t.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: bytes, bytesPerRow: w * 4)
        if mips, let c = queue.makeCommandBuffer(), let b = c.makeBlitCommandEncoder() {
            b.generateMipmaps(for: t)
            b.endEncoding()
            c.commit()
        }
        return t
    }

    /// L'image de l'ordinateur, ramenée en sRGB et à 1920 pixels de large au plus.
    func makePicture(_ image: CGImage) -> MTLTexture? {
        let k = min(1, 1920 / Double(image.width)), w = Int((Double(image.width) * k).rounded()), h = max(1, Int((Double(image.height) * k).rounded()))
        var bytes = [UInt8](repeating: 0, count: w * h * 4)
        let done = bytes.withUnsafeMutableBytes { p -> Bool in
            guard let c = CGContext(data: p.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return false }
            c.interpolationQuality = .high
            c.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        return done ? upload(bytes, w, h, mips: true) : nil
    }
}

/// Un bloc à l'écran : son image de l'ordinateur et son instantané. Sur le fil du bloc seulement.
final class CrystalBlockEngine {
    /// Ce qui décide des images d'un bloc.
    struct Look: Equatable {
        var stele = false, glacier = false, dark = true
        /// Dans l'ordre du programme : im, cx, cy, gc, dc, lu, fa, de, so.
        func names(live isLive: Bool) -> [String] {
            if isLive { return ["", "carte-x", "carte-y", "g-cle", "d-cle", "lumiere", "facettes", "", ""] }
            let theme = dark ? "nuit" : "jour", tint = glacier ? "glacier" : "spectre"
            return ["", "", "", "g-\(theme)", stele ? "d-rubis-\(theme)" : "d-\(tint)-\(theme)", "", "", "d-eteint-\(theme)", "sol-\(tint)"]
        }
    }

    let library: CrystalBlockLibrary
    private var picture: MTLTexture?
    private var snapshot: MTLTexture?
    private var before: (frame: KnBlockFrame, look: Look)?
    /// L'image du bloc seul, quand quelque chose se pose par-dessus (Mac).
    private var under: MTLTexture?

    init(_ library: CrystalBlockLibrary) { self.library = library }

    func setPicture(_ texture: MTLTexture?) { picture = texture }

    /// Garde l'image précédente telle qu'elle était : à appeler quand `capture` est vrai, avant de changer l'image de l'ordinateur.
    func capture() throws {
        guard let before, let c = library.queue.makeCommandBuffer() else { return }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: CrystalBlockLibrary.pixelFormat, width: Int(before.frame.width), height: Int(before.frame.height), mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]
        d.storageMode = .private
        guard let t = library.device.makeTexture(descriptor: d) else { return }
        var f = before.frame
        f.cover = 1
        try encode(f, before.look, to: t, in: c)
        c.commit()
        snapshot = t
    }

    /// Ce qui se pose sur l'image du bloc : il la reçoit, et remplit la cible, à la définition qu'il veut.
    typealias Over = (_ block: MTLTexture, _ target: MTLTexture, _ commands: MTLCommandBuffer) -> Void

    /// Dessine une image. `present` : la surface de la fenêtre ; `timed` reçoit la durée du rendu sur la carte, en ms.
    @discardableResult
    func draw(_ frame: KnBlockFrame, _ look: Look, to target: MTLTexture, over: Over? = nil, present: MTLDrawable? = nil, timed: ((Double) -> Void)? = nil) throws -> MTLCommandBuffer? {
        guard let c = library.queue.makeCommandBuffer() else { return nil }
        if let over, let sheet = sheet(frame) {
            try encode(frame, look, to: sheet, in: c)
            over(sheet, target, c)
        } else {
            under = nil
            try encode(frame, look, to: target, in: c)
        }
        if let present { c.present(present) }
        if let timed { c.addCompletedHandler { timed(($0.gpuEndTime - $0.gpuStartTime) * 1000) } }
        c.commit()
        if frame.fade <= 0 { snapshot = nil }
        before = (frame, look)
        return c
    }

    private func sheet(_ frame: KnBlockFrame) -> MTLTexture? {
        let w = Int(frame.width), h = Int(frame.height)
        if let under, under.width == w, under.height == h { return under }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: CrystalBlockLibrary.pixelFormat, width: w, height: h, mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]
        d.storageMode = .private
        under = library.device.makeTexture(descriptor: d)
        return under
    }

    private func encode(_ frame: KnBlockFrame, _ look: Look, to target: MTLTexture, in c: MTLCommandBuffer) throws {
        let isLive = frame.program == 0, names = look.names(live: isLive)
        let textures = try names.map { $0.isEmpty ? library.black : try library.texture($0) }
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = target
        pass.colorAttachments[0].loadAction = .dontCare
        pass.colorAttachments[0].storeAction = .store
        guard let e = c.makeRenderCommandEncoder(descriptor: pass) else { return }
        var n = withUnsafeBytes(of: frame.n) { Array($0.bindMemory(to: Float.self)) }
        n[30] = Float(textures[3].width)
        n += [frame.cover, frame.fade, 0, 0]
        for (i, t) in textures.enumerated() { e.setFragmentTexture(i == 0 ? picture ?? library.black : t, index: i) }
        e.setFragmentBytes(n, length: n.count * 4, index: 0)
        e.setRenderPipelineState(library.pipelines[isLive ? 0 : 1])
        e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        if frame.fade > 0, let snapshot {
            e.setRenderPipelineState(library.veil)
            e.setFragmentTexture(snapshot, index: 0)
            e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        }
        e.endEncoding()
    }

    /// La session couvre l'écran : rend l'image et l'instantané ; les textures du bloc restent, pour revenir sans attendre.
    func rest() {
        picture = nil
        snapshot = nil
        before = nil
        under = nil
    }
}
