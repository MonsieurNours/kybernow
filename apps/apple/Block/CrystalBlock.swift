// Le bloc de cristal et la plongée (docs/plongee.md), prêts à poser dans un
// écran du Mac, de l'iPhone, de l'iPad ou de l'Apple TV.
//
//     let block = CrystalBlock(place: .init(x: 232, y: 250, side: 318), tint: .spectre, dark: true)
//     CrystalBlockSurface(block)              // derrière l'accueil, plein cadre
//     block.setPicture(lastImage)             // la dernière image de l'ordinateur
//     block.beam(0.5, ms: 150)                // une étape de la connexion
//     block.open()                            // entrer
//     block.videoReady()                      // la vidéo est affichée, sous le bloc
//     block.close()                           // sortir ; repart de là où il en est
//
// Un fil à lui : l'horloge de l'écran et le dessin ne passent pas par le fil
// de l'interface, pour que la plongée reste fluide pendant que le décodeur
// démarre. Rien ne tourne quand rien ne bouge.

import KyberNowBlock
import Metal
import QuartzCore

final class CrystalBlock: @unchecked Sendable {
    enum Tint: UInt8 { case spectre, glacier, rubis }
    enum Shape: UInt8 { case block, stele }
    enum Phase: UInt8 { case rest, lighting, waiting, opening, inside, handing, gone, closing, dimming }
    enum Startup: UInt8 { case normal, first, title }
    typealias Place = KnBlockPlace

    /// Prévenu sur le fil de l'interface à chaque changement de phase.
    var onPhase: ((Phase) -> Void)?
    /// Chaque image dessinée, sur le fil du bloc : mesures seulement.
    var onFrame: ((KnBlockFrame) -> Void)?
    /// Durée de chaque rendu sur la carte graphique, en ms, sur un fil de Metal : mesures seulement.
    var onRender: ((Double) -> Void)?

    let layer = CAMetalLayer()
    private let lock = NSLock()
    private let state: OpaquePointer
    private let engine: CrystalBlockEngine?
    private var look = CrystalBlockEngine.Look()
    private var size = CGSize.zero
    private var ready = false
    /// L'état a changé depuis le dernier dessin.
    private var dirty = false
    /// Une image à poser au prochain dessin (nulle : aucune), et celle à remettre au retour d'une session.
    private var pending: MTLTexture??
    private var picture: MTLTexture?
    private var pictureOrder = 0
    private var phase = Phase.rest
    private var resting = false

    /// Faux sans Metal : montrer `CrystalBlockImage` à la place.
    var isUsable: Bool { engine != nil }

