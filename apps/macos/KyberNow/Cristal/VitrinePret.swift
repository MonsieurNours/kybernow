#if DEBUG
// Le prêt, posé pour la vitrine : l'hôte (Camille) et l'ami (Sam). Les valeurs
// sont celles des maquettes.

import KyberKit
import SwiftUI

@MainActor
enum VitrinePret {
    private static var fr: Bool { LanguageChoice.effective == "fr" }

    /// Dessinés ailleurs : le lanceur et l'écran couvert sont à la Station ; « Rejoindre
    /// avec un code » est la page des premiers pas ; l'accueil est comparé avec
    /// `link.accueil` ; un créneau annulé se dit d'un mot, dans l'avis de la barre.
    static func absent(_ id: String) -> Bool {
        id.hasPrefix("pret.") && (id.contains("lanceur") && id.hasPrefix("pret.ami") || [".arrivee", ".jeu", ".code", ".regarder", ".regarde", ".annule"].contains { id == "pret.ami.ordi" + $0 }
            || ["pret.hote.session.annule", "pret.hote.session.occupe", "pret.hote.app.libre", "pret.hote.app.hors"].contains(id))
    }

    /// Un moment ou une fin, chez l'ami ; nil : ce n'en est pas un.
    static func page(_ what: String, _ picture: CGImage?) -> StagePage? {
        let h = "Camille", computer = LendText.computerOf(h), none: () -> Void = {}, close = HomeAction(id: "close", title: lend("close"), run: none)
        switch what {
        case "demande": return .lend(.waiting(h, computer: computer, since: Date().addingTimeInterval(-0.4), cancel: none))
        case "creneau": return .lend(.preparing(computer: computer, cancel: none))
        case "refus": return .lend(.declined(h, computer: computer, close: close))
        case "muet": return .lend(.unanswered(h, computer: computer, again: none, close: close))
        case "fin": return .farewell(.init(title: lend("tookBackTheComputer", ["h": h]), text: lend("yourGamesAreClosedSee", ["a": "Sam"]), actions: [close]), picture)
        case "rendu": return .farewell(.init(title: LendFarewell.gaveBack, text: lend("yourGamesAreClosedSee", ["a": "Sam"]), actions: [close]), picture)
        case "coupure": return .farewell(.init(title: lend("theConnectionDropped"), text: lend("theComputerWillWaitFor", ["t": "%t"]), clock: .init(end: Date().addingTimeInterval(899.6), total: 900),
                                               actions: [HomeAction(id: "back", title: lend("comeBack"), kind: .primary, run: none), close]), picture)
        default: return nil
        }
    }

