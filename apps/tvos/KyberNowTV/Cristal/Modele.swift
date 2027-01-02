// Le modèle de l'app Apple TV, sous les noms que lisent les vues de l'accueil
// communes avec le Mac, l'iPhone et l'iPad (apps/macos/KyberNow/Cristal) : une
// action porte le même nom partout, chaque app la fait à sa façon.

import Combine
import KyberKit
import SwiftUI

enum MenuAction {
    case switchAccount(String), manageAccount(String), signOutAccount(String)
}

enum HomeRemoval: Identifiable {
    case computer(Host), borrowed(BorrowedComputer), console(PlayStationConsole)
    var id: UUID {
        switch self { case let .computer(h): h.id; case let .borrowed(c): c.id; case let .console(c): c.id }
    }
    var question: String {
        switch self {
        case let .computer(h): StationText.removeQuestion(h.name)
        case let .borrowed(c): LendText.removeQuestion(c.hostName)
        case let .console(c): StationText.removeQuestion(c.name)
        }
    }
}

extension SessionController {
    /// Une seule session, déjà à l'écran.
    func bringToFront() {}
}

enum WakeSettings { case veille }

/// L'Apple TV n'a pas de sons d'interface : ceux que les parcours communs demandent ne s'entendent pas.
enum UISound { case key, snag, knock }
@MainActor struct UISounds {
    static let shared = UISounds()
    func play(_ s: UISound, id: String? = nil) {}
}

/// Les sessions vues de l'accueil : une seule à la fois.
@MainActor
struct TVSessions {
    let app: AppModel
    var all: [SessionController] { app.session.map { [$0] } ?? [] }
    var isEmpty: Bool { !app.inSession }
    var isFull: Bool { app.inSession }
    func session(for host: UUID) -> SessionController? { all.first { $0.host.id == host } }
}

/// L'écran que la session demandera, dit comme sur toutes les apps.
enum HomeScreen {
    #if DEBUG
    nonisolated(unsafe) static var demoLines: [UUID: String] = [:]
    static func demoLine(_ id: UUID) -> String? { demoLines[id] }
    #else
    static func demoLine(_ id: UUID) -> String? { nil }
    #endif

    /// Même calcul que la session ; « …, en HDR » quand le HDR sera demandé.
    @MainActor static func line(for h: Host, info: HostInfo?) -> String {
        if let line = demoLine(h.id) { return line }
        let m = TVDisplay.mode(for: h.settings), tv = TVDisplay.native
        return LinkText.screen(width: m.width, height: m.height, refresh: m.refresh,
                               virtual: h.settings.display != .physical && (info?.virtualDisplay ?? true),
                               sizedForThisScreen: m.width == tv.width && m.height == tv.height,
                               hdr: h.settings.hdrOn(info, screenHDR: HDRDisplay.isHDR()))
    }
}

extension AppModel {
    static var shared: AppModel? { current }
    var inSession: Bool { session != nil || consoleSession != nil }
    var selectedID: UUID? { get { selected } set { selected = newValue } }
    var sessions: TVSessions { TVSessions(app: self) }
    /// Un ordinateur vient d'être ajouté : l'accueil proposera un compte.
    func paired(_ host: Host) { welcome.paired(host) }
    /// Un parcours est ouvert à la place de l'accueil.
    var journeying: Bool { session == nil && journey.page != nil }

    func connect(_ host: Host) { connect(host.id) }
    func watch(_ host: Host) { watch(host.id) }
    /// `link` : l'ordinateur choisi, le seul à recevoir le code.
    func add(link: Candidate? = nil) {
        leaveFor(welcome.showing ? .welcome : .home)
        if let link { journey.choose(link) } else { journey.add() }
    }

    /// Une session s'ouvre d'ailleurs (Top Shelf, lien) : rien ne reste ouvert devant ou dessous.
    func closeWindows() {
        if journey.page != nil { journey.close() }
        consoles.closePair()
        consoles.closeAccounts()
        closeFriendSheet()
        allTitles = nil
        accountMenu = false
        (removing, signingOut) = (nil, nil)
        welcome.away = nil
        if let c = store.stationConfirm, c.home {
            store.stationConfirm = nil
            store.cancelStationFromBanner(c.hostID)
        }
        homePage = .home
    }
    func join(link: ShareJoinLink? = nil) {
        leaveFor(welcome.showing ? .welcome : .home)
        journey.join(link)
    }
    /// Un parcours s'ouvre ; fini, on revient à cet écran.
    func leaveFor(_ back: Screen) {
        closeWindows()
        journeyReturn = back
        screen = .home
    }
    func openSettings(_ host: Host) { showSettings(host.id) }
    /// « Veille et réveil » : dans « Réseau », tant que les réglages d'avant sont là.
    func openSettings(_ host: Host, section: WakeSettings) { showSettings(host.id, section: .network) }
    func openSettings(_ c: PlayStationConsole) { screen = .consoleSettings(c.id) }
    /// Admin s'ouvre par le QR code de la rubrique Station.
    func openAdmin(_ host: Host) { showSettings(host.id, section: .station) }

