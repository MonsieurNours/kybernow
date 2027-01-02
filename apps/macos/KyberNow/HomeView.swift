// Accueil (docs/link-ui.md, « Version 0.90 » ; maquettes : docs/refonte-0.90/
// cristal, scènes « link » et « bienvenue ») : la dernière image de
// l'ordinateur choisi, son bloc de cristal, son nom, un seul geste pour entrer ;
// en bas, les autres ordinateurs, puis l'ajout. Toutes les mesures sont celles
// des maquettes, sur 1280 × 800, multipliées par l'unité de la fenêtre.

import KyberKit
import SwiftUI

/// Ce que montre la fenêtre de l'accueil, hors des réglages.
enum HomePage: Equatable {
    case home
    /// La session vient de finir : « Session terminée ».
    case ended(SessionEnd)
    #if os(macOS)
    /// Une partie sur une console vient de finir.
    case consoleEnded(ConsoleEnd)
    #endif
    /// Le mot de passe d'un ordinateur a changé.
    case password(UUID)
    /// La Station a été réinstallée : elle présente une autre empreinte.
    case reinstalled(UUID)
}

/// La fin d'une session, telle que l'accueil la dit.
struct SessionEnd: Equatable {
    var host: UUID
    var name: String
    /// Ce qu'Admin a vérifié : nil tant qu'il n'a pas répondu.
    var restored: Bool?
    /// Elle s'est arrêtée sans qu'on le demande : pourquoi.
    var reason: String?
}

#if os(macOS)
struct HomeView: View {
    @EnvironmentObject var app: AppModel
    @ObservedObject var playstation = AppModel.shared.playstation

    var body: some View {
        Group {
            if app.firstRun.page != nil {
                FirstRunView(app: app, run: app.firstRun, found: app.found, accounts: app.accounts, discovery: app.discovery)
            } else {
                stage
            }
        }
        .preferredColorScheme(app.appearance.scheme)
        .frame(minWidth: HomeLayout.minimum.width, minHeight: HomeLayout.minimum.height)
        .onAppear {
            if !app.firstRun.begin(fresh: app.neverUsed, onDiskImage: FirstRun.offersCopy()) { app.welcome.showIfNeeded() }
        }
    }

    private var stage: some View {
        HomeStage(imagery: app.store.imagery, discovery: app.discovery, borrowed: app.borrowed, playstation: playstation, titles: app.titles, welcome: app.welcome, journey: app.journey, found: app.found)
            // Consoles PlayStation : demandées d'ailleurs (réglages, ajout, menu).
            .onChange(of: app.addingConsole, initial: true) { _, on in if on { app.addingConsole = false; app.consoles.openAccounts() } }
            .onChange(of: playstation.pairing?.id, initial: true) { _, id in if id != nil, let t = playstation.pairing { playstation.pairing = nil; app.consoles.start(t) } }
    }
}
#endif

/// Un élément de la rangée du bas.
struct HomeTile: Identifiable {
    enum Kind { case computer, borrowed, console, nearby, nearbyConsole }
    let id: String
    let kind: Kind
    let name: String
    let state: String
    let dot: KNDot.State
    var tint: KN.Tint = .spectre
    var alive = true
    var picture: CGImage?
    var menu: [HomeAction] = []
    let choose: () -> Void
}

#if os(macOS)
private struct HomeStage: View {
    @EnvironmentObject var app: AppModel
    @ObservedObject var imagery: HostImagery
    @ObservedObject var discovery: Discovery
    @ObservedObject var borrowed: BorrowedStore
    @ObservedObject var playstation: PlayStationStore
    @ObservedObject var titles: TitleStore
    @ObservedObject var welcome: WelcomeStore
    @ObservedObject var journey: JourneyModel
    @ObservedObject private var updates = UpdateChannels.shared
    @StateObject private var driver = BlockDriver()
    @State private var hidden = false
    @ObservedObject var found: FoundComputers
    @ObservedObject private var startup = HomeStartup.shared
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var commands = KNCommands()
    @State private var gate = ListGate()
    @State private var menu: Menu?
    @State private var search = TitleSearch()
    @State private var list: String?
    @Environment(\.colorScheme) private var scheme

