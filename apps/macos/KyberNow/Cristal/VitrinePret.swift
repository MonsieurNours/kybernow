#if DEBUG
// Le prêt, posé pour la vitrine : l'hôte (Camille) et l'ami (Sam). Les valeurs
// sont celles des maquettes.

import KyberKit
import SwiftUI

@MainActor
enum VitrinePret {
    private static var fr: Bool { LanguageChoice.effective == "fr" }

    /// nil : l'accueil, posé.
    static func scene(_ id: String, _ app: AppModel, _ d: VitrineData) -> VitrineScene? {
        let store = app.store, main = d.id("main"), at = Date().addingTimeInterval(118.4)
        Available.searching = false
        app.titles.forget()
        func only(_ keys: [String]) { for h in store.hosts where !keys.map(d.id).contains(h.id) { store.forgetDemo(h.id) }; app.demoLists = [:] }

        if id.hasPrefix("pret.hote.app.") {
            only(["main"])
            let what = id.dropFirst("pret.hote.app.".count), day = Calendar.current.startOfDay(for: .now)
            func lent(_ state: LendHostState, notice: Date? = nil, connected: Bool = true) {
                let left = 0.66, until = day.addingTimeInterval(18 * 3600), total = max(60, until.timeIntervalSinceNow) / left
                store.setDemoLend(LendView(enabled: true, state: state, borrower: LendBorrower(name: "Sam", since: until.addingTimeInterval(-total), until: until, connected: connected),
                                           notice: notice.map { LendNotice(reason: .takenBack, at: $0) }), for: main)
            }
            func asks(slot: Bool) {
                store.setDemoLend(LendView(enabled: true, requests: [LendRequest(id: "sam", name: "Sam", app: "macos", viaRelay: true, since: Date().addingTimeInterval(slot ? -1.6 : -0.4), slot: slot)]), for: main)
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
            case "fin": app.lendBack = (main, nil)
            case "coupure": lent(.lent, connected: false); store.lendGone[main] = Date().addingTimeInterval(-0.4)
            case "hors": store.setDemoStatus(HostStatus(online: false, info: nil), for: main)
            default: break
            }
            return nil
        }
        guard id.hasPrefix("pret.ami.ordi.") else { return nil }
        let what = String(id.dropFirst("pret.ami.ordi.".count)), h = "Camille", computer = LendText.computerOf(h)
        only([])
        let c = app.borrowed.demoAdd(host: h, login: "sam")
        app.selectedID = c.id
        func status(_ s: LendAvailability) { app.borrowed.demoState(.status(LendStatus(state: s, host: h, computer: "", slot: s == .free ? LendSlot(now: false, next: saturday) : nil)), for: c.id) }
        status(.free)
        let none: () -> Void = {}, close = HomeAction(id: "close", title: lend("close"), run: none)
        func stage(_ f: LendFacts) -> VitrineScene { VitrineScenes.lendStage(.lend(f), d) }
        func bye(_ f: LendFarewell) -> VitrineScene { VitrineScenes.lendStage(.farewell(f, d.game("cap")), d) }
        switch what {
        case "libre": break
        case "occupe": status(.busy)
        case "ailleurs": status(.lent)
        case "verrou": status(.locked)
        case "off": status(.off)
        case "hors": app.borrowed.demoState(.offline, for: c.id)
        case "motdepasse", "motdepasse.faux":
            app.demoLendError = what.hasSuffix("faux") ? lend("usernameOrPasswordRefused") : nil
            app.borrowPassword = c
        case "lien": app.journey.lent = LendInvite(json: #"{"host":"192.168.1.24","port":9443,"login":"sam","name":"Camille"}"#)
        case "compte": app.journey.lentAccount = true
        case "invitation": app.journey.demoInvite(d.name("main"))
        case "demande": return stage(.waiting(h, computer: computer, since: Date().addingTimeInterval(-0.4), cancel: none))
        case "creneau": return stage(.preparing(computer: computer, cancel: none))
        case "refus": return stage(.declined(h, computer: computer, close: close))
        case "muet": return stage(.unanswered(h, computer: computer, again: none, close: close))
        case "fin": return bye(.init(title: lend("tookBackTheComputer", ["h": h]), text: lend("yourGamesAreClosedSee", ["a": "Sam"]), actions: [close]))
        case "rendu": return bye(.init(title: LendFarewell.gaveBack, text: lend("yourGamesAreClosedSee", ["a": "Sam"]), actions: [close]))
        case "coupure": return bye(.init(title: lend("theConnectionDropped"), text: lend("theComputerWillWaitFor", ["t": "%t"]), clock: .init(end: Date().addingTimeInterval(899.6), total: 900),
                                         actions: [HomeAction(id: "back", title: lend("comeBack"), kind: .primary, run: none), close]))
        default: return nil
        }
        return nil
    }

    private static var saturday: LendPeriod {
        let c = Calendar.current, day = c.nextDate(after: .now, matching: DateComponents(weekday: 7), matchingPolicy: .nextTime) ?? .now
        return LendPeriod(start: c.date(bySettingHour: 14, minute: 0, second: 0, of: day)!, end: c.date(bySettingHour: 18, minute: 0, second: 0, of: day)!)
    }
}
#endif