    /// Auto sans test gardé : le panneau du test (AutoProfile.swift).
    func apply(_ profile: Profile, to host: Host) { autoTest.choose(profile, for: host) }

    /// Pas de réponse sur ce réseau, ni par le relais : peut-être « Hors de chez vous ? ».
    func retry(_ host: Host) async {
        await store.retry(host)
        if welcome.offerAway(host, status: store.status[host.id]) { return }
        if store.status[host.id]?.online != true { show(String(localized: "\(host.name) ne répond pas encore"), warning: true) }
    }

    func perform(_ action: MenuAction) {
        func account(_ key: String) -> KyberAccount? { accounts.accounts.first { $0.key == key } }
        switch action {
        case let .switchAccount(key):
            // Pas de confirmation : l'action dit déjà ce qu'elle fait ; puis le code sur le même relais.
            guard let a = account(key) else { return }
            accounts.signOut(a)
            showAccountCode(relay: a.relay, from: .home)
        case let .manageAccount(key): showAccounts(from: .home, managing: key)
        case let .signOutAccount(key): signingOut = account(key)
        }
    }

    /// « Réessayer », après un échec : une nouvelle session dès que l'ancienne a quitté l'écran.
    func reconnect(_ host: Host) {
        Task {
            for _ in 0 ..< 40 where session != nil { try? await Task.sleep(for: .milliseconds(50)) }
            if let h = store.host(host.id) { connect(h) }
        }
    }

    /// Le journal part par un QR code (Réglages de l'app).
    func sendJournal() { screen = .appSettings }

    /// Retirer un ordinateur, une console, l'ordinateur d'un ami : après la question.
    func remove(_ item: HomeRemoval) {
        let was = selected == item.id
        switch item {
        case let .computer(h): store.remove(h)
        case let .borrowed(c): removeBorrowed(c)
        case let .console(c): playstation.remove(c)
        }
        if was { selected = store.ordered.first?.id ?? borrowed.computers.first?.id ?? playstation.consoles.first?.id }
    }
}

// MARK: - Jeux et apps

extension AppModel {
    /// La rangée des titres : la copie de l'appareil d'abord, puis chaque réponse.
    func startTitles() {
        titles.open = { [weak self] in self?.open($0, on: $1) }
        titles.starred = { [weak self] t, _, on in self?.show(Ecran.link(on ? "titles.mis" : "titles.enleve", ["t": t.name]), icon: .etoile) }
        #if DEBUG
        if store.demo {
            // `-demoTitles YES` : des titres inventés sous l'ordinateur choisi, sans rien lire ni garder.
            if UserDefaults.standard.bool(forKey: "demoTitles") { DispatchQueue.main.async { [weak self] in self?.demoTitles() } }
            return
        }
        #endif
        titles.console = { [weak self] id in self.flatMap { app in app.store.host(id).flatMap { app.store.console(for: $0) } } }
        store.onAnswer = { [weak titles] in titles?.answered($0, $1) }
        store.onRemoved = { [weak titles] in titles?.forget($0) }
        // Un titre attend son ordinateur : à chaque réponse, une fois l'état posé.
        plannedWatch = store.objectWillChange.receive(on: DispatchQueue.main).sink { [weak self] _ in
            if self?.titles.planned != nil { self?.plannedTitle() }
        }
        titles.start(store.hosts.map(\.id), directory: TitleStore.directory)
    }

