// La scène de l'app : le bloc de cristal, toujours le même, de l'accueil à la
// session et retour. Il naît avec l'app (un bloc neuf pendant une session
// retarderait la vidéo), se tient où la page le veut, s'ouvre sur l'image, puis
// sort de la hiérarchie : la vidéo va seule à l'écran.
//
// De bas en haut : la session (la vidéo et son menu), le bloc, la page.

import KyberKit
import SwiftUI

/// Le texte d'une page, en part de la hauteur qu'elle lui donne.
struct TVOverflow: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

extension View {
    func tvFits(_ room: CGFloat) -> some View { background { GeometryReader { g in Color.clear.preference(key: TVOverflow.self, value: g.size.height / room) } } }
}

/// Les cotes des maquettes de la télé : 1920 × 1080, les points de tvOS. Un
/// texte agrandi dans les réglages grandit tout ensemble ; la page suit le focus.
struct TVLayout: Equatable {
    var unit: CGFloat = 1
    var width: CGFloat { 1920 / unit }
    var height: CGFloat { 1080 / unit }

    enum Page { case start, home(titles: Bool), journey, small, lend, console }

    /// Où commence le texte d'un parcours. Agrandi, il lui faut plus de place : le bloc la lui laisse.
    static func column(_ unit: CGFloat, small: Bool = false) -> CGFloat { 1810 - (small ? 1070 : 960) * unit }
    static func lendColumn(_ unit: CGFloat) -> CGFloat { 1838 - 998 * unit }

    func block(_ page: Page) -> CrystalBlock.Place {
        func beside(_ x: CGFloat, _ own: CGFloat, _ at: (x: CGFloat, y: CGFloat, side: CGFloat)) -> CrystalBlock.Place {
            .init(x: at.x * x / own, y: at.y, side: at.side * (x - 100) / (own - 100))
        }
        switch page {
        case .journey: return beside(Self.column(unit), 850, (440, 548, 600))
        case .small: return beside(Self.column(unit, small: true), 740, (400, 548, 480))
        case .lend: return beside(Self.lendColumn(unit), 840, (450, 450, 588))
        // L'image fixe du système ne grandit pas avec le texte.
        case .start: return .init(x: 960, y: 540, side: 472)
        default: break
        }
        let (x, y, side): (CGFloat, CGFloat, CGFloat) = switch page {
        case .home(true): (384, 326, 440)
        case .home(false): (440, 470, 580)
        default: (480, 507, 614)
        }
        return .init(x: x * unit, y: y * unit, side: side * unit)
    }
    /// Le bloc laisse sa place (le QR code du compte) : hors de l'écran.
    var away: CrystalBlock.Place { .init(x: -700, y: 548, side: 480) }
}

extension DynamicTypeSize {
    /// Combien les lettres de la télé grandissent.
    var tvScale: CGFloat {
        switch self {
        case .xSmall, .small, .medium, .large: 1
        case .xLarge: 1.06
        case .xxLarge: 1.12
        case .xxxLarge: 1.18
        default: 1.28
        }
    }
}

@MainActor
final class StageDirector: ObservableObject {
    let driver: BlockDriver
    /// On est dans l'image : ni bloc, ni page, rien d'autre que la session.
    @Published private var gate = StageGate()
    var inside: Bool { gate.inside }
    /// Une page d'échec est à l'écran.
    private var failed = false
    /// Cet appareil est un écran de plus : le côté où il est posé, par où l'image entre et sort.
    private var side: NearPlace?
    /// L'accueil se lit : pas tant que le bloc se referme.
    @Published private(set) var homeShown = true

    private var scene = BlockScene()
    private var home = TVLayout().block(.home(titles: true))
    /// La place voulue par une page de connexion ou d'échec ; nil : celle de l'accueil.
    private var page: CrystalBlock.Place?
    private var pageOwner: UUID?
    private var left: (() -> Void)?
    /// Le lancement : l'image fixe du système s'anime ; nil : c'est fait.
    private var launch: CrystalBlock.Place?
    private var launched = false
    /// L'accueil arrive : 640 ms en tout, apparition comprise.
    private var arriving = false
    /// Partie d'une carte du Top Shelf, l'app pas encore ouverte : le bloc reste au centre, sans accueil.
    @Published private(set) var fromShelf = false
    /// L'image fixe du système, que le bloc remplace en s'allumant.
    @Published private(set) var systemImage = false

