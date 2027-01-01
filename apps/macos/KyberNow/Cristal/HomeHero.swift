// L'ordinateur choisi, dit pour l'accueil : son état, son nom, ce que l'on
// peut faire. Une seule description pour les siens, ceux que des amis prêtent
// et les consoles PlayStation ; la vue (HomeView.swift) ne connaît qu'elle.

import Foundation
import KyberKit

struct HomeAction: Identifiable {
    enum Kind { case primary, plain, bare }
    let id: String
    let title: String
    var icon: KN.Icon?
    var kind: Kind = .plain
    var enabled = true
    /// Raison d'un bouton éteint, au survol.
    var help: String?
    let run: () -> Void
}

/// Un bandeau sous les profils : mise à jour de la Station, compte.
struct HomeBanner: Equatable {
    enum Icon { case update, working, done, failed, account }
    var icon: Icon
    var title: String
    var text: String?
    var primary: Button?
    var secondary: Button?

    struct Button: Equatable {
        let id: String
        let title: String
        let run: () -> Void
        static func == (a: Button, b: Button) -> Bool { a.id == b.id && a.title == b.title }
    }
}

struct HomeHero {
    /// Ce qui se lit sous le nom.
    enum Detail: Equatable {
        case line(String)
        /// Un problème à régler, avec son bouton.
        case problem(String)
        /// Réveil demandé : par qui, puis ce que l'on attend.
        case asked(String, String)
        /// Toujours pas de réponse : la phrase, et quoi vérifier.
        case silent(String, [String])
        case none
    }

    let id: UUID
    let name: String
    var system: String?
    fileprivate(set) var state: String
    fileprivate(set) var dot: KNDot.State
    var detail: Detail = .none
    var fixProblem: (() -> Void)?
    var actions: [HomeAction] = []
    /// Profil réglable ici ; nil : pas de profils (réveil, ami, console).
    var profile: ProfileChoice?
    var banner: HomeBanner?
    /// Une console associée avec plusieurs comptes : celui de la partie.
    var players: [Player] = []
    let scene: BlockScene

    struct Player: Identifiable {
        let id: UUID
        let name: String
        let chosen: Bool
        let choose: () -> Void
    }

    struct ProfileChoice {
        /// nil : « Personnalisé ».
        let selection: Profile?
        let choose: (Profile) -> Void
        static func text(_ p: Profile?) -> String { Ecran.link("home.profiles.\(key(p)).text") }
        static func key(_ p: Profile?) -> String {
            switch p { case .jeu?: "game"; case .bureau?: "desktop"; case .max?: "max"; case .auto?: "auto"; case nil: "custom" }
        }
    }
}

extension HomeHero {
    /// Le même ordinateur, son état dit autrement.
    func saying(_ s: String, dot d: KNDot.State? = nil) -> HomeHero {
        var h = self
        h.state = s
        if let d { h.dot = d }
        return h
    }
}

@MainActor
extension HomeHero {
    // MARK: Les siens