    /// L'accueil, posé, chez l'hôte puis chez l'ami ; faux : ce n'en est pas un.
    /// `….titres` : le même, avec ses jeux et ses apps (les maquettes du prêt n'en ont pas).
    static func home(_ full: String, _ app: AppModel, _ d: VitrineData) -> Bool {
        let rows = full.hasSuffix(".titres"), id = rows ? String(full.dropLast(7)) : full
        let store = app.store, main = d.id("main"), at = Date().addingTimeInterval(117.6)
        Available.searching = false
        if !rows { app.titles.forget() }
        func only(_ keys: [String]) { for h in store.hosts where !keys.map(d.id).contains(h.id) { store.forgetDemo(h.id) }
            #if !os(tvOS)
            app.demoLists = [:]
            #endif
        }

        #if !os(tvOS)
        if id.hasPrefix("pret.hote.app.") {
            only(["main"])
            let what = id.dropFirst("pret.hote.app.".count), day = Calendar.current.startOfDay(for: .now)
            func lent(_ state: LendHostState, notice: Date? = nil, connected: Bool = true) {
                let left = 0.66, until = day.addingTimeInterval(18 * 3600), total = max(60, until.timeIntervalSinceNow) / left
                store.setDemoLend(LendView(enabled: true, state: state, borrower: LendBorrower(name: "Sam", since: until.addingTimeInterval(-total), until: until, connected: connected),
                                           notice: notice.map { LendNotice(reason: .takenBack, at: $0) }), for: main)
            }
            func asks(slot: Bool) {
                store.setDemoLend(LendView(enabled: true, requests: [LendRequest(id: "sam", name: "Sam", app: "mac", viaRelay: true, since: Date().addingTimeInterval(slot ? -2.4 : -0.4), slot: slot)]), for: main)
            }
            switch what {
            case "code.creation", "code":
                app.lending = store.host(main)
                app.demoLendApps(d)
                if what == "code" { app.lendModel?.demoSet(LendView(code: LendCodeView(code: "724056", link: "kybernow://join?host=192.168.1.24&port=9443&code=724056", web: "", duration: 7200, steam: .friend))) }
            case "demande": asks(slot: false)
            case "creneau": asks(slot: true)
            case "arrivee": lent(.preparing)
            case "lanceur": lent(.lent)
            case "preavis": lent(.ending, notice: at)
            // Hors maquettes : le même, avec ses titres, ternis.
            case "titres": app.titles.set(.titles(d.gameTitles("main")), for: main); lent(.lent)
            case "fin": app.lendBack = main
            case "coupure": lent(.lent, connected: false); store.lendGone[main] = Date().addingTimeInterval(-0.4)
            case "hors": store.setDemoStatus(HostStatus(online: false, info: nil), for: main)
            default: break
            }
            return true
        }
        #endif
        guard id.hasPrefix("pret.ami.ordi.") else { return false }
        let what = String(id.dropFirst("pret.ami.ordi.".count)), h = "Camille", computer = LendText.computerOf(h)
        only(["main"])
        // Son propre ordinateur, « PC de Sam » ; et une image de celui de Camille,
        // que l'app n'a jamais : seulement pour comparer le reste sur le même fond.
        let c = app.borrowed.demoAdd(host: h, login: "sam"), joins = ["lien", "compte", "invitation"].contains(what)
        if var own = store.host(main) {
            own.name = d.lent("nom")
            store.update(own)
            if let i = d.image(d.lent("image")) { store.imagery.demoSet(i, for: own, source: .lastSession, thumbnail: d.image("v-" + d.lent("image"))) }
        }
        var other = Host(name: h, address: "192.0.2.24", consolePort: 9443, username: "sam"); other.id = c.id
        if let i = d.picture("main") { store.imagery.demoSet(i, for: other, source: .lastSession, thumbnail: nil) }
        app.selectedID = joins ? main : c.id
        func status(_ s: LendAvailability) { app.borrowed.demoState(.status(LendStatus(state: s, host: h, computer: "", slot: s == .free ? LendSlot(now: false, next: saturday) : nil)), for: c.id) }
        status(.free)
        switch what {
        case "libre": break
        case "occupe": status(.busy)
        case "ailleurs": status(.lent)
        case "verrou": status(.locked)
        case "off": status(.off)
        case "hors": app.borrowed.demoState(.offline, for: c.id)
        case "motdepasse", "motdepasse.faux":
            #if !os(tvOS)
            app.demoLendError = what.hasSuffix("faux") ? lend("usernameOrPasswordRefused") : nil
            #endif
            app.borrowPassword = c
        case "lien": app.journey.lent = LendInvite(json: #"{"host":"192.168.1.24","port":9443,"login":"sam","name":"Camille"}"#)
        case "compte": app.journey.lentAccount = true
        case "invitation": app.journey.demoInvite(d.name("main"))
        default: return false
        }
        return true
    }

    #if os(macOS)
    /// nil : l'accueil, posé.
    static func scene(_ id: String, _ app: AppModel, _ d: VitrineData) -> VitrineScene? {
        if id.hasPrefix("pret.ami.ordi."), let p = page(String(id.dropFirst("pret.ami.ordi.".count)), d.game("cap")) { return VitrineScenes.lendStage(p, d) }
        if home(id, app, d) { return nil }
        let at = Date().addingTimeInterval(117.6)
        if id.hasPrefix("pret.hote.session.") {
            let slot = id.hasSuffix("creneau")
            let q = LendRequest(id: "sam", name: "Sam", app: "mac", viaRelay: true, since: Date().addingTimeInterval(slot ? -2.4 : -0.4), slot: slot)
            return VitrineScene(view: AnyView(VitrineSession(picture: d.image("jeu.webp"), corner: AnyView(LendAskCard(request: q) { _ in }.padding(24)))))
        }
        if id == "pret.ami.ordi.preavis" {
            return VitrineScene(view: AnyView(VitrineSession(picture: d.game("cap"), corner: AnyView(LendLeaving(notice: LendNotice(reason: .takenBack, at: at), host: "Camille")))))
        }
        return nil
    }
    #endif

    private static var saturday: LendPeriod {
        let c = Calendar.current, day = c.nextDate(after: .now, matching: DateComponents(weekday: 7), matchingPolicy: .nextTime) ?? .now
        return LendPeriod(start: c.date(bySettingHour: 14, minute: 0, second: 0, of: day)!, end: c.date(bySettingHour: 18, minute: 0, second: 0, of: day)!)
    }
}

#if !os(tvOS)
extension AppModel {
    /// Les apps permises de la fenêtre « Prêter ».
    func demoLendApps(_ d: VitrineData) {
        let all = d.gameTitles("main")
        lendApps = [.init(id: "steam", name: "Steam", cover: nil, steam: true)] + ["cap", "quin", "col", "cita", "potager"].compactMap { k in all.first { $0.id == k }.map { .init(id: k, name: $0.name, cover: $0.cover) } }
    }
}
#endif
#endif