    init() {
        driver = BlockDriver()
        driver.block.onPhase = { [weak self] phase in MainActor.assumeIsolated { self?.changed(phase) } }
    }

    // MARK: Ce que montre le bloc

    func show(_ s: BlockScene) {
        guard !inside, s != scene else { return }
        scene = s
        // Entrouvert, le bloc ne se redresse plus tout seul : de face d'abord.
        if s.opening > 0 { driver.block.lean(x: 0, y: 0, now: true) }
        if launch != nil { return }
        driver.show(s, at: spot, animated: !still)
    }

    /// Où se tient le bloc : à côté d'une page, au centre pour une carte du Top Shelf, sinon à l'accueil.
    private var spot: CrystalBlock.Place { page ?? edge ?? (fromShelf ? TVLayout().block(.start) : home) }

    private var edge: CrystalBlock.Place? { side.map { NearEdge.place($0, in: CGSize(width: 1920, height: 1080)) } }

    /// L'écran en plus : le bloc va se tenir au bord d'où vient l'image.
    func byEdge(_ s: NearPlace) {
        side = s
        if let edge { driver.block.move(to: edge, ms: still ? 0 : NearEdge.slide) }
    }

    /// L'accueil dit où il garde la place du bloc, et s'il le tourne vers son bouton.
    func homePlace(_ p: CrystalBlock.Place, facing: Bool, moving: Bool) {
        home = p
        guard page == nil, !inside, left == nil, launch == nil, !fromShelf, side == nil else { return }
        driver.block.lean(x: facing ? -13 / 9 : 0, y: facing ? -2 / 9 : 0, now: !moving || still)
        driver.show(scene, at: p, animated: false, glide: moving && !still, ms: 340)
    }

    /// Une page prend le bloc à côté de son texte ; nil : il revient à l'accueil.
    /// Une page qui s'en va après l'arrivée de la suivante (`owner`) ne lui reprend pas le bloc.
    func pagePlace(_ p: CrystalBlock.Place?, owner: UUID) {
        guard p != nil || (page != nil && owner == pageOwner) else { return }
        page = p
        pageOwner = p == nil ? nil : owner
        // À côté d'un texte, le bloc est de face : il ne se tourne que vers « Se connecter ».
        if p != nil { driver.block.lean(x: 0, y: 0, now: still) }
        // Pendant le lancement, il y ira de lui-même.
        if launch != nil { return }
        if p != nil { (fromShelf, side) = (false, nil) }
        driver.show(scene, at: p ?? home, animated: false, glide: !still)
    }

    // MARK: Le lancement

