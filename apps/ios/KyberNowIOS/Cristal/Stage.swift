// La scène de l'app : le bloc de cristal, toujours le même, de l'accueil à la
// session et retour. Il naît avec l'app (un bloc neuf pendant une session
// retarderait la vidéo), se tient où la page le veut, s'ouvre sur l'image, puis
// sort de la composition : la vidéo va seule à l'écran.
//
// De bas en haut : la session (la vidéo et ses commandes), le bloc, la page.

import KyberKit
import SwiftUI

@MainActor
final class StageDirector: ObservableObject {
    let driver: BlockDriver
    /// On est dans l'image : ni bloc, ni accueil, rien d'autre que la session.
    @Published private var gate = StageGate()
    var inside: Bool { gate.inside }
    /// L'accueil se lit : pas pendant une session, ni tant que le bloc se referme.
    @Published private(set) var homeShown = true
    /// D'où arrive le prochain ordinateur choisi du doigt.
    var entry: CrystalBlock.Place?

    private var scene = BlockScene()
    private(set) var home = CrystalBlock.Place(x: 195, y: 200, side: 196)
    /// La place voulue par une page de connexion ou d'échec ; nil : celle de l'accueil.
    private var page: CrystalBlock.Place?
    private var holder: UUID?
    private var left: (() -> Void)?
    /// Une page d'échec est à l'écran.
    private var failed = false
    /// Cet appareil est un écran de plus : le côté où il est posé, par où l'image entre et sort.
    private var side: NearPlace?
    private var size = CGSize.zero
    /// Le lancement : l'image fixe du système s'anime ; nil : c'est fait.
    private var launch: CrystalBlock.Place?
    /// L'accueil arrive : 640 ms en tout, apparition comprise.
    @Published private var arriving = false
    private var launched = false

    init() {
        driver = BlockDriver()
        driver.block.onPhase = { [weak self] phase in MainActor.assumeIsolated { self?.changed(phase) } }
    }

    // MARK: Ce que montre le bloc

    func show(_ s: BlockScene) {
        scene = s
        if launch != nil { return }
        driver.show(s, at: page ?? home, animated: !still, entry: entry)
        entry = nil
    }

    /// L'image en direct de la session d'un autre appareil ; nulle : la dernière gardée revient.
    func live(_ image: CGImage?) { if !inside, launch == nil { driver.live(image) } }

    /// L'accueil dit où il garde la place du bloc.
    func homePlace(_ p: CrystalBlock.Place, moving: Bool = false) {
        guard p.side > 1 else { return }
        home = p
        guard page == nil, !inside, launch == nil else { return }
        driver.show(scene, at: p, animated: false, glide: moving && !still)
    }

    /// Une page prend le bloc à côté de son texte ; nil : il revient à l'accueil.
    /// `owner` : la page suivante arrive avant que la précédente ne parte, qui ne doit plus rien lui prendre.
    func pagePlace(_ p: CrystalBlock.Place?, owner: UUID, moving: Bool = true) {
        if side != nil { return }
        if p == nil, holder != owner { return }
        holder = p == nil ? nil : owner
        let old = page
        page = p
        if let p, let old, old.x == p.x, old.y == p.y, old.side == p.side { return }
        if p == nil, old == nil { return }
        // Pendant le lancement, il y ira de lui-même.
        if launch != nil { return }
        driver.show(scene, at: p ?? home, animated: false, glide: moving && !still)
    }

    // MARK: Le lancement

    /// Du bloc éteint de l'image fixe à l'accueil, en 640 ms (docs/refonte-0.90/DEMARRAGE.md) :
    /// il s'allume, le trait passe, il rejoint sa place, l'accueil paraît. `first` : aucun ordinateur
    /// encore, il reste éteint. Un parcours ou une session qui commence prend la suite aussitôt.
    func begin(at place: CrystalBlock.Place, first: Bool, calm: Bool) {
        guard !launched else { return }
        launched = true
        guard !still, !calm, !inside else { return }
        launch = place
        arriving = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.64) { [weak self] in self?.arriving = false }
        homeShown = false
        var off = scene
        (off.alive, off.beam, off.opening) = (false, 0, 0)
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