    private enum Menu { case account, add, psn, titles, search }
    @State private var finder: SearchDesk?
    /// Une question ou une feuille par-dessus l'accueil : la recherche attend.
    @State private var asked = false
    /// Une fenêtre de l'écran de plus est devant (Near.swift).
    @State private var nearOpen = false
    @StateObject private var hdr = HDRScreenWatch()

    // MARK: Ce qui est choisi

    private var hosts: [Host] { app.store.ordered }
    private var featuredBorrowed: BorrowedComputer? {
        borrowed.computers.first { $0.id == app.selectedID } ?? (hosts.isEmpty ? borrowed.computers.first : nil)
    }
    private var featuredConsole: PlayStationConsole? {
        guard featuredBorrowed == nil else { return nil }
        return playstation.consoles.first { $0.id == app.selectedID } ?? (hosts.isEmpty ? playstation.consoles.first : nil)
    }
    private var featured: Host? {
        featuredBorrowed != nil || featuredConsole != nil ? nil : hosts.first { $0.id == app.selectedID } ?? hosts.first
    }
    private var nothing: Bool { hosts.isEmpty && borrowed.computers.isEmpty && playstation.consoles.isEmpty }
    private var dark: Bool { scheme == .dark }
    private var pairedReveal: String { "\(welcome.pairedPending?.uuidString ?? "")|\(featured?.id.uuidString ?? "")|\(featured.map { app.store.stationBanner($0) != nil } ?? false)" }

    /// La rangée telle qu'elle est rangée : elle se réordonne sous le pointeur. Ses titres ont
    /// leur propre demi-seconde (`TitleStore.settling`) ; celle-ci tient le reste de la page.
    private var shownTitles: [String] { (featuredBorrowed?.id ?? featured?.id).flatMap(titles.list)?.titles.prefix(10).map { "titre " + $0.id } ?? [] }
    /// La page et ce qui s'y trouve sur le réseau : un changement déplace ce qu'on vise.
    private var aimed: [String] {
        [welcome.showing ? "welcome\(welcome.page.rawValue)" : journey.page.map { "\($0)" } ?? "\(app.homePage)"] + tiles.map(\.id) + shownTitles
            + (lent.map { [$0.title] + $0.actions.map(\.title) } ?? []) + found.newcomers(app.store).map(\.id) + playstation.newcomers.map(\.hostID) + found.known(app.store).map(\.id.uuidString)
    }

    private var hero: HomeHero? {
        if let c = featuredBorrowed { return HomeHero(borrowed: c, app: app, dark: dark) }
        if let h = featured {
            return HomeHero(host: h, app: app, dark: dark)
        }
        return nil
    }

    /// L'ordinateur d'un ami, ou celui-ci pendant qu'il est prêté : une colonne à part.
    private var lent: LendFacts? {
        if let c = featuredBorrowed { return .friend(c, app: app) }
        guard let h = featured else { return nil }
        if let v = app.store.lends[h.id], let f = LendFacts.host(v, h, app: app) { return f }
        return app.lendBack == h.id ? .back(h, app: app) : nil
    }

    private var shelf: TitleStore.Shelf? {
        if let c = featuredBorrowed { return borrowed.states[c.id]?.canBorrow == true ? titles.shelves[c.id] : nil }
        guard let h = featured, let shelf = titles.shelves[h.id] else { return nil }
        guard lent != nil else { return shelf }
        // Prêté, les titres restent, inactifs, avec leur raison ; rendu, ils s'ouvrent tout de suite,
        // sous « L'ordinateur est à vous ». Rien d'autre à montrer sous ces pages.
        guard case let .titles(all) = shelf, !all.isEmpty else { return nil }
        return shelf
    }
    /// Son ordinateur, prêté à quelqu'un en ce moment.
    private var lentOut: Bool { featured.map { app.store.lends[$0.id]?.isLent == true } ?? false }
    /// Les apps d'un ami se demandent une fois, à l'ouverture de sa carte.
    private var lentCard: String { featuredBorrowed.map { "\($0.id) \(borrowed.states[$0.id]?.canBorrow == true)" } ?? "" }