    /// Du bloc éteint de l'image fixe à l'accueil, en 640 ms (docs/refonte-0.90/DEMARRAGE.md) :
    /// il s'allume, le trait passe, il rejoint sa place, l'accueil paraît. `first` : aucun ordinateur
    /// encore, il reste éteint. Mouvement réduit : l'accueil tout de suite.
    func begin(first: Bool, calm: Bool) {
        guard !launched else { return }
        launched = true
        guard !still, !inside else { return }
        arriving = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.64) { [weak self] in self?.arriving = false }
        if calm { return }
        let place = TVLayout().block(.start)
        (launch, homeShown) = (place, false)
        settle()
        var off = scene
        (off.alive, off.beam, off.opening, off.picture) = (false, 0, 0, nil)
        driver.block.lean(x: 0, y: 0, now: true)
        driver.show(off, at: place, animated: false)
        func after(_ ms: Double, _ run: @escaping () -> Void) {
            DispatchQueue.main.asyncAfter(deadline: .now() + ms / 1000) { [weak self] in if self?.launch != nil { run() } }
        }
        if !first {
            after(1) { [self] in driver.block.setLife(scene.life, ms: 200) }
            after(90) { [self] in driver.block.beam(1, ms: 240) }
        }
        after(first ? 120 : 200) { [self] in
            launch = nil
            driver.show(scene, at: page ?? home, animated: false, glide: true, ms: 360)
            if !first { driver.block.beam(scene.beam, ms: 300) }
            withAnimation(.linear(duration: 0.4).delay(0.04)) { homeShown = true }
        }
    }

    /// La première image de l'app est celle du système ; le bloc y prend sa place en 200 ms.
    private func settle() {
        guard !still else { return }
        systemImage = true
        DispatchQueue.main.async { [weak self] in withAnimation(.linear(duration: 0.2)) { self?.systemImage = false } }
    }

    // MARK: Entrer, sortir

    func sessionBegins() {
        gate.begins()
        // Demandée avant même l'accueil : une carte du Top Shelf, l'app fermée.
        (left, failed, side, fromShelf) = (nil, false, nil, arriving || !launched)
        if fromShelf {
            if !launched { launched = true; settle() }
            (arriving, launch, homeShown) = (false, nil, true)
            driver.show(scene, at: TVLayout().block(.start), animated: !still)
        }
        driver.block.lean(x: 0, y: 0, now: still)
    }

    /// La première image est là, sous le bloc : on y entre.
    func enter(video: CGRect, first: () -> CGImage?) {
        if scene.picture == nil, let image = first() { driver.block.setPicture(image) }
        driver.block.setStage(video)
        driver.block.open()
        driver.block.videoReady()
    }

    /// Fin de session : l'image se referme dans le bloc, à sa place de l'accueil.
    /// `then` : une fois les moitiés jointes.
    func leave(video: CGRect, last: CGImage?, then: @escaping () -> Void) {
        left = then
        homeShown = false
        let mine = gate.leaves()
        (page, fromShelf) = (nil, false)
        if let last { scene.picture = last; driver.show(scene, at: home, animated: false) }
        driver.block.setStage(video)
        // La surface du bloc revient dans la hiérarchie d'abord.
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.driver.block.close(to: self.edge ?? self.home)
        }
        // Une vue cachée ne joue pas ses animations : la fin ne l'attend pas plus de 1,5 s.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
            // Une autre session a pu commencer entre-temps : ce délai n'est pas le sien.
            if let self, self.gate.current(mine), self.left != nil { self.back() }
        }
    }

    /// Annulée ou échouée avant l'image : le trait s'éteint, l'accueil revient.
    func cancel() {
        gate.out()
        (failed, side) = (false, nil)
        driver.block.close(to: home)
        (page, fromShelf) = (nil, false)
        driver.show(scene, at: home, animated: false, glide: !still)
        back()
    }

    /// Un échec : le bloc fait place au message, à demi éteint.
    func trouble() {
        gate.out()
        (failed, side) = (true, nil)
        driver.block.close(to: page ?? home)
    }

    private func back() {
        let then = left
        left = nil
        then?()
        withAnimation(.linear(duration: 0.18)) { homeShown = true }
    }

    private func changed(_ phase: CrystalBlock.Phase) {
        switch phase {
        // Tombée au moment d'entrer : sa page garde la place.
        case .gone: if left == nil, !failed { gate.entered() }
        // Les moitiés sont jointes : l'accueil prend la suite pendant que le trait s'éteint.
        case .dimming, .rest:
            if left != nil { back() }
            // Refermé au bord, il retourne à l'accueil.
            if side != nil {
                side = nil
                driver.show(scene, at: spot, animated: false, glide: !still)
            }
        default: break
        }
    }

    #if DEBUG
    /// Vitrine : un instant du lancement, éteint au centre ou la connexion demandée du Top Shelf.
    func pose(start shelf: Bool) {
        (homeShown, fromShelf, systemImage) = (shelf, shelf, !shelf)
        driver.block.lean(x: 0, y: 0, now: true)
        var s = scene
        if !shelf { (s.alive, s.beam, s.opening, s.picture) = (false, 0, 0, nil) }
        driver.show(s, at: TVLayout().block(.start), animated: false)
    }
    /// Vitrine : l'écran d'avant ne laisse rien.
    func poseHome() {
        guard !homeShown || fromShelf else { return }
        (homeShown, fromShelf, systemImage) = (true, false, false)
        driver.show(scene, at: spot, animated: false)
    }
    /// Vitrine : figé, le bloc ne glisse plus, il se pose.
    var still = false
    #else
    private let still = false
    #endif
}

/// L'accueil et la session, avec leur bloc. Les autres écrans passent devant.
struct TVStageView: View {
    @ObservedObject var app: AppModel
    @ObservedObject var stage: StageDirector
    @ObservedObject var store: HostStore
    @ObservedObject var imagery: HostImagery
    @ObservedObject var discovery: Discovery
    @ObservedObject var borrowed: BorrowedStore
    @ObservedObject var playstation: PlayStationStore
    @StateObject private var found = FoundComputers()
    @Environment(\.dynamicTypeSize) private var type
    @Environment(\.accessibilityReduceMotion) private var reduce
    /// Un texte agrandi qui ne tient pas dans sa page rend ce qu'il faut, et pas plus.
    @State private var fit: CGFloat = 1

