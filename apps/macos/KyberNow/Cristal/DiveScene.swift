// Le bloc de cristal dans la fenêtre d'une session (docs/plongee.md) : à la
// même place que sur l'accueil, son trait avance avec les étapes, puis il
// s'ouvre et l'on entre dans l'image. Une fois dedans, la surface sort de la
// composition : la vidéo va directement à l'écran.

import AppKit
import KyberKit

final class DiveScene: NSView {
    let block: CrystalBlock
    private let surface: CrystalBlockView
    /// Où se tient le bloc : comme sur l'accueil, ou en face d'un message.
    private(set) var kind: HomeLayout.Kind = .alone
    /// Cet appareil est un écran de plus : l'image entre par le bord qui touche
    /// l'ordinateur (docs/ecran-en-plus.md) ; nil : une session ordinaire.
    var side: NearPlace?
    /// La zone où la session montre la vidéo, en points, origine en haut.
    var stage: () -> CGRect? = { nil }
    /// La vidéo a pris toute la place : plus rien à composer ici.
    var onGone: (() -> Void)?
    /// Le bloc ne dessine plus : la vidéo peut se présenter, dessous (une seule couche Metal à la fois).
    var onHand: (() -> Void)?
    /// La dernière image du bloc s'efface dans la vidéo elle-même (docs/surimpressions-mac.md).
    var fadesInVideo = false
    private(set) var fade: OverlayFade?
    private func fadeInVideo() {
        let f = OverlayFade()
        fade = f
        block.setCarrier { image, at, cover in f.step(image, at: at, cover: cover) }
    }
    private func fadeEnded() {
        guard let fade else { return }
        fade.end()
        self.fade = nil
        block.setCarrier(nil)
    }

    /// Les textes de la connexion, d'un échec et de la fin, tracés dans l'image du bloc : rien de SwiftUI
    /// ne change au-dessus d'une couche Metal (docs/surimpressions-mac.md). Le bloc se dessine alors à la définition de l'écran.
    let top = OverlayTop()
    private(set) var traces = false
    /// Le bloc est aux images fixes (pas de Metal) : il ne peut rien porter, la vue se montre.
    private(set) var fallen = false
    var onFall: (() -> Void)?
    /// Le bloc est à l'écran et peut porter des surfaces.
    var carries: Bool { traces && !fallen && !isHidden }

    func trace(_ on: Bool, scale: CGFloat) {
        if top.scale != scale { top.scale = scale; if traces, on { block.refresh() } }
        fadesInVideo = on
        guard on != traces else { return }
        traces = on
        let top = top
        block.setTop(on ? .init(scale: { top.scale }, moving: { top.moving }, draw: { top.draw($0, $1, $2) }) : nil)
    }
    /// La garde de la vidéo, pour le bloc : deux secondes sans rien d'affiché, et il s'arrête. À qui l'écoute de
    /// dire la suite : sortir du plein écran, ou reprendre (`again`).
    let watch = PresentWatch()
    var onStuck: (() -> Void)?
    func again(rearm: Bool) {
        if rearm { watch.rearm() }
        block.setHalted(false)
    }

    func lay(_ pieces: [OverlayPiece]) {
        top.set(carries ? pieces : [])
        if carries { block.refresh() }
    }

    /// La session de cette scène : ses propres Passage et Retour ne se taisent pas pour elle.
    weak var owner: AnyObject?
    private var entering = false
    private var leaving: UISound?
    private var closed: (() -> Void)?
    private var scene = BlockScene()

