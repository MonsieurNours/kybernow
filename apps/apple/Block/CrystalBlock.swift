// Le bloc de cristal et la plongée (docs/plongee.md), prêts à poser dans un
// écran du Mac, de l'iPhone, de l'iPad ou de l'Apple TV.
//
//     let block = CrystalBlock(place: .init(x: 232, y: 250, side: 318), tint: .spectre, dark: true)
//     CrystalBlockSurface(block)              // derrière l'accueil, plein cadre
//     block.setPicture(lastImage)             // la dernière image de l'ordinateur
//     block.step(2, of: 3)                    // l'étape 2 d'une connexion est en cours (CrystalSteps le fait seul)
//     block.open()                            // entrer
//     block.videoReady()                      // la vidéo est affichée, sous le bloc
//     block.close()                           // sortir ; repart de là où il en est
//
// Un fil à lui : l'état, l'horloge de l'écran et le dessin n'en sortent pas,
// pour que la plongée reste fluide pendant que le décodeur démarre. Les appels,
// d'où qu'ils viennent, y prennent leur tour dans l'ordre : fermer après avoir
// donné une image ferme après elle. Rien ne tourne quand rien ne bouge.
//
// Quoi qu'il arrive au dessin (pas de Metal, image illisible, fenêtre cachée),
// les phases avancent et `onPhase` est appelé : une connexion ne l'attend jamais.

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

    /// À poser dans la vue. Vide et cachée pendant la session : elle n'ajoute rien au chemin de la vidéo.
    let layer = CALayer()

    // Tout ce qui suit : sur le fil du bloc seulement.
    private let state: OpaquePointer
    private let assets: CrystalBlockLibrary.Assets
    private var look: CrystalBlockEngine.Look
    private(set) var engine: CrystalBlockEngine?
    private var metal: CAMetalLayer?
    private var still: CrystalBlockStill?
    /// Sur Mac, une seule couche Metal présente à la fois : au passage à la vidéo, la dernière image du
    /// bloc devient une couche ordinaire, et c'est elle qui s'efface (`hand`).
    #if os(macOS)
    private static let single = true
    #else
    private static let single = false
    #endif
    private var last: CALayer?
    /// Qui porte cette dernière image pendant qu'elle s'efface (la passe de la vidéo) : à chaque image,
    /// l'image, sa place et son opacité. Vrai : il la montre, la couche s'en va. Nil : la couche s'efface seule.
    private var carrier: ((_ image: CGImage, _ at: CGRect, _ cover: Double) -> Bool)?
    private var stage: CGRect?
    #if os(macOS)
    /// Des textes et des surfaces tracés dans l'image du bloc, à la définition de l'écran (docs/surimpressions-mac.md).
    struct Top {
        /// Pixels par point de l'écran : le bloc, lui, se dessine plus petit.
        let scale: () -> CGFloat
        /// Un geste est en cours : l'image suivante aussi.
        let moving: () -> Bool
        let draw: CrystalBlockEngine.Over
    }
    private var top: Top?
    /// Le bloc ne se dessine plus (images fixes) : il ne porte plus rien. Sur le fil de l'interface.
    var onFall: (() -> Void)?
    /// Chaque image qui part, ou nil quand l'écran n'a pas rendu de surface : pour savoir s'il les montre. Sur le fil du bloc.
    var onDrawable: ((CAMetalDrawable?) -> Void)?
    /// L'écran ne montre plus rien : plus d'image vers lui. Les phases avancent quand même.
    private var halted = false
    #endif
    /// Le dessin est en panne : l'image fixe est là pour de bon, pas seulement le temps que la vignette grandisse.
    private var failed = false
    private var size = CGSize.zero
    private var scale: CGFloat = 1
    /// L'image de l'ordinateur, et sa version pour la carte.
    private var image: CGImage?
    private var picture: MTLTexture?
    private var laid = false
    private var phase = Phase.rest
    private var covered = true
    private var clock: CADisplayLink?
    /// Une seconde horloge, lente : quand celle de l'écran s'arrête (fenêtre cachée, vue pas encore posée), l'état avance quand même.
    private var spare: CFRunLoopTimer?
    private var beat = 0.0
    /// Demander une surface peut retenir une seconde quand la fenêtre est cachée : sur une file à ce bloc, jamais sur le fil partagé.
    private let surfaces = DispatchQueue(label: "KyberNow bloc, surface", qos: .userInteractive)
    private var asking = false
    private var latest: KnBlockFrame?
    private var dirty = false

    /// `assets` : où lire les images des produits. D'office, celles de l'app, à plat dans ses ressources.
    init(shape: Shape = .block, place: Place, tint: Tint = .spectre, dark: Bool = true,
         assets: @escaping CrystalBlockLibrary.Assets = { Bundle.main.url(forResource: $0, withExtension: "webp") }) {
        state = kn_block_new(shape.rawValue, tint.rawValue, dark, place)
        look = .init(stele: shape == .stele, glacier: tint == .glacier, dark: dark)
        self.assets = assets
        layer.actions = ["sublayers": NSNull(), "bounds": NSNull(), "position": NSNull(), "hidden": NSNull(), "opacity": NSNull()]
        // Compiler et lire les textures : hors du fil de l'interface, avant tout autre appel.
        CrystalBlockClock.shared.perform { [weak self] in self?.load() }
    }

    deinit {
        let clock = clock, spare = spare
        CrystalBlockClock.shared.perform {
            clock?.invalidate()
            if let spare { CFRunLoopTimerInvalidate(spare) }
        }
        kn_block_free(state)
    }

    private func load() {
        let wants = kn_block_wants(state)
        // Une vignette ne demande rien : l'image fixe, sans moteur.
        guard wants != 0 else { return fix() }
        do {
            let library = try CrystalBlockLibrary.shared(assets)
            if wants & 1 != 0 { try library.prepare(look, live: true) }
            if wants & 2 != 0 { try library.prepare(look, live: false) }
            engine = CrystalBlockEngine(library)
            picture = image.flatMap { library.makePicture($0) }
            laid = false
            if let s = still {
                // La vignette a grandi : le dessin prend la place de l'image fixe.
                still = nil
                CrystalBlockStill.quietly { s.layer.removeFromSuperlayer(); layer.isHidden = false }
            }
        } catch {
            NSLog("bloc : %@", String(describing: error))
            fall()
        }
    }

    /// Rien ne peut être dessiné : les images fixes, et des fondus à la place des gestes.
    private func fall() {
        failed = true
        kn_block_set_still(state, true)
        fix()
        #if os(macOS)
        DispatchQueue.main.async { [weak self] in self?.onFall?() }
        #endif
    }

    /// Les images fixes prennent la place du dessin : une panne, ou une vignette.
    private func fix() {
        engine = nil
        picture = nil
        latest = nil
        guard still == nil else { return }
        let s = CrystalBlockStill(assets)
        s.setPicture(image)
        still = s
        CrystalBlockStill.quietly {
            metal?.removeFromSuperlayer()
            metal = nil
            last?.removeFromSuperlayer()
            last = nil
            layer.addSublayer(s.layer)
        }
    }

    // MARK: - Appels

    /// À son tour sur le fil du bloc, puis une image. Faux : rien n'a changé, on ne redessine pas.
    private func call(_ body: @escaping (CrystalBlock) -> Bool) {
        CrystalBlockClock.shared.perform { [weak self] in
            guard let self, body(self) else { return }
            // Créé en vignette, ou à zéro avant la mise en page, et agrandi depuis.
            if self.still != nil, !self.failed, kn_block_wants(self.state) != 0 { self.load() }
            self.dirty = true
            self.wake()
        }
    }
    private func change(_ body: @escaping (CrystalBlock) -> Void) { call { body($0); return true } }

    func setDark(_ on: Bool) { change { $0.look.dark = on; kn_block_set_dark($0.state, on) } }
    func setLook(_ shape: Shape, _ tint: Tint) {
        change {
            $0.look.stele = shape == .stele
            $0.look.glacier = tint == .glacier
            kn_block_set_look($0.state, shape.rawValue, tint.rawValue)
        }
    }
    func setVeil(_ v: Double) { change { kn_block_set_veil($0.state, v) } }
    func setFixed(_ on: Bool) { change { kn_block_set_fixed($0.state, on) } }
    /// En images plutôt que vivant.
    func setPictures(_ on: Bool) { change { kn_block_set_pictures($0.state, on) } }
    func setReduced(_ on: Bool) { change { kn_block_set_reduced($0.state, on) } }
    /// Où la session montre la vidéo, en points de la surface : l'image de la plongée finit exactement là.
    func setStage(_ r: CGRect?) {
        let a = r.map { KnBlockRect(x: $0.minX, y: $0.minY, width: $0.width, height: $0.height) } ?? KnBlockRect()
        change { kn_block_set_stage($0.state, a); $0.still?.stage = r; $0.stage = r }
    }
    /// Mac : la dernière image du bloc s'efface dans l'image de la vidéo, pas dans une couche au-dessus.
    func setCarrier(_ c: ((_ image: CGImage, _ at: CGRect, _ cover: Double) -> Bool)?) { change { $0.carrier = c } }
    #if os(macOS)
    /// Nil : le bloc seul, comme sur les autres appareils.
    func setTop(_ t: Top?) { change { $0.top = t } }
    func setHalted(_ on: Bool) { change { $0.halted = on } }
    #endif
    func setAlive(_ on: Bool) { change { kn_block_set_alive($0.state, on) } }
    /// À demi éteint, pour les pages d'attente et d'échec : de 0, éteint, à 1, en ligne ; même courbe que `setAlive`.
    func setLife(_ life: Double, ms: Double = 700) { change { kn_block_set_life($0.state, life, ms) } }
    func setPart(_ part: Double, ms: Double = 420) { change { kn_block_set_part($0.state, part, ms) } }
    func setPlace(_ p: Place) { change { kn_block_set_place($0.state, p) } }
    func move(to p: Place, ms: Double) { change { kn_block_move_to($0.state, p, ms) } }
    /// Le pointeur sur la surface, origine en haut ; `nil` : sorti.
    func pointer(_ p: CGPoint?) { call { b in p.map { kn_block_pointer(b.state, $0.x, $0.y) } ?? kn_block_pointer_left(b.state) } }
    /// Penche le bloc sans pointeur : télécommande, doigt qui glisse (`now`). 1 vaut neuf degrés.
    func lean(x: Double, y: Double, now: Bool = false) { call { kn_block_lean($0.state, x, y, now) } }

    /// L'étape `n` d'une connexion est en cours, à partir de 1 : le trait s'allume par parts et une lueur parcourt la coupe,
    /// jusqu'à `open` (fin du trait en 120 ms) ou `close`.
    func step(_ n: Int, of count: Int) { change { kn_block_step($0.state, UInt32(max(1, n)), UInt32(max(1, count))) } }
    /// Le trait seul, jusqu'à une part de la coupe, à vitesse égale.
    func beam(_ share: Double, ms: Double) { change { kn_block_beam($0.state, share, ms) } }
    func open() { change { kn_block_open($0.state) } }
    /// Avant, pendant ou après l'ouverture : retenu jusqu'à `close`.
    func videoReady() { change { kn_block_video_ready($0.state) } }
    func close(to p: Place? = nil) { change { b in if let p { kn_block_close_to(b.state, p) } else { kn_block_close(b.state) } } }
    /// Fige le trait et l'ouverture : vitrine des captures.
    func pose(beam: Double, opening: Double) { change { kn_block_pose($0.state, beam, opening) } }
    /// Le démarrage de l'app, depuis la place du bloc sur l'image fixe du système. À appeler avant la première image.
    func startup(_ kind: Startup, from: Place, to: Place) {
        change {
            kn_block_startup($0.state, kind.rawValue, from, to)
            // Les images de la première image, avant l'animation.
            try? $0.engine?.library.prepare($0.look, live: false)
        }
    }
    /// Un écran en plus (docs/ecran-en-plus.md) : à cheval sur le bord gauche (`right` : droit) par où l'image
    /// entre. S'y rendre par `move(to:ms:)` en `edgeMove`, puis `open()` et `close(to:)` comme à une connexion.
    static func edge(right: Bool, in size: CGSize) -> Place { kn_block_edge_place(right, size.width, size.height) }
    static let edgeMove = KN_BLOCK_EDGE_MOVE
    #if DEBUG
    /// Vitrine : l'horloge avance jusqu'à cet instant, puis s'arrête. Avant la première image.
    func hold(at ms: Double) { change { $0.held = ms } }
    private var held: Double?
    private var played = -16.0
    #endif
    /// Opacité de l'accueil et sa descente restante, à `ms` de la première image.
    static func home(first: Bool = false, at ms: Double) -> (opacity: Double, shift: Double) {
        var o = 0.0, s = 0.0
        kn_block_home_at(first, ms, &o, &s)
        return (o, s)
    }

    /// La dernière image de l'ordinateur ; `nil` : aucune. Les appels faits ensuite prennent effet après elle.
    func setPicture(_ image: CGImage?) {
        change { b in
            b.image = image
            b.still?.setPicture(image)
            b.picture = image.flatMap { b.engine?.library.makePicture($0) }
            b.laid = false
            // Au niveau fixe, la taille du fichier suffit.
            kn_block_set_picture(b.state, Double(b.picture?.width ?? image?.width ?? 0), Double(b.picture?.height ?? image?.height ?? 0))
        }
    }

    // MARK: - Horloge

    /// La vue donne l'horloge de son écran, ou la retire en quittant la fenêtre. Sur le fil de l'interface.
    func attach(_ make: ((Any, Selector) -> CADisplayLink?)?) {
        let link = make?(CrystalBlockProxy(self), #selector(CrystalBlockProxy.tick(_:)))
        link?.isPaused = true
        CrystalBlockClock.shared.perform { [weak self] in
            guard let self else { link?.invalidate(); return }
            self.clock?.invalidate()
            self.clock = link
            link?.add(to: .current, forMode: .common)
            self.dirty = true
            self.wake()
        }
    }

    /// La taille de la surface, en points, et les pixels par point de l'écran.
    func resize(_ s: CGSize, scale: CGFloat) {
        guard s.width > 0, s.height > 0 else { return }
        change {
            $0.size = s
            $0.scale = scale
            kn_block_set_surface($0.state, s.width, s.height, scale)
        }
    }

    /// Relance les horloges si elles dorment.
    private func wake() {
        clock?.isPaused = false
        guard spare == nil else { return }
        beat = CACurrentMediaTime()
        let t = CFRunLoopTimerCreateWithHandler(nil, CFAbsoluteTimeGetCurrent() + 0.1, 0.05, 0, 0) { [weak self] _ in
            guard let self, CACurrentMediaTime() - self.beat > 0.1 else { return }
            // Fenêtre cachée, au repos : rien ne presse, un démarrage attend d'être vu. Cette
            // horloge s'arrête ; le prochain appel, ou la fenêtre revenue (`refresh`), la relance.
            guard kn_block_phase(self.state) != 0 else { return self.rest() }
            self.step(CACurrentMediaTime(), draws: false)
        }
        CFRunLoopAddTimer(CFRunLoopGetCurrent(), t, .commonModes)
        spare = t
    }

    private func sleep() {
        clock?.isPaused = true
        rest()
    }

    private func rest() {
        if let spare { CFRunLoopTimerInvalidate(spare) }
        spare = nil
    }

    fileprivate func tick(_ link: CADisplayLink) {
        beat = CACurrentMediaTime()
        #if DEBUG
        if let hand { return step(hand / 1000, draws: true) }
        #endif
        step(link.targetTimestamp, draws: true)
    }

    #if DEBUG
    /// L'heure tenue à la main, en ms : un film image par image, exact même quand la machine est chargée (vitrine).
    private var hand: Double?
    /// Avance jusqu'à `ms` comme le ferait une horloge à 120 Hz, puis dessine cet instant.
    func scrub(to ms: Double) {
        change { b in
            var f = KnBlockFrame(), t = b.hand ?? 0
            while t + 8 < ms { t += 8; kn_block_tick(b.state, t, &f) }
            b.hand = ms
        }
    }
    #endif

    private func step(_ time: CFTimeInterval, draws: Bool) {
        var f = KnBlockFrame()
        var ms = time * 1000
        #if DEBUG
        if let end = held { (played, ms) = (min(played + 16, end), min(played + 16, end)) }
        #endif
        kn_block_tick(state, ms, &f)
        dirty = false
        let now = Phase(rawValue: f.phase) ?? .rest
        if let still {
            still.show(f, look, kn_block_place(state), size, veil: 0.3, gone: now == .gone)
        } else if now == .gone {
            leave()
        } else if Self.single, now == .handing, metal != nil || last != nil {
            hand(f)
        } else if draws, drawing, size.width > 0 {
            if let last { CrystalBlockStill.quietly { last.removeFromSuperlayer() }; self.last = nil }
            do { try paint(f, now) } catch { NSLog("bloc : %@", String(describing: error)); fall(); dirty = true }
        }
        onFrame?(f)
        if now != phase {
            phase = now
            DispatchQueue.main.async { [weak self] in self?.onPhase?(now) }
        }
        #if os(macOS)
        if metal != nil, top?.moving() == true { return }
        #endif
        if !f.moving, !dirty { sleep() }
    }

    private var drawing: Bool {
        #if os(macOS)
        return !halted
        #else
        return true
        #endif
    }

    /// Prépare l'image et demande une surface ; `got` l'y dessine.
    private func paint(_ f: KnBlockFrame, _ now: Phase) throws {
        guard let engine else { return }
        let surface = metal ?? enter(engine.library.device)
        if f.capture { try engine.capture() }
        if !laid { engine.setPicture(picture); laid = true }
        // Transparente dès le passage à la vidéo ; de nouveau opaque une image après la dernière qui ne l'était pas.
        let opaque = f.cover >= 1 && covered && now != .handing
        covered = f.cover >= 1
        let s = pixels(f)
        if surface.isOpaque != opaque || surface.frame.size != size {
            CrystalBlockStill.quietly {
                surface.isOpaque = opaque
                surface.frame = CGRect(origin: .zero, size: size)
            }
        }
        latest = f
        guard !asking else { return }
        if surface.drawableSize != s { surface.drawableSize = s }
        asking = true
        surfaces.async { [weak self] in
            let d = surface.nextDrawable()
            CrystalBlockClock.shared.perform { self?.got(d, surface) }
        }
    }

    /// La définition de la surface : celle du bloc, ou celle de l'écran s'il porte des textes.
    private func pixels(_ f: KnBlockFrame) -> CGSize {
        #if os(macOS)
        if let k = top?.scale(), k > 0 { return CGSize(width: max(1, (size.width * k).rounded()), height: max(1, (size.height * k).rounded())) }
        #endif
        return CGSize(width: Int(f.width), height: Int(f.height))
    }

    /// La surface demandée est là : elle reçoit l'image la plus récente. Rien : la fenêtre est cachée, `refresh` y reviendra.
    private func got(_ d: CAMetalDrawable?, _ surface: CAMetalLayer) {
        asking = false
        guard surface === metal, let engine, let f = latest else { return }
        let s = pixels(f)
        #if os(macOS)
        if d == nil { onDrawable?(nil) }
        #endif
        guard let d, d.texture.width == Int(s.width), d.texture.height == Int(s.height) else {
            if d != nil { dirty = true; wake() }
            return
        }
        latest = nil
        do {
            #if os(macOS)
            let over = top?.draw
            onDrawable?(d)
            #else
            let over: CrystalBlockEngine.Over? = nil
            #endif
            try engine.draw(f, look, to: d.texture, over: over, present: d) { [weak self] ms in
                self?.onRender?(ms)
                guard f.moving else { return }
                CrystalBlockClock.shared.perform { if let self { _ = kn_block_rendered(self.state, ms) } }
            }
        } catch {
            NSLog("bloc : %@", String(describing: error))
            fall()
            dirty = true
            wake()
        }
    }

    /// La fenêtre se voit de nouveau.
    func refresh() { change { _ in } }

    /// Une surface neuve : au premier dessin, et au retour d'une session.
    private func enter(_ device: MTLDevice) -> CAMetalLayer {
        let m = CAMetalLayer()
        m.device = device
        m.pixelFormat = CrystalBlockLibrary.pixelFormat
        m.colorspace = CGColorSpace(name: CGColorSpace.sRGB)   // comme la vidéo SDR : pas de saut de couleur
        m.framebufferOnly = true
        m.actions = ["contents": NSNull(), "bounds": NSNull(), "position": NSNull(), "opaque": NSNull()]
        CrystalBlockStill.quietly {
            m.frame = CGRect(origin: .zero, size: size)
            m.contentsScale = scale
            layer.addSublayer(m)
            layer.isHidden = false
        }
        metal = m
        laid = false
        return m
    }

    /// Mac, passage à la vidéo : la surface part, et la même image, posée à la même place, s'efface.
    private func hand(_ f: KnBlockFrame) {
        let carried = last != nil && image.map { carrier?($0, place(of: $0), Double(f.cover)) ?? false } ?? false
        CrystalBlockStill.quietly {
            if let last { last.opacity = f.cover; last.isHidden = carried; return }
            let l = CALayer()
            l.actions = ["opacity": NSNull(), "contents": NSNull(), "bounds": NSNull(), "position": NSNull()]
            l.frame = CGRect(origin: .zero, size: size)
            l.masksToBounds = true
            if let image {
                l.backgroundColor = CGColor(gray: 0, alpha: 1)
                let shown = CALayer()
                shown.frame = stage ?? l.bounds
                shown.contentsGravity = stage == nil ? .resizeAspectFill : .resizeAspect
                shown.contents = image
                l.addSublayer(shown)
                l.opacity = f.cover
            } else {
                // Aucune image gardée : la vidéo paraît d'un coup.
                l.opacity = 0
            }
            layer.addSublayer(l)
            metal?.removeFromSuperlayer()
            last = l
        }
        metal = nil
        latest = nil
        laid = false
        covered = true
    }

    /// Où la couche ci-dessus montre l'image, en points, origine en haut.
    private func place(of image: CGImage) -> CGRect {
        let r = stage ?? CGRect(origin: .zero, size: size), w = CGFloat(max(1, image.width)), h = CGFloat(max(1, image.height))
        let k = stage == nil ? max(r.width / w, r.height / h) : min(r.width / w, r.height / h)
        return CGRect(x: r.midX - w * k / 2, y: r.midY - h * k / 2, width: w * k, height: h * k)
    }

    /// La vidéo a pris la place : la surface quitte l'écran, ses images avec elle.
    private func leave() {
        guard metal != nil || last != nil else { return }
        CrystalBlockStill.quietly {
            layer.isHidden = true
            metal?.removeFromSuperlayer()
            last?.removeFromSuperlayer()
        }
        last = nil
        metal = nil
        latest = nil
        engine?.rest()
        laid = false
        covered = true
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
final class CrystalBlockClock: Thread {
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