    init(host: Host, app: AppModel, dark: Bool) {
        let store = app.store, status = store.status[host.id]
        let online = status?.online
        let lent = LentHome.view(of: host.id, in: store)
        let waking = online == false && store.waking.contains(host.id)
        let silent = online == false && store.unanswered.contains(host.id)
        let updating = store.stationTasks[host.id].map { if case .updating = $0 { return true } else { return false } } ?? false
        id = host.id
        name = host.name
        // Le système, puis d'où il vient quand un compte est connecté (« Compte », « Appairé »…).
        let words = [status?.info?.os ?? host.os, app.accounts.origins[host.id]].compactMap { $0 }
        system = words.isEmpty ? nil : words.joined(separator: " · ")
        scene = BlockScene(id: host.id, tint: host.crystal, alive: online != false, dark: dark, picture: store.imagery.cgImage(host.id))

        if let lent {
            state = LentHome.line(lent)
            dot = .on
        } else if updating {
            state = StationText.updating
            dot = .waiting
        } else if status?.problem != nil {
            state = LinkText.status(online, away: status?.away == true)
            dot = .warning
        } else if waking {
            state = Ecran.link("titles.wake.etat")
            dot = .waiting
        } else if silent {
            state = Ecran.link("titles.wake.rien")
            dot = .warning
        } else {
            state = switch online {
            case nil: Ecran.link("home.states.searching")
            case true?: Ecran.link(status?.away == true ? "home.states.away" : "home.states.online")
            case false?: Ecran.link("home.states.offline")
            }
            dot = online == nil ? .waiting : online == true ? .on : .off
        }

        if let problem = status?.problem {
            detail = .problem(LinkText.problem(problem))
            fixProblem = { app.fix(problem, of: host) }
        } else if waking {
            let by = store.wakeHelpers[host.id]
            // Rien n'est parti : la raison, à la place de « Demande envoyée… ».
            let unsent = store.wakeUnsent.contains(host.id) ? store.wakeNotes[host.id] : nil
            detail = unsent.map { .silent($0, []) } ?? .asked(by.map { Ecran.link("titles.wake.par", ["p": $0]) } ?? Ecran.link("titles.wake.moi"),
                                                             app.titles.planned.flatMap { $0.host == host.id ? Ecran.link("titles.prevu", ["t": $0.title.name, "n": host.name]) : nil } ?? Ecran.link("titles.wake.attente"))
        } else if silent {
            // Sans autre ordinateur pour l'envoyer, le cœur dit pourquoi et quoi vérifier.
            if let by = store.wakeHelpers[host.id] {
                detail = .silent(Ecran.link("titles.wake.rienT", ["p": by, "n": host.name]),
                                 [Ecran.link("titles.wake.verif.0"), Ecran.link("titles.wake.verif.1"), Ecran.link("titles.wake.verif.2", ["p": by])])
            } else {
                detail = .silent(store.wakeNotes[host.id] ?? Ecran.link("titles.wake.rien"),
                                 store.wakeNotes[host.id] == nil ? [Ecran.link("titles.wake.verif.0"), Ecran.link("titles.wake.verif.1")] : [])
            }
        } else if online == false, let p = app.titles.planned, p.host == host.id {
            detail = .line(Ecran.link("titles.prevu", ["t": p.title.name, "n": host.name]))
        } else if online == false, let line = HomeScreen.demoLine(host.id) {
            detail = .line(line)
        } else if online == false, let seen = host.lastSession {
            detail = .line(Ecran.system("linkMenu.lastSeen", ["quand": Moment.describe(seen)]))
        } else {
            detail = .line(HomeScreen.line(for: host, info: status?.info))
        }

        actions = Self.actions(host, app: app, online: online, waking: waking, silent: silent, lent: lent)
        if !waking, !silent {
            profile = ProfileChoice(selection: host.settings.profile) { app.apply($0, to: host) }
        }
        banner = Self.banner(host, app: app)
    }

    private static func actions(_ host: Host, app: AppModel, online: Bool?, waking: Bool, silent: Bool, lent: LendView?) -> [HomeAction] {
        let store = app.store
        let computer = HomeAction(id: "settings", title: Ecran.link("home.computer")) { app.openSettings(host) }
        if let lent {
            let now = lent.notice?.reason == .takenBack
            return [HomeAction(id: "takeback", title: now ? LendText.takeBackNow : Ecran.link("home.takeBack"), kind: .primary) {
                Task {
                    if let error = await store.takeBack(host, now: now) { app.show(error, warning: true) }
                }
            }, computer]
        }
        if let session = app.sessions.session(for: host.id) {
            return [HomeAction(id: "show", title: Ecran.link("home.showSession"), kind: .primary) { session.bringToFront() }, computer]
        }
        if waking {
            return [HomeAction(id: "stopwaking", title: Ecran.link("titles.wake.stop")) { store.stopWaking(host) }, computer]
        }
        if silent {
            return [HomeAction(id: "wake", title: Ecran.link("titles.wake.encore"), icon: .power, kind: .primary) { store.wake(host) },
                    HomeAction(id: "wakesettings", title: Ecran.link("titles.wake.regler")) { app.openSettings(host, section: .veille) }]
        }
        if online == false {
            if app.titles.planned?.host == host.id {
                return [HomeAction(id: "stopplanned", title: Ecran.link("titles.wake.stop")) { app.titles.planned = nil }, computer]
            }
            if store.canWake(host) {
                return [HomeAction(id: "wake", title: Ecran.link("titles.reveiller"), icon: .power, kind: .primary) { store.wake(host) }, computer]
            }
            // Pas de carte réseau connue : on regarde de nouveau s'il répond.
            let looks = store.looking.contains(host.id)
            return [HomeAction(id: "retry", title: Ecran.link(looks ? "home.states.searching" : "home.retry"), icon: .update, kind: .primary, enabled: !looks) { Task { await app.retry(host) } }, computer]
        }
        let watch = store.watchOnly(host)
        var all = [HomeAction(id: "connect", title: watch ? Share.watchWord(.action) : Ecran.link("home.connect"), kind: .primary,
                              enabled: !app.sessions.isFull, help: app.sessions.isFull ? LinkText.computersLimit : nil) { app.connect(host) }]
        all.append(computer)
        return all
    }