    /// `assets` : où lire les images des produits. D'office, celles de l'app, à plat dans ses ressources.
    init(shape: Shape = .block, place: Place, tint: Tint = .spectre, dark: Bool = true,
         assets: @escaping CrystalBlockEngine.Assets = { Bundle.main.url(forResource: $0, withExtension: "webp") }) {
        state = kn_block_new(shape.rawValue, tint.rawValue, dark, place)
        engine = try? CrystalBlockEngine(assets: assets)
        look = .init(stele: shape == .stele, glacier: tint == .glacier, dark: dark)
        layer.device = engine?.device
        layer.pixelFormat = CrystalBlockEngine.pixelFormat
        layer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)   // comme la vidéo SDR : pas de saut de couleur
        layer.framebufferOnly = true
        layer.isOpaque = true
        layer.actions = ["contents": NSNull(), "bounds": NSNull(), "position": NSNull(), "hidden": NSNull(), "opaque": NSNull()]
        // Les textures, hors du fil de l'interface : une trentaine de millisecondes.
        CrystalBlockClock.shared.perform { [weak self] in self?.load() }
    }

    deinit {
        clock?.invalidate()
        kn_block_free(state)
    }

    private func load() {
        let (look, images) = lock.withLock { (self.look, launching || self.look.stele) }
        if !look.stele { try? engine?.prepare(look, live: true) }
        if images { try? engine?.prepare(look, live: false) }
        lock.withLock { ready = true }
        wake()
    }

    // MARK: - Appels

    /// Change l'état, puis redemande une image.
    private func change(_ body: () -> Void) {
        lock.withLock { body(); dirty = true }
        wake()
    }

    /// La même, si l'appel a changé quelque chose : une souris qui passe ne réveille pas un bloc ouvert.
    private func maybe(_ body: () -> Bool) {
        let changed = lock.withLock { let c = body(); if c { dirty = true }; return c }
        if changed { wake() }
    }

    func setDark(_ on: Bool) { change { look.dark = on; kn_block_set_dark(state, on) } }
    func setLook(_ shape: Shape, _ tint: Tint) {
        change {
            look.stele = shape == .stele
            look.glacier = tint == .glacier
            kn_block_set_look(state, shape.rawValue, tint.rawValue)
        }
    }
    func setVeil(_ v: Double) { change { kn_block_set_veil(state, v) } }
    func setFixed(_ on: Bool) { change { kn_block_set_fixed(state, on) } }
    /// En images plutôt que vivant.
    func setPictures(_ on: Bool) { change { kn_block_set_pictures(state, on) } }
    func setReduced(_ on: Bool) { change { kn_block_set_reduced(state, on) } }
    /// Où la session montre la vidéo, en points de la surface : l'image de la plongée finit exactement là.
    func setStage(_ r: CGRect?) { change { kn_block_set_stage(state, r.map { KnBlockRect(x: $0.minX, y: $0.minY, width: $0.width, height: $0.height) } ?? KnBlockRect()) } }
    func setAlive(_ on: Bool) { change { kn_block_set_alive(state, on) } }
    func setPart(_ part: Double, ms: Double = 420) { change { kn_block_set_part(state, part, ms) } }
    func setPlace(_ p: Place) { change { kn_block_set_place(state, p) } }
    func move(to p: Place, ms: Double) { change { kn_block_move_to(state, p, ms) } }
    /// Le pointeur sur la surface, origine en haut ; `nil` : sorti.
    func pointer(_ p: CGPoint?) { maybe { p.map { kn_block_pointer(state, $0.x, $0.y) } ?? kn_block_pointer_left(state) } }
    /// Penche le bloc sans pointeur : télécommande, doigt qui glisse (`now`). 1 vaut neuf degrés.
    func lean(x: Double, y: Double, now: Bool = false) { maybe { kn_block_lean(state, x, y, now) } }

    func beam(_ share: Double, ms: Double) { change { kn_block_beam(state, share, ms) } }
    func open() { change { kn_block_open(state) } }
    func videoReady() {
        layer.isOpaque = false
        change { kn_block_video_ready(state) }
    }
    func close(to p: Place? = nil) { change { if let p { kn_block_close_to(state, p) } else { kn_block_close(state) } } }
    /// Fige le trait et l'ouverture : vitrine des captures.
    func pose(beam: Double, opening: Double) { change { kn_block_pose(state, beam, opening) } }
    /// Le démarrage de l'app, depuis la place du bloc sur l'image fixe du système. À appeler avant la première image.
    func startup(_ kind: Startup, from: Place, to: Place) { change { launching = true; kn_block_startup(state, kind.rawValue, from, to) } }
    /// Opacité de l'accueil et sa descente restante, à `ms` de la première image.
    static func home(first: Bool = false, at ms: Double) -> (opacity: Double, shift: Double) {
        var o = 0.0, s = 0.0
        kn_block_home_at(first, ms, &o, &s)
        return (o, s)
    }

    /// La dernière image de l'ordinateur ; `nil` : aucune. Réduite et envoyée à la carte hors du fil de l'interface.
    func setPicture(_ image: CGImage?) {
        let order = lock.withLock { pictureOrder += 1; return pictureOrder }
        CrystalBlockClock.shared.perform { [weak self] in
            guard let self else { return }
            let t = image.flatMap { self.engine?.makePicture($0) }
            self.change {
                guard order == self.pictureOrder else { return }
                self.picture = t
                self.pending = .some(t)
                kn_block_set_picture(self.state, Double(t?.width ?? 0), Double(t?.height ?? 0))
            }
        }
    }

    // MARK: - Horloge

    /// Le démarrage commence par le bloc en images.
    private var launching = false
    /// Sur le fil du bloc seulement, comme le moteur.
    private var clock: CADisplayLink?
    private var waking = false
    private var attached = false

    /// La vue donne l'horloge de son écran, ou la retire en quittant la fenêtre. Sur le fil de l'interface.
    func attach(_ make: ((Any, Selector) -> CADisplayLink?)?) {
        let link = make?(CrystalBlockProxy(self), #selector(CrystalBlockProxy.tick(_:)))
        link?.isPaused = true
        CrystalBlockClock.shared.perform { [weak self] in
            guard let self else { link?.invalidate(); return }
            self.clock?.invalidate()
            self.clock = link
            link?.add(to: .current, forMode: .common)
            self.lock.withLock { self.waking = false; self.attached = link != nil }
            self.wake()
        }
    }

    /// La taille de la surface, en points, et les pixels par point de l'écran.
    func resize(_ s: CGSize, scale: CGFloat) {
        guard s.width > 0, s.height > 0 else { return }
        change {
            size = s
            layer.contentsScale = scale
            kn_block_set_surface(state, s.width, s.height, scale)
        }
    }

    /// Relance l'horloge si elle dort.
    private func wake() {
        let go = lock.withLock { () -> Bool in
            guard ready, attached, !waking, size.width > 0 else { return false }
            waking = true
            return true
        }
        if go { CrystalBlockClock.shared.perform { [weak self] in self?.clock?.isPaused = false } }
    }

    fileprivate func tick(_ link: CADisplayLink) {
        guard let engine else { return link.isPaused = true }
        var frame = KnBlockFrame()
        // Le verrou ne couvre que le calcul : attendre une surface libre ne retient jamais l'interface.
        let (look, next, last) = lock.withLock {
            kn_block_tick(state, link.targetTimestamp * 1000, &frame)
            launching = false
            dirty = false
            defer { pending = nil }
            return (self.look, pending, picture)
        }
        if frame.capture { engine.capture() }
        if let next { engine.setPicture(next) }
        let now = Phase(rawValue: frame.phase) ?? .rest
        var missed = false
        if now == .gone {
            if !resting {
                // La vidéo a pris la place : la surface ne garde plus qu'un pixel transparent.
                resting = true
                engine.rest()
                layer.drawableSize = CGSize(width: 1, height: 1)
                if let d = layer.nextDrawable() { engine.draw(frame, look, to: d.texture, present: d) }
                engine.rest()
            }
        } else {
            if resting { resting = false; engine.setPicture(last) }
            let s = CGSize(width: Int(frame.width), height: Int(frame.height))
            if layer.drawableSize != s { layer.drawableSize = s }
            if let d = layer.nextDrawable() {
                engine.draw(frame, look, to: d.texture, present: d) { [weak self] ms in
                    guard let self else { return }
                    self.onRender?(ms)
                    if frame.moving { self.lock.withLock { _ = kn_block_rendered(self.state, ms) } }
                }
            } else {
                missed = true
            }
        }
        // Un appel venu pendant le dessin a pu changer l'état : l'horloge fait alors un tour de plus.
        lock.withLock {
            let more = frame.moving || missed || dirty
            dirty = false
            if !more { waking = false; link.isPaused = true }
        }
        onFrame?(frame)
        if now != phase {
            phase = now
            DispatchQueue.main.async { [self] in
                if now != .opening, now != .inside, now != .handing, now != .gone { layer.isOpaque = true }
                onPhase?(now)
            }
        }
    }
}

/// L'horloge garde sa cible en vie : elle ne doit pas garder le bloc.
private final class CrystalBlockProxy: NSObject {
    weak var block: CrystalBlock?
    init(_ b: CrystalBlock) { block = b }
    @objc func tick(_ link: CADisplayLink) {
        if let block { block.tick(link) } else { link.invalidate() }
    }
}

/// Le fil des blocs : une boucle qui dort tant que rien ne bouge.
private final class CrystalBlockClock: Thread {
    static let shared: CrystalBlockClock = { let t = CrystalBlockClock(); t.name = "KyberNow bloc"; t.qualityOfService = .userInteractive; t.start(); return t }()
    private var loop: CFRunLoop?
    private let started = DispatchSemaphore(value: 0)

    override func main() {
        loop = CFRunLoopGetCurrent()
        // Une source qui ne vient jamais : la boucle attend au lieu de finir.
        RunLoop.current.add(Port(), forMode: .common)
        started.signal()
        while true { CFRunLoopRun() }
    }

    func perform(_ body: @escaping () -> Void) {
        if loop == nil { started.wait(); started.signal() }
        CFRunLoopPerformBlock(loop, CFRunLoopMode.commonModes.rawValue, body)
        CFRunLoopWakeUp(loop)
    }
}