    private var kind: HomeLayout.Kind {
        if welcome.showing { return welcome.page == .intro ? .first : welcome.page == .account ? .small : .journey }
        if let p = journey.page { return p.kind }
        if nothing { return .journey }
        switch app.homePage {
        case .password, .reinstalled: return .journey
        case .consoleEnded: return .console
        case .home where lent != nil: return shelf != nil ? .withTitles : .lend
        case .home, .ended: return shelf == nil ? .alone : .withTitles
        }
    }

    private var tint: KN.Tint { welcome.showing || journey.page != nil ? .spectre : featuredConsole != nil ? .rubis : featured?.crystal ?? .spectre }

    var body: some View {
        GeometryReader { geo in
            let layout = HomeLayout(size: geo.size, kind: kind), u = layout.unit
            let hero = hero
            ZStack(alignment: .topLeading) {
                CrystalBlockSurface(driver.block, pointer: true)
                    .onChange(of: scene(hero), initial: true) { old, s in
                        driver.show(s, at: place(layout), animated: true)
                        startup.begin(driver.block, wakes: s.beam > 0 || s.opening > 0 || s.glow != nil ? nil : s.life == 1, at: place(layout), reduced: calm)
                    }
                    // L'image en direct va droit au bloc ; rien quand l'accueil est caché, ou sur une autre page.
                    .onChange(of: watched(hero), initial: true) { _, id in
                        app.near.live.show = { [driver] in driver.live($0) }
                        app.near.live.aim(id)
                    }
                    .onDisappear { app.near.live.aim(nil) }
                    .onReceive(NotificationCenter.default.publisher(for: NSWindow.didChangeOcclusionStateNotification)) { n in
                        if let w = n.object as? NSWindow, w === app.homeWindow { hidden = !w.occlusionState.contains(.visible) }
                    }
                    .onChange(of: layout) { _, l in driver.show(scene(hero), at: place(l), animated: false) }
                    // Plus rien à montrer (prêté, autre page) : « Tout voir » ne se rouvre pas tout seul.
                    .onChange(of: allTitles == nil) { _, gone in if gone, menu == .titles { menu = nil } }
                Group {
                    title
                    page(hero, layout)
                }
                .environment(\.knUnit, u)
                .knTheme(tint, overPicture: overPicture(hero))
                .arrives(startup)
                notice(u)
                menus(u)
            }
            .environment(\.knUnit, u)
            .environment(\.listGate, gate)
            .environment(\.knGate) { gate.run($0) }
            .onChange(of: aimed, initial: true) { _, ids in gate.show(ids) }
            .knTheme(tint)
            .coordinateSpace(.named(KNStage.space))
        }
        .ignoresSafeArea()
        .environment(\.knCommands, commands)
        .background(KN.Colors.background.color)
        .onPreferenceChange(KNDialogShown.self) { on in MainActor.assumeIsolated { asked = on; if on, menu == .search { menu = nil } } }
        // ⌘K, tant que cette fenêtre a le clavier : celle d'une session le garde pour l'ordinateur.
        .background { Button("") { toggleSearch() }.keyboardShortcut("k").disabled(!searches).opacity(0).accessibilityHidden(true) }
        .onChange(of: searches) { _, can in if !can, menu == .search { menu = nil } }
        .onExitCommand { if menu != nil { menu = nil } else if let p = journey.page { if p == .signingIn { journey.cancelSignIn() } else { journey.back() } } else if app.homePage != .home { app.homePage = .home } }
        .task(id: lentCard) { if let id = featuredBorrowed?.id { titles.showLent(await borrowed.titles(id), for: id) } }
        .task(id: discovery.found.map(\.id)) { await found.resolve(discovery.found) }
        // Le bandeau après un appairage sans compte, dès que la place est libre (Welcome.swift).
        .task(id: pairedReveal) {
            if let host = featured { welcome.revealPaired(host, stationBanner: app.store.stationBanner(host) != nil) }
        }
        // Un lien ouvert au tout premier lancement est passé devant : fini, la suite reprend.
        .onChange(of: journey.page == nil) { _, home in
            if home, !app.firstRun.searches { _ = app.firstRun.begin(fresh: app.neverUsed, onDiskImage: false) }
        }
        .onAppear {
            #if DEBUG
            if Vitrine.on {
                menu = app.demoMenu == "account" ? .account : app.demoMenu == "add" ? .add : app.demoMenu == "psn" ? .psn : app.demoMenu == "titles" ? .titles : nil
                search = app.demoSearch
                return
            }
            #endif
            // Rien ne cherche avant d'avoir annoncé la question de macOS sur le réseau local
            // (Cristal/PremierLancement.swift) : ni les ordinateurs, ni les consoles.
            app.firstRun.whenAllowed { [discovery, playstation] in
                discovery.start()
                // Consoles PlayStation : cherchées tant que l'accueil est à l'écran.
                playstation.startSearching { AppModel.shared.homeWindow?.isVisible ?? true }
            }
            #if DEBUG
            app.demoAppeared()
            if AppModel.demo, UserDefaults.standard.string(forKey: "screen") == "app" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { app.openAppSettings() }
            }
            #endif
        }
    }

    /// L'image des tout premiers écrans : aucun ordinateur n'est encore là.
    private static let first = KNImages.shared.image("bienvenue")

    private func scene(_ hero: HomeHero?) -> BlockScene {
        if welcome.showing {
            guard welcome.page != .computer else { return BlockScene(alive: false, dark: dark) }
            var s = BlockScene(dark: dark, picture: Self.first)
            if welcome.page == .intro { (s.beam, s.opening) = (1, 0.105) }
            return s
        }
        if let p = journey.page {
            var s = BlockScene(alive: false, dark: dark)
            s.beam = p.beam
            switch p {
            case .added, .connected:
                (s.alive, s.picture) = (true, (journey.added ?? app.store.ordered.first?.id).flatMap { imagery.cgImage($0) })
            case .accessGranted: s.glow = 0.5
            default: break
            }
            return s
        }
        if let c = featuredConsole {
            return BlockScene(id: c.id, stele: true, tint: .rubis, alive: playstation.status(c).online != false, dark: dark, picture: imagery.cgImage(c.id))
        }
        guard let hero else {
            var s = BlockScene(alive: false, dark: dark)
            // Un ordinateur est tout près : le bloc s'éveille à peine.
            if !found.newcomers(app.store).isEmpty { (s.glow, s.beam) = (0.12, 0.5) }
            return s
        }
        var s = hero.scene
        if app.homePage == .home, let lent { s.alive = !lent.dark }
        switch app.homePage {
        case .password, .reinstalled: (s.alive, s.faded) = (true, true)
        default: break
        }
        return s
    }

    private func place(_ l: HomeLayout) -> CrystalBlock.Place { featuredConsole != nil && journey.page == nil && !welcome.showing ? l.stele : l.block }

    /// Les textes sont posés sur une image : traits et gris plus francs.
    /// L'ordinateur dont l'accueil peut montrer l'image en direct.
    private func watched(_ hero: HomeHero?) -> UUID? {
        guard !hidden, !welcome.showing, journey.page == nil, app.homePage == .home, app.sessions.isEmpty, hero?.id == featured?.id else { return nil }
        return featured?.id
    }

    private func overPicture(_ hero: HomeHero?) -> Bool { scene(hero).picture != nil }

    /// Le nom de l'app, au centre de la barre de titre.
    private var title: some View {
        TitleText()
            .frame(maxWidth: .infinity)
            .accessibilityHidden(true)
    }

    @ViewBuilder private func page(_ hero: HomeHero?, _ l: HomeLayout) -> some View {
        if welcome.showing {
            WelcomePage(welcome: welcome, app: app, accounts: app.accounts, found: found, layout: l)
        } else if let p = journey.page {
            JourneyView(model: journey, page: p, app: app, found: found, accounts: app.accounts, layout: l)
        } else if nothing {
            Header(app: app, accounts: app.accounts, version: updates.available, open: false, openSettings: { app.openAppSettings() }, account: false, search: toggleSearch) {}
            EmptyHome(app: app, found: found.newcomers(app.store).first, layout: l)
        } else {
            switch app.homePage {
            case .home:
                Group {
                    if let console = featuredConsole {
                        ConsoleColumn(facts: ConsoleFacts(console, store: playstation, app: app, hdrScreen: Available.everything || hdr.hdr)) { menu = menu == .psn ? nil : .psn }
                            .modifier(Column(layout: l, top: 186, x: 536, width: 704))
                    } else if let lent {
                        LendColumn(facts: lent.gated(gate))
                            .contextMenu { if let c = featuredBorrowed { Button(LendText.removeComputer) { app.removeBorrowed(c) } } }
                            .modifier(Column(layout: l, top: l.column.y))
                    } else if let hero {
                        HeroColumn(hero: hero, alone: l.kind == .alone)
                            .id(hero.id)
                            .modifier(Column(layout: l, top: l.column.y - (hero.banner == nil || l.kind == .alone ? 0 : 12)))
                    }
                }
                if let host = featured, let shelf {
                    TitleRow(name: host.name, shelf: shelf, list: titles.list(host.id), off: app.store.status[host.id]?.online == false, away: lentOut,
                             planned: titles.planned.flatMap { $0.host == host.id ? $0.title : nil }, picture: imagery.cgImage(host.id), layout: l,
                             act: .init(open: { titles.choose($0, host.id) }, star: { titles.star($0, of: host.id) }, all: { showAll(host.id) },
                                        choose: { app.openSettings(host, section: .apps) }))
                    .onChange(of: host.id, initial: true) { _, id in titles.settles(id) }
                    // Rendu, la rangée répond de nouveau : pas au clic déjà parti.
                    .onChange(of: lentOut) { titles.settles(host.id) }
                }
                if let c = featuredBorrowed, let shelf {
                    TitleRow(name: c.title, shelf: shelf, list: titles.list(c.id), off: false, layout: l, act: .init(open: { t in unlessSettling(c.id) { app.borrow(c, title: t) } }, all: { showAll(c.id) }))
                        .onChange(of: c.id, initial: true) { _, id in titles.settles(id) }
                }
                bottom(l)
                header
            case let .ended(end):
                EndColumn(end: end, title: l.endTitle) { app.homePage = .home; app.connectAgain(end) } home: { app.homePage = .home }
                    .modifier(Column(layout: l, top: l.end))
            case let .consoleEnded(end):
                ConsoleEndColumn(end: end) {
                    app.homePage = .home
                    guard let c = playstation.console(end.console) else { return }
                    playstation.resume(c, app: app, rests: end.rests)
                } home: { app.homePage = .home }
                    .modifier(Column(layout: l, top: 232, x: 536, width: 704))
            case let .password(id):
                if let host = app.store.host(id) { PasswordPage(host: host, app: app, layout: l) }
            case let .reinstalled(id):
                if let host = app.store.host(id) { ReinstalledPage(host: host, app: app, layout: l) }
            }
        }
    }

    // MARK: En-tête

    private var header: some View {
        Header(app: app, accounts: app.accounts, version: updates.available, open: menu == .account, openSettings: { app.openAppSettings() }, consoles: featuredConsole == nil ? nil : { menu = nil; app.consoles.openAccounts() }, search: toggleSearch) { menu = menu == .account ? nil : .account }
    }

    // MARK: Rangée du bas

    /// Une liste par lieu : chez soi, puis chaque organisation d'un compte.
    private var lists: [String] {
        var out: [String] = []
        for h in hosts { let l = app.homeList(h); if !out.contains(l) { out.append(l) } }
        if out.contains(""), out.first != "" { out.removeAll { $0.isEmpty }; out.insert("", at: 0) }
        return out
    }
    private var shownList: String { featured.map(app.homeList) ?? list ?? "" }

    private var tiles: [HomeTile] {
        let current = featuredBorrowed?.id ?? featuredConsole?.id ?? featured?.id
        let chosen = featured == nil ? (list ?? "") : shownList
        var out = hosts.filter { $0.id != current && app.homeList($0) == chosen }.map { h in
            let s = app.store.status[h.id]
            let state = LinkText.status(s?.online, away: s?.away == true)
            return HomeTile(id: h.id.uuidString, kind: .computer, name: h.name,
                            state: app.store.stationChip(h) ? StationOfferText.chipped(state) : state,
                            dot: s?.online == nil ? .waiting : s?.online == true ? .on : .off, tint: h.crystal, alive: s?.online != false,
                            picture: imagery.thumbnail(h.id), menu: tileMenu(h)) { select(h.id) }
        }
        guard chosen.isEmpty else { return out }
        out += borrowed.computers.filter { $0.id != current }.map { c in
            let s = borrowed.states[c.id] ?? .checking
            return HomeTile(id: c.id.uuidString, kind: .borrowed, name: c.title, state: s.label ?? LinkText.status(nil),
                            dot: s.availability == .free || s.comesBack ? .on : s == .checking ? .waiting : .off, alive: s != .offline,
                            menu: [HomeAction(id: "borrow", title: LendText.borrow, enabled: s.answersBorrow(c, changed: borrowed.changed.contains(c.id)) && !app.sessions.isFull) { app.borrow(c) },
                                   HomeAction(id: "remove", title: LendText.removeComputer) { app.removeBorrowed(c) }]) { select(c.id) }
        }
        out += playstation.consoles.filter { $0.id != current }.map { c in
            let s = playstation.status(c)
            let mine = playstation.paired.contains(c.id)
            return HomeTile(id: c.id.uuidString, kind: .console, name: c.name, state: mine || s.online == nil || s == .offline ? s.text : gm("common.onYourNetwork"), dot: s.online == true ? .on : s == .offline ? .off : .waiting,
                            tint: .rubis, alive: s.online != false, picture: imagery.thumbnail(c.id)) { select(c.id) }
        }
        out += found.newcomers(app.store).map { n in
            HomeTile(id: "near-\(n.id)", kind: .nearby, name: n.name, state: Ecran.link("home.nearby"), dot: .waiting) { gate.run { app.add(link: n.candidate) } }
        }
        out += playstation.newcomers.map { f in
            HomeTile(id: "near-\(f.hostID)", kind: .nearbyConsole, name: f.name, state: Ecran.link("home.nearby"), dot: .waiting, tint: .rubis) { gate.run { playstation.pairing = PairTarget(found: f) } }
        }
        return out
    }

    private func tileMenu(_ h: Host) -> [HomeAction] {
        let on = app.store.status[h.id]?.online == true && !app.sessions.isFull
        var out: [HomeAction] = []
        if let session = app.sessions.session(for: h.id) {
            out.append(HomeAction(id: "show", title: Ecran.link("home.showSession")) { session.bringToFront() })
        } else {
            if !app.store.watchOnly(h) { out.append(HomeAction(id: "connect", title: Ecran.link("home.connect"), enabled: on) { app.connect(h) }) }
            if app.store.canWatch(h) || app.store.watchOnly(h) { out.append(HomeAction(id: "watch", title: Share.watchWord(.action), enabled: on) { app.watch(h) }) }
        }
        if app.sessions.session(for: h.id) == nil, app.store.lendAvailability(of: h.id).isAvailable {
            out.append(HomeAction(id: "lend", title: lend("lendTheComputer"), enabled: app.store.status[h.id]?.online == true) { select(h.id); app.lending = h })
        }
        out.append(HomeAction(id: "settings", title: LinkText.settingsTitle(h.name)) { app.openSettings(h) })
        return out
    }

    private func select(_ id: UUID) {
        // « L'ordinateur est à vous » se lit une fois.
        app.lendBack = nil
        app.selectedID = id
        app.homePage = .home
    }

    /// À l'accueil et à la fin d'une session ; ni pendant un parcours, ni sous une question.
    private var searches: Bool {
        guard Available.palette, !asked, !nearOpen, !welcome.showing, journey.page == nil else { return false }
        switch app.homePage { case .home, .ended, .consoleEnded: return true; case .password, .reinstalled: return false }
    }
    /// Un parcours, un mot de passe, une recherche.
    private var typing: Bool {
        if welcome.showing || journey.page != nil || menu == .search || menu == .titles { return true }
        switch app.homePage { case .password, .reinstalled: return true; case .home, .ended, .consoleEnded: return false }
    }
    private func toggleSearch() {
        if menu == .search { menu = nil; return }
        guard searches else { return }
        finder = SearchDesk(defaults: app.defaults) { x in menu = nil; app.choose(x) { menu = .account } }
        menu = .search
    }

    private func showAll(_ id: UUID) { titles.settles(id); search = TitleSearch(); menu = .titles }
    private func unlessSettling(_ id: UUID, _ act: () -> Void) { if !titles.settling(id) { act() } }

    private var allTitles: TitleList? { !lentOut && app.homePage == .home && shelf != nil ? (featuredBorrowed?.id ?? featured?.id).flatMap(titles.list) : nil }

    private func bottom(_ l: HomeLayout) -> some View {
        let u = l.unit
        return HStack(spacing: 26 * u) {
            if lists.count > 1 {
                KNChoice(label: Ecran.link("home.others"), options: lists.map { .init(id: $0, title: app.homeListName($0)) }, selection: shownList) { choice in
                    list = choice
                    if let first = hosts.first(where: { app.homeList($0) == choice }) { select(first.id) }
                }
                .fixedSize()
            }
            HStack(spacing: 26 * u) {
                TileStrip(tiles: tiles, yours: featuredBorrowed != nil).padding(.leading, lists.count > 1 || featuredConsole != nil ? 0 : -8 * u)
                    .overlay(alignment: .topLeading) {
                        if featuredBorrowed != nil, !tiles.isEmpty { LendYours().offset(y: -23 * u) }
                    }
                    .offset(y: featuredBorrowed != nil ? -7.5 * u : 0)
                if app.welcome.cardVisible, featured != nil { AccountInvite(welcome: app.welcome, accounts: app.accounts).fixedSize() }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            KNButton(featuredConsole == nil ? Ecran.link("titles.plus") : gm("common.addAComputerOrA"), icon: .plus, kind: .bare) { menu = menu == .add ? nil : .add }
                .fixedSize()
                .knCommand("add")
        }
        .frame(height: 72 * u)
        .padding(.leading, 40 * u)
        .padding(.trailing, 28 * u)
        .padding(.bottom, 20 * u)
        .frame(maxHeight: .infinity, alignment: .bottom)
        .accessibilityElement(children: .contain)
    }

    // MARK: Menus et avis

    @ViewBuilder private func menus(_ u: CGFloat) -> some View {
        // Relu à chaque changement de l'accueil, pas à chaque image de l'ouverture.
        let known = menu == .search ? app.searchable(featured ?? hosts.first) : nil
        // Un clic à côté referme.
        if menu != nil {
            (menu == .titles || menu == .search ? KN.color(0x05070A, scheme == .dark ? 0.64 : 0.58) : .clear).contentShape(Rectangle()).onTapGesture { menu = nil }.accessibilityHidden(true)
        }
        KNSurface(shown: menu == .account, from: commands.frames["account"]) {
            AccountMenu(app: app, accounts: app.accounts) { menu = nil }
        }
        .shadow(color: KN.color(0x05070A, 0.3), radius: 26 * u, y: 14 * u)
        .padding(.top, 92 * u).padding(.trailing, 28 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
        KNSurface(shown: menu == .psn, from: commands.frames["compte"]) {
            if let c = featuredConsole { ConsoleAccounts(facts: ConsoleFacts(c, store: playstation, app: app, hdrScreen: hdr.hdr), add: { app.consoles.start(PairTarget(console: c, live: playstation.live(c))) }) { menu = nil } }
        }
        .shadow(color: KN.color(0x05070A, 0.3), radius: 26 * u, y: 14 * u)
        .offset(x: commands.frames["compte"]?.minX ?? 0, y: (commands.frames["compte"]?.maxY ?? 0) + 8 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        KNSurface(shown: menu == .titles && allTitles != nil, from: commands.frames["titles"]) {
            if let c = featuredBorrowed, let list = allTitles {
                AllTitles(name: c.title, list: list, search: $search, open: { t in unlessSettling(c.id) { menu = nil; app.borrow(c, title: t) } }, star: { _ in }) { menu = nil }
                    .onChange(of: search) { titles.settles(c.id) }
            } else if let host = featured, let list = allTitles {
                AllTitles(name: host.name, list: list, search: $search, open: { t in unlessSettling(host.id) { menu = nil; app.open(t, on: host) } }, star: { titles.star($0, of: host.id) }) { menu = nil }
                    .onChange(of: search) { titles.settles(host.id) }
            }
        }
        .shadow(color: KN.color(0x05070A, 0.3), radius: 26 * u, y: 14 * u)
        .padding(.top, 58 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        KNSurface(shown: menu == .search, from: commands.frames["search"], steady: true) {
            if let desk = finder {
                SearchPanel(all: known, desk: desk, picture: app.searchPicture) { menu = nil }.id(ObjectIdentifier(desk))
            }
        }
        .shadow(color: KN.color(0x05070A, 0.3), radius: 26 * u, y: 14 * u)
        .padding(.top, 92 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        KNSurface(shown: menu == .add, from: commands.frames["add"]) {
            VStack(spacing: 0) {
                KNMenuRow(Ecran.link("home.add"), icon: .plus) { menu = nil; app.add() }
                KNMenuRow(Ecran.link("home.join"), icon: .code) { menu = nil; app.join() }
                if featuredConsole != nil { KNMenuRow(gm("common.accountsAndConsoles"), icon: .pad) { menu = nil; app.consoles.openAccounts() } }
                if Available.extraDisplay, !app.near.computers.isEmpty {
                    KNMenuRow(Ecran.link("titles.useAsDisplay.menu"), icon: .ecranplus) { menu = nil; app.near.offering = true }
                }
            }
            .padding(6 * u)
            .frame(width: 326 * u)
            .knPanel()
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Text(verbatim: Ecran.link("titles.plus")))
        }
        .shadow(color: KN.color(0x05070A, 0.3), radius: 26 * u, y: 14 * u)
        .padding(.bottom, 86 * u).padding(.trailing, 28 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
        ConfirmUpdate(app: app)
        HomeDialogs(app: app, found: found)
        NearDialogs(near: app.near, app: app, auto: app.autoTest, busy: asked || typing) { on in nearOpen = on; if on, menu == .search { menu = nil } }
            // `asked` : les autres questions, pas celle-ci, qui se cacherait elle-même.
            .transformPreference(KNDialogShown.self) { $0 = false }
    }

    private func notice(_ u: CGFloat) -> some View { HomeNotice(app: app, u: u) }
}

private extension LendFacts {
    /// « Reprendre » devient « Reprendre tout de suite » au même endroit : un double clic ne doit pas couper l'ami.
    @MainActor func gated(_ gate: ListGate) -> LendFacts {
        var f = self
        f.actions = actions.map { a in HomeAction(id: a.id, title: a.title, icon: a.icon, kind: a.kind, enabled: a.enabled, help: a.help) { gate.run(a.run) } }
        return f
    }
}

/// L'avis bref de l'app, en bas de la fenêtre de l'accueil.
struct HomeNotice: View {
    @ObservedObject var app: AppModel
    let u: CGFloat
    var body: some View {
        KNSurface(shown: app.toast != nil, radius: KN.Radius.window) {
            KNNotice(text: app.toast ?? app.lastToast, icon: app.toastWarning ? .aide : app.toastIcon, warning: app.toastWarning)
        }
        .padding(.horizontal, 20 * u)
        .padding(.bottom, 104 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .allowsHitTesting(false)
    }
}
#endif

/// Le nom de l'app dans la barre de titre.
struct TitleText: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNText("KyberNow Link", .body(13.5, weight: 550), color: kn.muted, maxLines: 1)
            .frame(height: 40 * u)
    }
}

/// Pose une colonne de texte à sa place dans la fenêtre.
struct Column: ViewModifier {
    let layout: HomeLayout
    let top: CGFloat
    var x: CGFloat?
    var width: CGFloat?
    func body(content: Content) -> some View {
        let p = layout.point(x ?? layout.column.x, top)
        content
            .frame(width: (width ?? layout.column.width) * layout.unit, alignment: .leading)
            .padding(.leading, p.x)
            .padding(.top, p.y)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}