    init(app: AppModel) {
        self.app = app
        stage = app.stage
        store = app.store
        imagery = app.store.imagery
        discovery = app.discovery
        borrowed = app.borrowed
        playstation = app.playstation
    }

    var body: some View {
        let scale = type.tvScale, layout = TVLayout(unit: max(1, scale * fit))
        let board = HomeBoard(app: app, found: found, dark: true)
        let scene = scene(board)
        ZStack(alignment: .topLeading) {
            if let s = app.session { SessionView(session: s).zIndex(0) }
            else if let c = app.consoleSession { ConsoleSessionView(session: c).zIndex(0) }
            // En session, la couche de la vidéo est seule : rien au-dessus d'elle, même transparent.
            if !stage.inside, !showcased {
                CrystalBlockSurface(stage.driver.block).allowsHitTesting(false).zIndex(1)
                if stage.systemImage {
                    ZStack { KN.color(0x05070A); Image("LaunchBlock") }.frame(width: 1920, height: 1080).allowsHitTesting(false).accessibilityHidden(true).transition(.opacity).zIndex(3)
                }
                Group {
                    if let s = app.session {
                        TVSessionPage(session: s, layout: layout, stage: stage).knTheme(s.host.crystal, overPicture: scene.picture != nil, alwaysDark: true)
                    } else if let c = app.consoleSession { TVConsoleStage(session: c, layout: layout, stage: stage).knTheme(.rubis, overPicture: scene.picture != nil, alwaysDark: true) }
                    else if onHome {
                        #if DEBUG
                        if let v = app.vitrine {
                            TVStagePage(page: v.page, titles: v.titles, journey: v.journey, layout: layout, stage: stage)
                        } else { home(board, layout) }
                        #else
                        home(board, layout)
                        #endif
                    }
                }
                .knTheme(app.session?.host.crystal ?? board.tint, overPicture: scene.picture != nil, alwaysDark: true)
                .transition(.opacity)
                .zIndex(2)
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .onPreferenceChange(TVOverflow.self) { over in if over > 1.001, scale * fit > 1 { fit /= over } }
        .onChange(of: pageKey) { _, _ in fit = 1 }
        .environment(\.knUnit, layout.unit)
        .coordinateSpace(.named(KNStage.space))
        .onChange(of: scene, initial: true) { _, s in stage.show(s) }
        .onAppear { stage.begin(first: store.hosts.isEmpty && borrowed.computers.isEmpty && playstation.consoles.isEmpty, calm: reduce) }
        .task(id: discovery.found.map(\.id)) { await found.resolve(discovery.found) }
        #if DEBUG
        .overlay { if let v = app.vitrineSession { TVVitrineBoard(s: v.scene).id(v.id) } else if let v = app.vitrineSettings { v.scene.background(KN.color(0x05070A)).id(v.id) } else if let v = app.vitrineCover { v.view.id(v.id) } }
        .transformEnvironment(\.knFrozen) { if let i = app.vitrineInstant { $0 = i } }
        #endif
    }

    /// Vitrine : un écran de session couvre tout, l'accueil ne lui dispute pas le focus.
    private var showcased: Bool {
        #if DEBUG
        app.vitrineSession != nil || app.vitrineSettings != nil || app.vitrineCover != nil
        #else
        false
        #endif
    }
    private var pageKey: String {
        var key = "\(app.screen)|\(app.homePage)|\(app.session?.stagePage.id ?? -1)|\(app.consoleSession?.stagePage.id ?? -1)|\(app.welcome.page)|\(app.consoles.pair.map { "\($0)" } ?? "")|\(app.consoles.accounts.map { "\($0)" } ?? "")"
        key += app.journey.page.map { "|\($0)" } ?? ""
        #if DEBUG
        key += app.vitrineState ?? ""
        #endif
        return key
    }
    private var onHome: Bool { app.screen == .home || app.screen == .accounts || app.screen == .welcome }

    @ViewBuilder private func home(_ board: HomeBoard, _ layout: TVLayout) -> some View {
        Group {
            if app.screen == .accounts { TVAccounts(app: app, accounts: app.accounts, layout: layout, stage: stage).knTheme(.spectre, alwaysDark: true) }
            else if app.screen == .welcome { TVWelcome(welcome: app.welcome, app: app, found: found, layout: layout, stage: stage).knTheme(.spectre, overPicture: app.welcome.page == .intro, alwaysDark: true) }
            else if TVConsolePages.shows(app.consoles) { TVConsolePages(model: app.consoles, app: app, layout: layout, stage: stage).knTheme(.rubis, alwaysDark: true) }
            else if let p = app.journey.page { TVJourneyView(model: app.journey, page: p, app: app, found: found, layout: layout, stage: stage).knTheme(.spectre, overPicture: p == .added || p == .connected, alwaysDark: true) }
            else { switch app.homePage {
            case let .password(id) where store.host(id) != nil: TVPassword(host: store.host(id)!, app: app, layout: layout, stage: stage)
            case let .reinstalled(id) where store.host(id) != nil: TVReinstalled(host: store.host(id)!, app: app, layout: layout, stage: stage)
            default:
                if board.empty { TVEmpty(app: app, accounts: app.accounts, found: found.newcomers(store).first, layout: layout, stage: stage) }
                else { TVHome(board: board, app: app, titles: app.titles, accounts: app.accounts, welcome: app.welcome, auto: app.autoTest, layout: layout, stage: stage) }
            } }
        }
        .environment(\.tvCovered, app.friendSheet != nil)
        .opacity(stage.homeShown ? 1 : 0)
        .fullScreenCover(item: Binding(get: { app.friendSheet }, set: { if $0 == nil { app.closeFriendSheet() } })) { s in
            TVFriendSheets(sheet: s, app: app, found: found)
                .environment(\.knUnit, layout.unit).knTheme(.spectre, alwaysDark: true)
                .presentationBackground(.clear)
        }
    }

    private func scene(_ board: HomeBoard) -> BlockScene {
        if let s = app.session {
            return BlockScene(id: s.isVisitor && s.near == nil ? s.sceneID : s.host.id, tint: s.host.crystal, alive: true, faded: s.problem != nil, dark: true,
                              picture: s.isVisitor || stage.fromShelf ? nil : imagery.cgImage(s.host.id), glow: s.problem?.life)
        }
        if let c = app.consoleSession {
            return BlockScene(id: c.console.id, stele: true, tint: .rubis, alive: true, faded: c.stagePage.id == 2, dark: true, picture: stage.fromShelf ? nil : imagery.cgImage(c.console.id))
        }
        #if DEBUG
        if let v = app.vitrine, let h = board.host {
            let problem: SessionProblem? = if case let .problem(p) = v.page { p } else { nil }
            return BlockScene(id: h.id, tint: h.crystal, faded: problem != nil, dark: true, picture: stage.fromShelf ? nil : v.picture ?? imagery.cgImage(h.id), glow: problem?.life)
        }
        #endif
        if app.screen == .accounts { return BlockScene(id: nil, tint: .spectre, alive: false, dark: true) }
        if app.screen == .welcome {
            // La toute première page : le bloc entrouvert sur une image ; ensuite, un ordinateur encore inconnu.
            let intro = app.welcome.page == .intro
            return BlockScene(id: nil, tint: .spectre, alive: intro, dark: true, picture: intro ? KNImages.shared.image("bienvenue") : nil, beam: intro ? 1 : 0, opening: intro ? 0.105 : 0)
        }
        if TVConsolePages.shows(app.consoles) { return BlockScene(id: nil, stele: true, tint: .rubis, alive: app.consoles.pair == .paired || app.consoles.pair == nil, dark: true) }
        // Les premiers pas : éteint et sans image tant que l'ordinateur est inconnu ; ajouté, il prend la sienne.
        if let p = app.journey.page {
            var s = BlockScene(id: nil, tint: .spectre, alive: false, dark: true, beam: p.beam)
            if p == .added || p == .connected { (s.alive, s.picture, s.beam) = (true, (app.journey.added ?? store.ordered.first?.id).flatMap { imagery.cgImage($0) }, 0) }
            return s
        }
        // Un ami ne prête plus le sien : le bloc s'éteint avec.
        let dark = board.lent?.dark == true
        guard var s = board.hero?.scene else { return BlockScene(alive: false, dark: true, beam: found.newcomers(store).isEmpty ? 0 : 0.5) }
        if dark { s.alive = false }
        switch app.homePage {
        case .password, .reinstalled: (s.alive, s.faded) = (true, true)
        default: break
        }
        return s
    }
}