    /// L'animation de départ se joue encore : rien ne se choisit dessous.
    var launching: Bool { arriving && !inside && page == nil && left == nil && !failed }

    /// Un appui pendant le départ : l'accueil est là tout de suite. L'appui n'agit sur rien d'autre.
    func skip() {
        guard launching else { return }
        (arriving, launch) = (false, nil)
        driver.show(scene, at: home, animated: false)
        var now = Transaction(); now.disablesAnimations = true
        withTransaction(now) { homeShown = true }
    }

    // MARK: Entrer, sortir

    func sessionBegins() {
        gate.begins()
        (left, failed, side, arriving) = (nil, false, nil, false)
        if launch != nil {
            launch = nil
            driver.show(scene, at: page ?? home, animated: false, glide: true)
        }
        withAnimation(.linear(duration: 0.18)) { homeShown = false }
    }

    /// L'écran en plus : le bloc va se tenir au bord d'où vient l'image.
    func byEdge(_ s: NearPlace, in size: CGSize) {
        (side, self.size) = (s, size)
        driver.block.move(to: edge(s), ms: still ? 0 : NearEdge.slide)
    }

    /// Un téléphone debout : plus haut que le milieu, au-dessus des étapes.
    private func edge(_ s: NearPlace) -> CrystalBlock.Place {
        var at = NearEdge.place(s, in: size)
        if size.width < 500, size.height > size.width { at.y = min(at.y, size.height * 0.28) }
        return at
    }

    /// La première image est là, sous le bloc : on y entre.
    func enter(video: CGRect, first: () -> CGImage?) {
        if scene.picture == nil, let image = first() { driver.block.setPicture(image) }
        driver.block.setStage(video)
        driver.block.open()
        driver.block.videoReady()
        UISounds.shared.playOwn(.pass)
    }

    /// Fin de session : l'image se referme dans le bloc, à sa place de l'accueil.
    /// `then` : une fois l'accueil revenu.
    func leave(video: CGRect, last: CGImage?, then: @escaping () -> Void) {
        left = then
        UISounds.shared.playOwn(.back)
        let mine = gate.leaves()
        page = nil
        holder = nil
        if let last {
            scene.picture = last
            driver.show(scene, at: home, animated: false)
        }
        driver.block.setStage(video)
        // L'accueil se remet en place d'abord : après une rotation, celle du bloc a changé.
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.driver.block.close(to: self.side.map(self.edge) ?? self.home)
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
        // L'image d'une session finie ne reste pas dans le cristal : celle de l'accueil y revient.
        driver.block.setPicture(scene.picture)
        driver.block.close(to: page ?? home)
        page = nil
        holder = nil
        driver.show(scene, at: home, animated: false, glide: true)
        back()
    }

    /// Un échec : le bloc fait place au message, à demi éteint.
    func trouble(quiet: Bool = false) {
        gate.out()
        failed = true
        side = nil
        if !quiet { UISounds.shared.playOwn(.snag) }
        driver.block.close(to: page ?? home)
    }

    private func back() {
        withAnimation(.linear(duration: 0.18)) { homeShown = true }
        left?()
        left = nil
    }

    private func changed(_ phase: CrystalBlock.Phase) {
        switch phase {
        // Tombée au moment d'entrer : sa page garde la place.
        case .gone: if left == nil, !failed { gate.entered() }
        // Les moitiés sont jointes : l'accueil prend la suite pendant que le trait s'éteint.
        case .dimming, .rest:
            if left != nil { back() }
            // Refermé au bord, il retourne à l'accueil.
            if side != nil, phase == .rest || phase == .dimming {
                side = nil
                driver.show(scene, at: home, animated: false, glide: !still)
            }
        default: break
        }
    }

