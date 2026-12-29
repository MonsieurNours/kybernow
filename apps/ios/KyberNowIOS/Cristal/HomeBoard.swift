// Ce que montre l'accueil, une fois pour les deux formes : la suite des
// ordinateurs (les siens, ceux des amis, les consoles, ceux trouvés sur le
// réseau), celui qui est choisi, et ce que l'on peut en faire. Le téléphone
// passe de l'un à l'autre du doigt ; la tablette montre les autres en bas.

import CryptoKit
import KyberKit
import SwiftUI

extension UUID {
    /// Le même identifiant pour le même nom : une trouvaille du réseau n'en a pas.
    init(named name: String) {
        let d = Array(SHA256.hash(data: Data(name.utf8)))
        self.init(uuid: (d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7], d[8], d[9], d[10], d[11], d[12], d[13], d[14], d[15]))
    }
}

@MainActor
struct HomeBoard {
    enum Item: Identifiable {
        case computer(Host), borrowed(BorrowedComputer), console(PlayStationConsole)
        case nearby(FoundComputers.Item), nearbyConsole(PlayStation.Found)

        var id: UUID {
            switch self {
            case let .computer(h): h.id
            case let .borrowed(c): c.id
            case let .console(c): c.id
            case let .nearby(n): UUID(named: "ordinateur \(n.id)")
            case let .nearbyConsole(f): UUID(named: "console \(f.hostID)")
            }
        }
    }

    let app: AppModel
    let dark: Bool
    let items: [Item]
    let index: Int

    init(app: AppModel, found: FoundComputers, dark: Bool) {
        self.app = app
        self.dark = dark
        var all: [Item] = app.store.ordered.map(Item.computer)
        all += app.borrowed.computers.map(Item.borrowed)
        all += app.playstation.consoles.map(Item.console)
        // Une trouvaille seule ne remplace pas l'accueil vide, qui la propose déjà.
        if !all.isEmpty {
            all += found.newcomers(app.store).map(Item.nearby)
            all += app.playstation.newcomers.map(Item.nearbyConsole)
        }
        items = all
        index = all.firstIndex { $0.id == app.selected } ?? 0
    }

    var current: Item? { items.indices.contains(index) ? items[index] : nil }
    var empty: Bool { items.isEmpty }
    var host: Host? { if case let .computer(h)? = current { h } else { nil } }
    /// Un ordinateur prêté, le sien ou celui d'un ami : sa page prend la place de l'accueil ordinaire.
    var lent: LendFacts? {
        switch current {
        case let .borrowed(c): return .friend(c, app: app)
        case let .computer(h):
            if let v = app.store.lends[h.id], let f = LendFacts.host(v, h, app: app) { return f }
            return app.lendBack == h.id ? .back(h, app: app) : nil
        default: return nil
        }
    }
    var shelf: TitleStore.Shelf? { Available.titles && lent == nil ? host.flatMap { app.titles.shelves[$0.id] } : nil }
    var off: Bool { host.map { app.store.status[$0.id]?.online == false } ?? false }
    /// Hors de chez soi : la connexion passera par le relais.
    var away: Bool { host.map { app.store.status[$0.id]?.away == true } ?? false }

    var tint: KN.Tint {
        switch current {
        case let .computer(h): h.crystal
        case .console, .nearbyConsole: .rubis
        default: .spectre
        }
    }

    var hero: HomeHero? {
        #if DEBUG
        // Vitrine : un bandeau et l'état qui va avec, que l'app ne montre qu'avec une vraie Station.
        if var h = current.map(hero), app.vitrineBanner != nil || app.vitrineState != nil {
            h.banner = app.vitrineBanner
            if let s = app.vitrineState { h = h.saying(s, dot: h.banner?.icon == .working ? .waiting : nil) }
            return h
        }
        #endif
        return current.map(hero)
    }

    private func hero(_ item: Item) -> HomeHero {
        switch item {
        case let .computer(h): return HomeHero(host: h, app: app, dark: dark)
        case let .borrowed(c): return HomeHero(borrowed: c, app: app, dark: dark)
        case let .console(c): return HomeHero(console: c, app: app, dark: dark)
        case let .nearby(n):
            var h = HomeHero(id: item.id, name: n.name, state: Ecran.link("home.nearby"), dot: .waiting,
                             detail: .line(Ecran.link("start.emptyHome.kybernowStationIsInstalledOn")), scene: BlockScene(id: item.id, alive: false, dark: dark))
            h.actions = [HomeAction(id: "add", title: Ecran.link("start.emptyHome.add", ["n": n.name]), kind: .primary) { app.add(link: n.candidate) }]
            return h
        case let .nearbyConsole(f):
            var h = HomeHero(id: item.id, name: f.name, system: f.model, state: Ecran.link("home.nearby"), dot: .waiting,
                             scene: BlockScene(id: item.id, stele: true, tint: .rubis, alive: false, dark: dark))
            h.actions = [HomeAction(id: "pair", title: PSText.pair, kind: .primary) { app.playstation.pairing = PairTarget(found: f) }]
            return h
        }
    }

    // MARK: Les autres, en bas de la tablette

    /// Une liste par lieu : chez soi, puis chaque organisation d'un compte.
    var lists: [String] {
        var out: [String] = []
        for h in app.store.ordered { let l = app.homeList(h); if !out.contains(l) { out.append(l) } }
        if out.contains(""), out.first != "" { out.removeAll { $0.isEmpty }; out.insert("", at: 0) }
        return out
    }
    var shownList: String { host.map(app.homeList) ?? "" }