    override init(frame: NSRect) {
        block = CrystalBlock(place: HomeLayout(size: HomeLayout.reference, kind: .alone).block)
        surface = CrystalBlockView(block)
        super.init(frame: frame)
        surface.frame = bounds
        surface.autoresizingMask = [.width, .height]
        addSubview(surface)
        let watch = watch
        block.onDrawable = { watch.drew($0) }
        watch.onStuck = { [weak self, weak block] in
            block?.setHalted(true)
            DispatchQueue.main.async { self?.onStuck?() }
        }
        block.onFall = { [weak self] in MainActor.assumeIsolated { self?.fallen = true; self?.onFall?() } }
        block.onPhase = { [weak self] phase in MainActor.assumeIsolated { self?.phaseChanged(phase) } }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override var isFlipped: Bool { true }
    /// Décor : ne capte jamais la souris.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func layout() {
        super.layout()
        place()
    }

    private var home: HomeLayout { HomeLayout(size: bounds.size, kind: kind) }

    private func place() {
        guard bounds.width > 0 else { return }
        block.setPlace(spot)
    }

    /// Où se tient le bloc en ce moment.
    private var spot: CrystalBlock.Place { side.map { NearEdge.place($0, in: bounds.size) } ?? home.block }

    /// Il glisse de sa place de l'accueil vers le bord.
    func slide(to s: NearPlace) {
        side = s
        guard bounds.width > 0 else { return }
        block.move(to: spot, ms: NearEdge.slide)
    }

    /// L'ordinateur tel que l'accueil le montrait.
    func prepare(_ s: BlockScene, kind: HomeLayout.Kind) {
        scene = s
        self.kind = kind
        block.setLook(s.stele ? .stele : .block, s.tint.block)
        block.setDark(s.dark)
        block.setAlive(true)
        block.setPicture(s.picture)
        #if DEBUG
        if UserDefaults.standard.bool(forKey: "demoCalm") { block.setReduced(true) }
        #endif
        place()
    }

    /// L'image est là, sous le bloc : on y entre. `first` : la première image,
    /// pour un ordinateur dont on n'en gardait aucune.
    func open(first: () -> CGImage?) {
        if scene.picture == nil, let image = first() { block.setPicture(image) }
        block.setStage(stage())
        entering = true
        if fadesInVideo { fadeInVideo() }
        block.open()
        block.videoReady()
    }

    /// Fin de session : l'image se referme dans le bloc, à sa place de l'accueil.
    /// `broken` : une panne, pas une fin voulue.
    func close(last: CGImage?, broken: Bool = false, completion: @escaping () -> Void) {
        closed = completion
        leaving = broken ? .snag : .back
        if let last { block.setPicture(last) }
        block.setStage(stage())
        kind = kind == .journey ? .alone : kind
        block.close(to: spot)
    }

    /// La connexion n'aboutit pas : le trait s'éteint, le bloc fait place au message.
    /// `sound` : Retour si la fin n'est pas une panne.
    func trouble(_ sound: UISound = .snag) {
        leaving = nil
        UISounds.shared.play(sound, but: owner)
        kind = .journey
        side = nil
        block.setLife(BlockScene.fadedLife)
        block.close(to: home.block)
        block.move(to: home.block, ms: 520)
    }

    /// On réessaie, ou l'on repart : le bloc reprend sa place.
    func resume(_ k: HomeLayout.Kind) {
        kind = k
        block.setAlive(true)
        block.move(to: home.block, ms: 520)
    }

    private func phaseChanged(_ phase: CrystalBlock.Phase) {
        // Avec le mouvement, pas au clic ; en mouvement réduit, avec le fondu.
        if entering, phase == .opening || phase == .inside || phase == .handing || phase == .gone { entering = false; UISounds.shared.play(.pass, but: owner) }
        if let s = leaving, phase == .closing || phase == .dimming || phase == .rest { leaving = nil; UISounds.shared.play(s, but: owner) }
        switch phase {
        case .handing: onHand?()
        case .gone:
            onHand?()
            fadeEnded()
            onGone?()
        case .closing, .dimming:
            // Coupée pendant le fondu : la vidéo ne le porte plus.
            fadeEnded()
        case .rest:
            fadeEnded()
            // Les moitiés sont jointes et le trait éteint : la même image que l'accueil, qui prend la suite.
            closed?()
            closed = nil
        default: break
        }
    }
}