    #if DEBUG
    /// Vitrine : l'accueil caché derrière une page.
    func demo(home on: Bool) { homeShown = on }
    /// Figé, le bloc ne glisse plus : il se pose.
    var still = false
    #else
    private let still = false
    #endif
}

/// Toute l'app : la session dessous, le bloc, puis la page.
struct RootStage: View {
    @ObservedObject var app: AppModel
    @ObservedObject var stage: StageDirector
    @ObservedObject var imagery: HostImagery
    @ObservedObject var discovery: Discovery
    @StateObject private var found = FoundComputers()
    @State private var commands = KNCommands()
    @Environment(\.colorScheme) private var scheme
    @Environment(\.dynamicTypeSize) private var type
    @Environment(\.accessibilityReduceMotion) private var reduce

    init(app: AppModel) {
        self.app = app
        stage = app.stage
        imagery = app.store.imagery
        discovery = app.discovery
    }

    var body: some View {
        // Mesurée dans la zone sûre, la scène prend tout l'écran : ses vues savent où sont l'encoche et la barre d'accueil.
        GeometryReader { geo in
            let i = safe(geo.safeAreaInsets)
            let full = turned(CGSize(width: geo.size.width + geo.safeAreaInsets.leading + geo.safeAreaInsets.trailing, height: geo.size.height + geo.safeAreaInsets.top + geo.safeAreaInsets.bottom))
            let layout = TouchLayout(size: full, insets: i.filled(full), textScale: type.knScale)
            ZStack(alignment: .topLeading) {
                KN.Colors.background.color
                if let s = app.session { SessionView(session: s, size: full, insets: layout.insets).zIndex(0) }
                #if DEBUG
                if let s = app.vitrineSettings { TouchVitrineSettingsView(s: s, size: full, insets: layout.insets).zIndex(6) }
                if let s = app.vitrineSession { TouchVitrineBoard(s: s, size: full, insets: layout.insets).statusBarHidden().persistentSystemOverlays(.hidden).zIndex(4) }
                #endif
                if let s = app.consoleSession { ConsoleSessionView(session: s, size: full, insets: layout.insets).zIndex(0) }
                CrystalBlockSurface(stage.driver.block).allowsHitTesting(false).zIndex(1)
                // En session, ni accueil ni page : rien ne se redessine au-dessus de l'image.
                // Un avis de l'app se lit aussi sur l'image ; rien n'y reste monté sans lui.
                if stage.inside, app.toast != nil { NoticeLayer(app: app, layout: layout).zIndex(6).transition(.opacity) }
                if !stage.inside {
                    TouchPages(app: app, stage: stage, found: found, layout: layout, dark: dark).zIndex(2).accessibilityHidden(app.settingsPage != nil)
                }
                if !stage.inside || app.settingsPage != nil { SettingsLayer(app: app, size: full, insets: i.filled(full)).zIndex(5) }
            }
            // Sa taille est celle de l'écran, quoi qu'elle contienne.
            .frame(width: full.width, height: full.height, alignment: .topLeading)
            .environment(\.knUnit, layout.unit)
            .environment(\.knButtonWraps, layout.isPhone)
            .coordinateSpace(.named(KNStage.space))
            #if DEBUG
            .modifier(VitrineTurned(on: app.vitrineTurned && TouchVitrine.size == nil, size: full))
            #endif
            .ignoresSafeArea()
        }
        // Le clavier passe par-dessus : une page qui en a besoin fait elle-même de la place.
        .ignoresSafeArea(.keyboard)
        .knPlainEdges()
        .environment(\.knCommands, commands)
        #if DEBUG
        .transformEnvironment(\.knFrozen) { if let i = app.vitrineInstant { $0 = i } }
        #endif
        .task(id: discovery.found.map(\.id)) { await found.resolve(discovery.found) }
        .onAppear { app.stageAppeared() }
        .background {
            // Même centre et même taille que l'image fixe du système.
            GeometryReader { g in
                let i = g.safeAreaInsets
                Color.clear.onAppear {
                    stage.begin(at: .init(x: i.leading + g.size.width / 2, y: i.top + g.size.height / 2, side: DeviceDisplay.isPad ? 200 : 150),
                                first: app.store.hosts.isEmpty && app.borrowed.computers.isEmpty && app.playstation.consoles.isEmpty, calm: reduce)
                }
            }
        }
        // Un parcours avance : la scène le suit.
        .onReceive(app.journey.objectWillChange) { _ in app.objectWillChange.send() }
    }

