// Le modèle de l'app iPhone et iPad, sous les noms que lisent les vues de
// l'accueil communes avec le Mac (apps/macos/KyberNow/Cristal) : une action
// porte le même nom partout, chaque app la fait à sa façon.

import KyberKit
import SwiftUI
import UIKit

/// Les commandes du menu du compte.
enum MenuAction {
    case switchAccount(String), manageAccount(String), signOutAccount(String)
}

extension SessionController {
    /// Une seule session, déjà à l'écran.
    func bringToFront() {}
}

/// Les sessions vues de l'accueil : une seule à la fois sur iPhone et iPad.
@MainActor
struct TouchSessions {
    let app: AppModel
    var all: [SessionController] { app.session.map { [$0] } ?? [] }
    var isEmpty: Bool { !app.inSession }
    var isFull: Bool { app.inSession }
    func session(for host: UUID) -> SessionController? { all.first { $0.host.id == host } }
}

/// L'écran que la session demandera, dit comme sur toutes les apps.
enum HomeScreen {
    #if DEBUG
    /// Vitrine : la ligne des maquettes, à la place de l'écran de cet appareil.
    nonisolated(unsafe) static var demoLines: [UUID: String] = [:]
    static func demoLine(_ id: UUID) -> String? { demoLines[id] }
    #else
    static func demoLine(_ id: UUID) -> String? { nil }
    #endif

    @MainActor static func line(for host: Host, info: HostInfo?) -> String {
        if let line = demoLine(host.id) { return line }
        let m = DeviceDisplay.mode(for: host.settings)
        let virtual = host.settings.display != .physical && (info?.virtualDisplay ?? true)
        return LinkText.screen(width: m.width, height: m.height, refresh: m.refresh, virtual: virtual,
                               sizedForThisScreen: host.settings.display != .custom,
                               hdr: host.settings.hdrOn(info, screenHDR: HDRDisplay.isHDR(nil)))
    }
}

extension AppModel {
    /// L'accueil est à l'écran : les consoles se cherchent tant qu'aucune session ne tourne.
    func stageAppeared() {
        launched = true
        #if DEBUG
        if TouchVitrine.on { return }
        ConsoleDemo.apply(self)
        #endif
        if selected == nil { selected = store.ordered.first?.id }
        welcome.showIfNeeded()
        playstation.startSearching { [weak self] in
            guard let self else { return false }
            return !self.inSession && UIApplication.shared.applicationState == .active
        }
    }

    /// Une fenêtre est devant l'accueil : le clavier est à elle, rien n'agit derrière.
    var windowOpen: Bool {
        asks || panel != nil || menu != nil || settingsPage != nil
    }

    /// On tape, ou une question est posée : une demande d'écran attend (Cristal/NearTouch.swift).
    var asks: Bool {
        journeying || removing != nil || signingOut != nil || mobileDataAsk != nil || calibrating
            || lending != nil || borrowPassword != nil || journey.lent != nil || journey.lentAccount || journey.invite != nil || consoles.pair != nil || consoles.accounts != nil
            || welcome.away != nil || store.stationConfirm?.home == true || store.stationNotice != nil
    }

    var selectedID: UUID? {
        get { selected }
        set { selected = newValue }
    }
    var sessions: TouchSessions { TouchSessions(app: self) }

    func connect(_ host: Host) { connect(host.id) }
    func watch(_ host: Host) { watch(host.id) }
    enum Route { case home }
    /// L'accueil : sur iPhone et iPad, il est toujours là, dessous.
    var route: Route { get { .home } set {} }
    /// Un ordinateur vient d'être ajouté.
    func paired(_ host: Host) {
        if welcome.showing { welcome.finish() }
        welcome.paired(host)
        if welcome.pairedPending == host.id { selected = host.id }
    }

    /// Un parcours, ou le premier lancement, tient la place de l'accueil.
    /// Où l'on est, pour une réponse qui tarde.
    var place: HomePlace<HomePage> { HomePlace(page: homePage, selected: selected, covered: windowOpen) }

    var journeying: Bool { session == nil && (journey.page != nil || welcome.showing && launched) }

    func add(link: Candidate? = nil) { panel = nil; if let link { journey.choose(link) } else { journey.add() } }
    func join(link: ShareJoinLink? = nil) { panel = nil; journey.join(link) }
    /// Mot de passe changé : le code va à cet ordinateur, sans repasser par la liste.
    func askWithCode(_ c: Candidate) { add(link: c) }
    func scan() { panel = nil; journey.scan() }
    /// Une console, par son compte puis son code.
    func addConsole() { panel = nil; menu = nil; consoles.openAccounts() }

    func openSettings(_ host: Host) { settingsPage = .computer(host.id, nil) }
    func openSettings() { settingsPage = .app(nil) }

    func openSettings(_ host: Host, section: RgSection) { settingsPage = .computer(host.id, section) }

    /// Auto sans test gardé : le panneau du test (AutoProfile.swift).
    func apply(_ profile: Profile, to host: Host) { autoTest.choose(profile, for: host) }