    #if DEBUG
    private func demoTitles() {
        guard let id = selected else { return }
        let names = ["Valrouge", "Cap Mistral", "Quinconce", "Col de Minuit", "Potager & Cie", "Rue Cobalt", "Petite Citadelle", "Profondeur 300", "La Veilleuse", "Navigateur", "Fichiers"]
        titles.set(.titles(names.enumerated().map { i, n in
            GameTitle(id: "demo\(i)", name: n, origin: i > 8 ? "app" : i % 2 == 0 ? "steam" : "gog", source: i > 8 ? "Apps" : i % 2 == 0 ? "Steam" : "GOG", isApp: i > 8, cover: nil, art: nil,
                      lastPlayed: nil, initials: String(n.prefix(2)).uppercased(), tint: i)
        }), for: id)
        // `-demoLentAfter`, `-demoLentUntil` : prêté, puis rendu, en secondes après l'arrivée.
        let after = UserDefaults.standard.double(forKey: "demoLentAfter"), until = UserDefaults.standard.double(forKey: "demoLentUntil"), store = store
        guard after > 0 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + after) {
            store.setDemoLend(LendView(enabled: true, state: .lent, borrower: LendBorrower(name: "Sam", since: .now, until: Date().addingTimeInterval(3600), connected: true)), for: id)
        }
        if until > after { DispatchQueue.main.asyncAfter(deadline: .now() + until) { store.setDemoLend(nil, for: id) } }
    }
    #endif

    /// Un titre choisi : la session s'ouvre et il se lance. Ordinateur éteint :
    /// réveillé d'abord, le titre gardé jusqu'à sa réponse.
    func open(_ title: GameTitle, on id: UUID) {
        guard let host = store.host(id), HomeRules.opensTitle(session: session != nil, console: consoleSession != nil, allowed: titles.opens(id), lent: store.lends[id]?.isLent == true) else { return }
        allTitles = nil
        guard store.status[id]?.online == false else {
            titles.planned = nil
            connect(id, title: title)
            return
        }
        let planned = TitleStore.Planned(host: id, title: title)
        titles.planned = planned
        // Deux minutes, pas plus : une session ne s'ouvre jamais seule longtemps après.
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(HomeRules.patience + 1))
            if self?.titles.planned == planned { self?.titles.planned = nil }
        }
        if store.canWake(host) { store.wake(host) } else { Task { await retry(host) } }
    }

    /// L'ordinateur attendu répond, ou ne répondra pas.
    private func plannedTitle() {
        guard let p = titles.planned else { return }
        if HomeRules.forgets(since: p.since) { titles.planned = nil; return }
        if store.status[p.host]?.online == true {
            titles.planned = nil
            // Le temps de lire « en ligne », comme dans la maquette.
            Task {
                try? await Task.sleep(for: .milliseconds(900))
                guard selected == p.host, titles.planned == nil, screen == .home, let host = store.host(p.host) else { return }
                // Prêté entre-temps ? Son état ne vient qu'avec la réponse entière.
                await store.refresh(host)
                guard selected == p.host, titles.planned == nil, screen == .home, !homeCovered, UIApplication.shared.applicationState == .active,
                      HomeRules.opensKept(online: store.status[p.host]?.online == true, session: session != nil, console: consoleSession != nil, allowed: titles.opens(p.host), lent: store.lends[p.host]?.isLent == true) else { return }
                connect(p.host, title: p.title)
            }
        } else if !store.waking.contains(p.host), store.host(p.host).map(store.canWake) == true {
            titles.planned = nil
        }
    }
}

extension HomeHero {
    /// Une console PlayStation : son état, son jeu en cours, un seul geste pour jouer. Les fiches
    /// des consoles du Mac et de l'iPhone (Consoles.swift) arrivent avec l'étape des consoles.
    @MainActor init(console c: PlayStationConsole, app: AppModel, dark: Bool) {
        let store = app.playstation, status = store.status(c), paired = store.paired.contains(c.id)
        self.init(id: c.id, name: c.name, system: c.model, state: status.text,
                  dot: status.online == true ? .on : status.online == nil ? .waiting : .off,
                  detail: store.live(c)?.runningApp.map { Detail.line(gm("common.isOpenOnTheConsole", ["j": $0])) } ?? .none,
                  scene: BlockScene(id: c.id, stele: true, tint: .rubis, alive: status.online != false, dark: dark, picture: app.store.imagery.cgImage(c.id)))
        func main(_ title: String, icon: KN.Icon? = nil, enabled: Bool = true, _ run: @escaping () -> Void) -> HomeAction {
            HomeAction(id: "main", title: title, icon: icon, kind: .primary, enabled: enabled, run: run)
        }
        let first: HomeAction = if !paired { main(PSText.pair) { store.pairing = PairTarget(console: c, live: store.live(c)) } }
        else if store.waking.contains(c.id) { main(PSText.waking, enabled: false) {} }
        else if store.reaching.contains(c.id) { main(PSText.connecting, enabled: false) {} }
        else {
            switch status {
            case .on: main(PSText.play) { store.play(c, app: app) }
            case .away: main(PSText.play) { store.playAway(c, app: app) }
            case .standby: main(PSText.wakeAndPlay, icon: .power) { store.wakeAndPlay(c, app: app) }
            case .offline: main(Ecran.link("home.retry"), icon: .update) { Task { await store.searchOnce() } }
            case .searching: main(PSText.play, enabled: false) {}
            }
        }
        actions = [first]
        // Associée avec plusieurs comptes : celui de la partie ; un appui passe au suivant.
        let accounts = paired ? store.pairedAccounts(c) : []
        if accounts.count > 1, let now = store.chosenAccount(c) ?? accounts.first {
            let next = accounts[((accounts.firstIndex { $0.id == now.id } ?? 0) + 1) % accounts.count]
            actions.append(HomeAction(id: "psn", title: store.name(now), icon: .accounts) { store.choose(next, for: c) })
        }
        actions.append(HomeAction(id: "settings", title: gm("common.consoleSettings")) { app.openSettings(c) })
    }
}

extension HostImagery {
    /// L'image d'un ordinateur pour le bloc et les vignettes : le même objet tant qu'elle ne change pas.
    func cgImage(_ id: UUID) -> CGImage? { pictures[id]?.image.cgImage }

    /// La même, réduite une fois pour toutes.
    func thumbnail(_ id: UUID) -> CGImage? {
        guard let p = pictures[id], let full = p.image.cgImage else { return nil }
        if let t = small[id], t.date == p.date { return t.image }
        let w = 480, h = max(1, full.height * w / max(1, full.width))
        guard full.width > w, let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                                  bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return full }
        ctx.interpolationQuality = .high
        ctx.draw(full, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let made = ctx.makeImage() else { return full }
        small[id] = (p.date, made)
        return made
    }
}