    private var dark: Bool { scheme == .dark }

    /// Vitrine : un écran plus petit, sans encoche, dans le coin de celui-ci.
    private func safe(_ i: EdgeInsets) -> EdgeInsets {
        #if DEBUG
        if let s = TouchVitrine.size { return s.width > s.height ? EdgeInsets() : EdgeInsets(top: 20, leading: 0, bottom: 0, trailing: 0) }
        #endif
        return i
    }

    /// Vitrine : un simulateur qui refuse de se coucher montre la vue couchée quand même.
    private func turned(_ s: CGSize) -> CGSize {
        #if DEBUG
        if let small = TouchVitrine.size { return small }
        if app.vitrineTurned { return CGSize(width: s.height, height: s.width) }
        #endif
        return s
    }
}

#if DEBUG
/// Un quart de tour dans le sens des aiguilles ; le banc redresse la photographie.
private struct VitrineTurned: ViewModifier {
    let on: Bool
    let size: CGSize
    func body(content: Content) -> some View {
        if on { content.rotationEffect(.degrees(90)).frame(width: size.height, height: size.width) } else { content }
    }
}
#endif

private extension EdgeInsets {
    /// Couché, l'encoche n'est que d'un côté pour le système ; le dessin garde la même marge des deux.
    func filled(_ size: CGSize) -> EdgeInsets {
        guard size.width > size.height, size.height < 560 else { return self }
        let side = max(leading, trailing)
        return EdgeInsets(top: top, leading: side, bottom: bottom, trailing: side)
    }
}

/// Ce qui se lit devant le bloc : l'accueil, la connexion, un échec, les feuilles.
struct TouchPages: View {
    @ObservedObject var app: AppModel
    @ObservedObject var stage: StageDirector
    @ObservedObject var found: FoundComputers
    let layout: TouchLayout
    let dark: Bool
    /// Ce qui est montré a changé sans la personne : une demi-seconde sans rien prendre.
    @State private var settling = false
    /// Pareil pour les pages d'un parcours et de la bienvenue, et leurs listes.
    @State private var gate = ListGate()
    @Environment(\.knCommands) private var commands

    /// La page d'un parcours, ou de la bienvenue.
    private var step: String { app.journey.page.map { "\($0)" } ?? (app.welcome.showing ? "welcome \(app.welcome.page.rawValue)" : "") }