    var tiles: [HomeTile] {
        let list = shownList
        return items.enumerated().filter { i, item in
            guard i != index else { return false }
            if case let .computer(h) = item { return app.homeList(h) == list }
            return list.isEmpty
        }.map { tile($0.element) }
    }

    private func tile(_ item: Item) -> HomeTile {
        let choose = { app.choose(item.id) }
        switch item {
        case let .computer(h):
            let s = app.store.status[h.id], state = LinkText.status(s?.online, away: s?.away == true)
            return HomeTile(id: h.id.uuidString, kind: .computer, name: h.name, state: app.store.stationChip(h) ? StationOfferText.chipped(state) : state,
                            dot: s?.online == nil ? .waiting : s?.online == true ? .on : .off, tint: h.crystal, alive: s?.online != false,
                            picture: app.store.imagery.thumbnail(h.id), menu: menu(item), choose: choose)
        case let .borrowed(c):
            let s = app.borrowed.states[c.id] ?? .checking
            return HomeTile(id: c.id.uuidString, kind: .borrowed, name: c.title, state: s.label ?? LinkText.status(nil),
                            dot: s.availability == .free || s.comesBack ? .on : s == .checking ? .waiting : .off, alive: s != .offline, menu: menu(item), choose: choose)
        case let .console(c):
            let s = app.playstation.status(c)
            return HomeTile(id: c.id.uuidString, kind: .console, name: c.name, state: s.text, dot: s.online == true ? .on : s.online == nil ? .waiting : .off,
                            tint: .rubis, alive: s.online != false, menu: menu(item), choose: choose)
        case let .nearby(n):
            return HomeTile(id: "near-\(n.id)", kind: .nearby, name: n.name, state: Ecran.link("home.nearby"), dot: .waiting) { app.add(link: n.candidate) }
        case let .nearbyConsole(f):
            return HomeTile(id: "near-\(f.hostID)", kind: .nearbyConsole, name: f.name, state: Ecran.link("home.nearby"), dot: .waiting, tint: .rubis) {
                app.playstation.pairing = PairTarget(found: f)
            }
        }
    }

    /// L'appui long : se connecter, regarder, régler, retirer.
    func menu(_ item: Item) -> [HomeAction] {
        let free = !app.inSession
        switch item {
        case let .computer(h):
            let on = app.store.status[h.id]?.online != false && free
            var out: [HomeAction] = []
            if !app.store.watchOnly(h) { out.append(HomeAction(id: "connect", title: Ecran.link("home.connect"), enabled: on) { app.connect(h) }) }
            if app.store.canWatch(h) || app.store.watchOnly(h) { out.append(HomeAction(id: "watch", title: Share.watchWord(.action), enabled: on) { app.watch(h) }) }
            if app.store.lendAvailability(of: h.id).isAvailable {
                out.append(HomeAction(id: "lend", title: lend("lendTheComputer"), enabled: free && app.store.status[h.id]?.online == true) { app.choose(h.id); app.lending = h })
            }
            out.append(HomeAction(id: "settings", title: LinkText.settingsTitle(h.name)) { app.openSettings(h) })
            // Un ordinateur d'un compte quitte l'accueil avec le compte.
            if h.account == nil { out.append(HomeAction(id: "remove", title: String(localized: "Retirer")) { app.removing = .computer(h) }) }
            return out
        case let .borrowed(c):
            let s = app.borrowed.states[c.id] ?? .checking
            return [HomeAction(id: "borrow", title: LendText.borrow, enabled: s.canBorrow && free) { app.borrow(c) },
                    HomeAction(id: "remove", title: LendText.removeComputer) { app.removing = .borrowed(c) }]
        case let .console(c):
            return [HomeAction(id: "settings", title: LinkText.settingsTitle(c.name)) { app.openConsoleSettings(c) },
                    HomeAction(id: "remove", title: String(localized: "Retirer")) { app.removing = .console(c) }]
        case .nearby, .nearbyConsole: return []
        }
    }
}

extension HomeHero {
    /// Une console PlayStation : son état, son jeu en cours, un seul geste pour jouer.
    @MainActor init(console c: PlayStationConsole, app: AppModel, dark: Bool) {
        let store = app.playstation, status = store.status(c), paired = store.paired.contains(c.id)
        self.init(id: c.id, name: c.name, system: c.model, state: status.text,
                  dot: status.online == true ? .on : status.online == nil ? .waiting : .off,
                  detail: store.live(c)?.runningApp.map(Detail.line) ?? .none,
                  scene: BlockScene(id: c.id, stele: true, tint: .rubis, alive: status.online != false, dark: dark))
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
        actions = [first, HomeAction(id: "settings", title: String(localized: "Réglages")) { app.openConsoleSettings(c) }]
        // Associée avec plusieurs comptes : celui de la partie.
        let accounts = paired ? store.pairedAccounts(c) : []
        if accounts.count > 1 {
            players = accounts.map { a in Player(id: a.id, name: store.name(a), chosen: a.id == store.chosenAccount(c)?.id) { store.choose(a, for: c) } }
        }
    }
}

extension AppModel {
    func choose(_ id: UUID) {
        selected = id
        homePage = .home
        lendBack = nil
    }
}