    /// Pas de réponse sur ce réseau, ni par le relais : peut-être « Hors de chez vous ? ».
    func retry(_ host: Host) async {
        await store.retry(host)
        if welcome.offerAway(host, status: store.status[host.id]) { return }
        if store.status[host.id]?.online != true { show(String(localized: "\(host.name) ne répond pas encore")) }
    }

    func openAdmin(_ host: Host) {
        guard !store.demo, let url = store.adminURL(for: host) else { return }
        UIApplication.shared.open(url)
    }

    func perform(_ action: MenuAction) {
        func account(_ key: String) -> KyberAccount? { accounts.accounts.first { $0.key == key } }
        switch action {
        case let .switchAccount(key): account(key).map(accounts.switchAccount)
        case let .manageAccount(key): if let url = account(key).flatMap({ URL(string: $0.console) }) { UIApplication.shared.open(url) }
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

    /// « Envoyer le journal » : préparé, puis la feuille de partage du système.
    func sendJournal() {
        Task { @MainActor in
            guard let url = try? await AppJournal.file(), let top = UIApplication.shared.topController else { return }
            let share = UIActivityViewController(activityItems: [url], applicationActivities: nil)
            // Sur iPad, une bulle : elle part du bas de l'écran.
            share.popoverPresentationController?.sourceView = top.view
            share.popoverPresentationController?.sourceRect = CGRect(x: top.view.bounds.midX, y: top.view.bounds.maxY - 40, width: 1, height: 1)
            top.present(share, animated: true)
        }
    }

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
        if store.demo { return }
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

    /// Prêté : ses titres restent, ternis, avec leur raison, sans « Tout voir ».
    func titlesLent(_ id: UUID) -> Bool { store.lends[id]?.isLent == true }

    /// Les titres de cet ordinateur se touchent ; sinon, ils se voient.
    func titlesOpen(_ id: UUID) -> Bool { HomeRules.touchesTitles(allowed: titles.opens(id), lent: titlesLent(id)) }

    /// Un titre choisi : la session s'ouvre et il se lance. Ordinateur éteint :
    /// réveillé d'abord, le titre gardé jusqu'à sa réponse.
    func open(_ title: GameTitle, on id: UUID) {
        guard let host = store.host(id), HomeRules.opensTitle(session: session != nil, console: consoleSession != nil, allowed: titles.opens(id), lent: store.lends[id]?.isLent == true) else { return }
        panel = nil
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
    func plannedTitle() {
        guard let p = titles.planned else { return }
        if HomeRules.forgets(since: p.since) { titles.planned = nil; return }
        if store.status[p.host]?.online == true {
            titles.planned = nil
            // Le temps de lire « en ligne », comme dans la maquette.
            let from = place
            guard from.page == .home, !from.covered else { return }
            Task {
                try? await Task.sleep(for: .milliseconds(900))
                guard selected == p.host, place == from, titles.planned == nil, let host = store.host(p.host) else { return }
                // Prêté entre-temps ? Son état ne vient qu'avec la réponse entière.
                await store.refresh(host)
                guard selected == p.host, place == from, titles.planned == nil, UIApplication.shared.applicationState == .active,
                      HomeRules.opensKept(online: store.status[p.host]?.online == true, session: session != nil, console: consoleSession != nil, allowed: titles.opens(p.host), lent: store.lends[p.host]?.isLent == true) else { return }
                connect(p.host, title: p.title)
            }
        } else if !store.waking.contains(p.host), store.host(p.host).map(store.canWake) == true {
            titles.planned = nil
        }
    }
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

extension UIApplication {
    /// Le contrôleur au premier plan de la fenêtre de l'app.
    var topController: UIViewController? {
        let scene = connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.session.role == .windowApplication }
        var top = scene?.keyWindow?.rootViewController
        while let next = top?.presentedViewController { top = next }
        return top
    }
}

extension ComputerSection {
    /// La rubrique d'aujourd'hui pour un nom d'avant (liens, démonstrations).
    var page: RgSection {
        switch self { case .picture: .image; case .sound: .son; case .controls: .commandes; case .network: .connexion; case .statistics: .fiche; case .station: .maj }
    }
}

extension HostImagery {
    /// L'image d'un ordinateur pour le bloc et les vignettes : le même objet tant qu'elle ne change pas.
    func cgImage(_ id: UUID) -> CGImage? { pictures[id]?.image.cgImage }

    /// La même, réduite une fois pour toutes.
    func thumbnail(_ id: UUID) -> CGImage? {
        guard let p = pictures[id], let full = p.image.cgImage else { return nil }
        if let t = small[id], t.date == p.date { return t.image }
        let w = 384, h = max(1, full.height * w / max(1, full.width))
        guard full.width > w, let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                                  bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return full }
        ctx.interpolationQuality = .high
        ctx.draw(full, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let made = ctx.makeImage() else { return full }
        small[id] = (p.date, made)
        return made
    }
}

#if DEBUG
extension HostImagery {
    /// Vitrine : une image des maquettes et sa vignette, sans rien écrire sur l'appareil.
    func demoSet(_ image: CGImage, for host: Host, source: Source, thumbnail: CGImage? = nil) {
        let date = Date()
        setPicture(Picture(image: UIImage(cgImage: image), date: date, source: source), for: host.id)
        small[host.id] = (date, thumbnail ?? image)
    }
}
#endif
