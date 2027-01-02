#if DEBUG
// Les consoles PlayStation, posées pour la vitrine. Les valeurs sont celles
// des maquettes (docs/refonte-0.90/cristal/jeux.js).

import KyberKit
import SwiftUI

#if !os(tvOS)
@MainActor
enum VitrineConsoles {
    static func scene(_ id: String, _ app: AppModel, _ d: VitrineData) -> VitrineScene? {
        let fr = LanguageChoice.effective == "fr", what = String(id.dropFirst("console.".count)), store = app.playstation, sheets = app.consoles
        let five = (fr ? "PS5 du salon" : "Living room PS5", "PS5"), four = (fr ? "PS4 de la chambre" : "Bedroom PS4", "PS4")
        // L'association se montre sur la PS4, trouvée et pas encore associée.
        let pairs = ["reseau", "comptes", "sony", "main", "code", "refus", "muet", "crefus", "pret"].contains(what), old = what == "ps4" || pairs
        let ids = store.demoPose(names: [five, four], accounts: ["Camille_K", "Leo-du-salon"], game: fr ? "Nuit boréale" : "Northern Night",
                                 paired: what == "ps4" ? [true, true] : [true, false], standby: what == "veille" || what == "connexion.veille", gone: what == "hors", away: what == "relais" ? d.id("studio") : nil)
        for h in app.store.hosts where ![d.id("main"), d.id("studio")].contains(h.id) { app.store.forgetDemo(h.id) }
        app.demoLists = [:]
        app.titles.forget()
        app.demoScreen = "2560\u{A0}×\u{A0}1440"
        for (i, file) in ["jeu2.webp", nil].enumerated() {
            if let p = file.map({ d.image($0) }) ?? d.game("rue") { app.store.imagery.demoSet(p, for: Host.console(ids[i]), source: .lastSession, thumbnail: file.flatMap { d.image("v-" + $0) }) }
        }
        app.selectedID = ids[old ? 1 : 0]
        let c = store.console(app.selectedID!)!
        (sheets.pair, sheets.accounts, sheets.error, sheets.code) = (nil, nil, nil, "")
        func pair(_ p: ConsoleSheets.Pair, code: String = "", error: String? = nil) {
            sheets.start(PairTarget(console: c, live: store.live(c)))
            sheets.account = store.accounts.first
            sheets.go(p)
            (sheets.code, sheets.error) = (code, error)
        }
        func settings(_ s: ConsoleSection, scrolled: Int = 0) -> VitrineScene { app.consoleSection = s; return VitrineScene(view: AnyView(ConsoleSettingsPage(app: app, console: c, store: store, scrolled: scrolled))) }
        switch what {
        case "accueil", "ps4", "veille", "hors", "relais", "reseau": break
        case "comptes": pair(.which)
        case "sony": pair(.sony)
        case "main": pair(.byHand)
        case "code": pair(.code)
        case "refus": pair(.code, code: "4096 1872", error: gm("pairing.codeRefusedItChangesEvery"))
        case "muet": pair(.code, code: "4096 1873", error: gm("pairing.theConsoleIsntAnsweringKeep"))
        case "crefus": pair(.refused)
        case "pret": pair(.paired)
        case "liste": sheets.accounts = .list
        case "envoyer":
            sheets.handoff.demoPose(waiting: [(fr ? "Télé du salon" : "Living room TV", "tvos"), (fr ? "Portable" : "Laptop", "macos")])
            sheets.accounts = .send
        case "recevoir":
            sheets.handoff.demoPose(code: "482913")
            sheets.until = Date().addingTimeInterval(299.9)
            sheets.accounts = .receive
        case "image": return settings(.picture)
        case "touches": return settings(.controls)
        case "touches.2": return settings(.controls, scrolled: 1)
        case "touches.bas": return settings(.controls, scrolled: 2)
        case "manette": return settings(.pad)
        case "connexion", "connexion.veille": return VitrineScenes.consoleStage(asleep: what.hasSuffix("veille"), title: c.name, d)
        case "partie": return VitrineScene(view: AnyView(VitrineSession(picture: d.image("jeu2.webp"), tint: .rubis, foot: AnyView(SessionNotice(icon: .souris2, text: Ecran.session("playstation.clickThePictureToPlay"))))))
        default: return nil
        }
        return nil
    }
}
#endif

extension PlayStationStore {
    /// Deux consoles et deux comptes, en mémoire seulement. Rend leurs identifiants.
    func demoPose(names: [(String, String)], accounts people: [String], game: String, paired: [Bool], standby: Bool, gone: Bool, away: UUID?) -> [UUID] {
        let list = people.map { PSNAccount(name: $0) }
        let made = names.enumerated().map { i, n in PlayStationConsole(name: n.0, hostID: "VITRINE-\(i)", model: n.1, address: "192.0.2.\(110 + i)", target: n.1 == "PS5" ? "PS5_1" : "PS4_10") }
        var live: [String: PlayStation.Found] = [:]
        for (i, c) in made.enumerated() where i == 1 || !gone && away == nil {
            live[c.hostID] = PlayStation.Found(address: c.address, hostID: c.hostID, name: c.name, model: c.model, state: i == 0 && standby ? "standby" : "ready", target: c.target, runningApp: game)
        }
        demoSet(consoles: made, accounts: list, pairings: Dictionary(uniqueKeysWithValues: zip(made, paired).filter(\.1).enumerated().map { i, p in (p.0.id, i == 0 ? Set(list.map(\.id)) : Set(list.map(\.id))) }), found: live, away: away)
        return made.map(\.id)
    }
}
#endif