    var body: some View {
        let board = HomeBoard(app: app, found: found, dark: dark)
        let scene = scene(board), picture = scene.picture != nil
        ZStack(alignment: .topLeading) {
            steps.knTheme(app.journeying ? .spectre : board.tint, overPicture: picture)
                .environment(\.listGate, gate)
                .onChange(of: step, initial: true) { _, s in gate.show([s]) }
            home(board)
                .opacity(stage.homeShown && !app.journeying ? 1 : 0)
                .allowsHitTesting(stage.homeShown && !settling && !app.journeying)
                .environment(\.knDefaultKeys, stage.homeShown && !stage.launching && !settling && !app.windowOpen)
                .onChange(of: board.current?.id) { _, id in
                    guard let id, id != app.selected else { return }
                    app.selected = id
                    settling = true
                    Task { try? await Task.sleep(for: .milliseconds(500)); settling = false }
                }
                // Le même ordinateur, mais son bouton a changé (il s'éteint, il est rendu, il est prêté) : pareil.
                .onChange(of: Offer(board)) { old, new in
                    guard old.id == new.id, old.titles != new.titles else { return }
                    settling = true
                    Task { try? await Task.sleep(for: .milliseconds(500)); settling = false }
                }
                .onChange(of: board.index, initial: true) { _, i in app.lastIndex = i }
                .accessibilityHidden(!stage.homeShown || app.windowOpen)
                .knTheme(board.tint, overPicture: picture)
            if let s = app.session { SessionPage(session: s, layout: layout, stage: stage).knTheme(s.host.crystal, overPicture: picture) }
            if let s = app.consoleSession { ConsolePage(session: s, layout: layout, stage: stage).knTheme(.rubis, overPicture: picture) }
            #if DEBUG
            if let v = app.vitrine { StagePageView(page: v.page, titles: v.titles, layout: layout, stage: stage).knTheme(board.tint, overPicture: picture) }
            #endif
            HomeMenus(app: app, layout: layout).knTheme(board.tint)
            if !app.inSession { HomeDialogs(app: app, found: found).environment(\.touchLayout, layout).knTheme(board.tint) }
            PanelLayer(app: app, layout: layout).knTheme(board.tint)
            NearSheets(near: app.near, app: app, auto: app.autoTest, layout: layout).knTheme(board.tint)
            NoticeLayer(app: app, layout: layout).knTheme(board.tint)
            // Le départ : un appui le passe, sans rien choisir dessous.
            if stage.launching { Color.clear.contentShape(Rectangle()).onTapGesture { stage.skip() }.accessibilityHidden(true) }
        }
        .onChange(of: scene, initial: true) { _, s in stage.show(s) }
        // L'image en direct va droit au bloc ; rien pendant une session, ni sous une autre page. Un menu ne couvre pas la carte.
        .onChange(of: stage.homeShown && !app.inSession && !app.asks && app.panel == nil && app.settingsPage == nil ? board.host?.id : nil, initial: true) { _, id in
            app.near.live.show = { [stage] in stage.live($0) }
            app.near.live.aim(id)
        }
        // Une partie commencée depuis la bienvenue : elle est vue.
        .onChange(of: app.inSession) { _, on in if on, app.welcome.showing { app.welcome.finish() } }
        // Le bandeau après un appairage sans compte, dès que la place est libre (Welcome.swift).
        .task(id: "\(app.welcome.pairedPending?.uuidString ?? "")|\(board.host?.id.uuidString ?? "")|\(board.hero?.banner != nil)") {
            if let h = board.host { app.welcome.revealPaired(h, stationBanner: app.store.stationBanner(h) != nil) }
        }
        .environment(\.colorScheme, dark ? .dark : .light)
    }

    /// Le premier lancement, puis un parcours : à la place de l'accueil.
    @ViewBuilder private var steps: some View {
        if app.session == nil {
            if let p = app.journey.page { TouchJourney(model: app.journey, page: p, app: app, found: found, accounts: app.accounts, layout: layout, stage: stage).transition(.opacity) }
            else if app.welcome.showing, app.launched { TouchWelcome(welcome: app.welcome, app: app, accounts: app.accounts, found: found, layout: layout, stage: stage).transition(.opacity) }
        }
    }

    private static let nowhere = UUID()

    @ViewBuilder private func home(_ board: HomeBoard) -> some View {
        switch app.homePage {
        case let .password(id) where app.store.host(id) != nil:
            TouchPassword(host: app.store.host(id)!, app: app, layout: layout, stage: stage)
        case let .reinstalled(id) where app.store.host(id) != nil:
            TouchReinstalled(host: app.store.host(id)!, app: app, layout: layout, stage: stage)
        default:
            Group {
                if board.empty { TouchEmpty(app: app, accounts: app.accounts, found: found.newcomers(app.store).first, layout: layout, stage: stage) }
                else if let facts = board.lent { HomeLent(facts: facts, board: board, app: app, layout: layout, stage: stage) }
                else if layout.isPhone { HomePhone(board: board, app: app, titles: app.titles, layout: layout, stage: stage) }
                else if layout.form == .lying { HomeLying(board: board, app: app, titles: app.titles, layout: layout, stage: stage) }
                else { HomeTablet(board: board, app: app, titles: app.titles, layout: layout, stage: stage) }
            }
            .background { HomeKeys(app: app, board: board, stage: stage) }
        }
    }