    private static func banner(_ host: Host, app: AppModel) -> HomeBanner? {
        func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.update.\(k)", v) }
        if let b = app.store.stationBanner(host) {
            let later = HomeBanner.Button(id: "later", title: Ecran.link("home.update.later")) { app.store.stationLater(host, version: b.version) }
            let go = HomeBanner.Button(id: "update", title: Ecran.link("home.update.action")) { app.store.updateStationFromBanner(host) }
            switch b {
            case let .update(v, _), let .setup(v, _), let .away(v, _):
                // Le titre dit la version ; la suite est celle du cœur, qui sait d'où elle s'installe.
                let rest = b.text.range(of: ". ").map { String(b.text[$0.upperBound...]).replacingOccurrences(of: "'", with: "’") } ?? ""
                return HomeBanner(icon: .update, title: t("kybernowStationIsAvailable", ["v": v]), text: rest, primary: b.canUpdate ? go : nil, secondary: later)
            case .updating: return HomeBanner(icon: .working, title: t("updatingTheStation"), text: t("willBeBackInAbout", ["n": host.name]))
            case let .done(text): return HomeBanner(icon: .done, title: text)
            case .failed:
                return HomeBanner(icon: .failed, title: t("theUpdateDidntGoThrough"), text: t("stillWorksWithThePrevious", ["n": host.name]),
                                  primary: .init(id: "again", title: Ecran.link("home.retry")) { app.store.updateStationFromBanner(host) },
                                  secondary: .init(id: "admin", title: t("openAdmin")) { app.openAdmin(host) })
            }
        }
        if app.welcome.showsPairedBanner(host, stationBanner: false) {
            return HomeBanner(icon: .account, title: Ecran.link("start.accountHint.findItAwayFromHomeAnd"),
                              primary: .init(id: "account", title: app.accounts.signInTitle) { app.journey.signIn() },
                              secondary: .init(id: "notnow", title: Ecran.link("start.common.later")) { app.welcome.dismissPairedBanner() })
        }
        return nil
    }

    // MARK: Ceux des amis

    init(borrowed c: BorrowedComputer, app: AppModel, dark: Bool) {
        let s = app.borrowed.states[c.id] ?? .checking
        id = c.id
        name = c.title
        system = c.computer.isEmpty ? nil : c.computer
        state = s.label ?? LinkText.status(nil)
        let free = s.availability == .free || s.comesBack
        dot = s == .offline ? .off : s == .checking ? .waiting : free ? .on : .warning
        scene = BlockScene(id: c.id, alive: s != .offline, dark: dark, picture: app.store.imagery.cgImage(c.id))
        if case let .refused(text) = s {
            detail = .problem(text)
            fixProblem = { app.borrowPassword = c }
        } else if case let .status(st) = s, let slot = st.slot.flatMap(LendText.slot) {
            detail = .line(slot)
        }
        let remove = HomeAction(id: "remove", title: LendText.removeComputer) {
            #if os(iOS) || os(tvOS)
            app.removing = .borrowed(c)
            #else
            app.removeBorrowed(c)
            #endif
        }
        if let session = app.sessions.all.first(where: { $0.borrowSource?.computer == c.id }) {
            actions = [HomeAction(id: "show", title: Ecran.link("home.showSession"), kind: .primary) { session.bringToFront() }, remove]
        } else if s == .offline || s == .checking && c.invite.fingerprint != nil && app.borrowed.password(for: c) != nil {
            actions = [HomeAction(id: "retry", title: Ecran.link("home.retry"), icon: .update, kind: .primary) { Task { await app.borrowed.refresh(c) } }, remove]
        } else {
            var refused = false
            if case .refused = s { refused = true }
            let title = s.comesBack ? LendText.comeBack : s.availability == .busy ? LendText.ask(c.hostName) : LendText.borrow
            actions = [HomeAction(id: "borrow", title: title, kind: .primary, enabled: (s.canBorrow || s == .checking || refused) && !app.sessions.isFull,
                                  help: app.sessions.isFull ? LinkText.computersLimit : nil) { app.borrow(c) }, remove]
        }
    }
}

extension AppModel {
    /// Le mot de passe a changé, ou la Station a été réinstallée : l'écran qui le règle.
    func fix(_ problem: HostProblem, of host: Host) {
        homePage = problem == .passwordRefused ? .password(host.id) : .reinstalled(host.id)
    }
}

extension BorrowedState {
    /// « Emprunter » répond, dans le menu d'une carte comme sur la page : libre ou occupé, mais aussi quand
    /// il ouvre d'abord une fenêtre, l'empreinte jamais comparée ou le mot de passe refusé.
    func answersBorrow(_ c: BorrowedComputer) -> Bool {
        if case .refused = self { return true }
        return canBorrow || self == .checking && c.invite.fingerprint == nil
    }
}