    private func scene(_ board: HomeBoard) -> BlockScene {
        if let s = app.session {
            return BlockScene(id: s.isVisitor ? s.sceneID : s.host.id, tint: s.host.crystal, alive: true, faded: s.problem != nil, dark: dark,
                              picture: s.isVisitor ? nil : app.store.imagery.cgImage(s.host.id), glow: s.problem?.life)
        }
        if let s = app.consoleSession {
            let over: Bool = if case .ended = s.phase { true } else { false }
            return BlockScene(id: s.console.id, stele: true, tint: .rubis, alive: true, faded: over, dark: dark, picture: app.store.imagery.cgImage(s.console.id))
        }
        #if DEBUG
        if let v = app.vitrine, let h = board.host {
            let problem: SessionProblem? = if case let .problem(p) = v.page { p } else { nil }
            return BlockScene(id: h.id, tint: h.crystal, faded: problem != nil, dark: dark, picture: v.picture ?? app.store.imagery.cgImage(h.id), glow: problem?.life)
        }
        #endif
        if app.journeying {
            var s = BlockScene(id: Self.nowhere, alive: false, dark: dark)
            if let p = app.journey.page {
                s.beam = p.beam
                // L'ordinateur vient d'être ajouté, ou le compte d'arriver : sa dernière image.
                if p == .added || p == .connected { (s.alive, s.picture) = (true, (app.journey.added ?? app.store.ordered.first?.id).flatMap { app.store.imagery.cgImage($0) }) }
                if p == .accessGranted { s.glow = 0.5 }
            } else if app.welcome.page == .intro { (s.alive, s.beam, s.opening, s.picture) = (true, 1, 0.105, KNImages.shared.image("bienvenue")) }
            return s
        }
        guard var s = board.hero?.scene else { return BlockScene(alive: false, dark: dark) }
        if board.lent?.dark == true { s.alive = false }
        switch app.homePage {
        case .password, .reinstalled: (s.alive, s.faded) = (true, true)
        default: break
        }
        return s
    }
}

/// Ce que l'accueil propose de toucher, et pour qui.
@MainActor private struct Offer: Equatable {
    let id: UUID?, titles: [String]
    init(_ b: HomeBoard) { id = b.current?.id; titles = (b.lent?.actions ?? b.hero?.actions ?? []).map(\.title) }
}

/// Clavier de l'iPad : ⌘, les réglages, ⌘N l'ajout, les flèches d'un ordinateur à l'autre.
private struct HomeKeys: View {
    let app: AppModel
    let board: HomeBoard
    @ObservedObject var stage: StageDirector
    var body: some View {
        ZStack {
            Button("Réglages") { if let h = board.host { app.openSettings(h) } else { app.openSettings() } }.keyboardShortcut(",", modifiers: .command)
            Button(LinkText.addTitle) { app.add() }.keyboardShortcut("n", modifiers: .command)
            Button("Ordinateur précédent") { move(-1) }.keyboardShortcut(.leftArrow, modifiers: [])
            Button("Ordinateur suivant") { move(1) }.keyboardShortcut(.rightArrow, modifiers: [])
        }
        .opacity(0)
        .frame(width: 0, height: 0)
        .accessibilityHidden(true)
        .disabled(app.inSession || app.windowOpen || !stage.homeShown || stage.launching)
    }

    private func move(_ step: Int) {
        let i = board.index + step
        if !app.windowOpen, board.items.indices.contains(i) { app.choose(board.items[i].id) }
    }
}
