#if DEBUG
// Le panneau de l'icône, posé pour la vitrine. Le menu du système et la
// notification ne se photographient pas : le banc en compare les textes.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.system("linkMenu." + key, values) }

@MainActor
enum VitrineHorloge {
    private static var fr: Bool { LanguageChoice.effective == "fr" }

    /// Les trois ordinateurs de la maquette, dans cet état.
    private static func pose(_ state: String, _ app: AppModel, _ d: VitrineData) -> ClockFacts {
        let store = app.store, keep = ["main", "studio", "attic"].map(d.id)
        for h in store.hosts where !keep.contains(h.id) { store.forgetDemo(h.id) }
        app.demoLists = [:]
        MenuContent.demo = nil
        ClockDesk.dismissed = nil
        UpdateChannels.shared.available = state == "maj" ? "0.91" : nil
        // Les données communes disent « Seen yesterday » : la phrase de l'accueil, pas celle du panneau.
        let time = HomeScreen.demoLines[d.id("attic")]?.split(separator: " ").drop { !$0.contains(where: \.isNumber) }.joined(separator: " ") ?? ""
        HomeScreen.demoLines[d.id("attic")] = t("lastSeen", ["quand": fr ? "hier à \(time)" : "yesterday at \(time)"])
        if state == "arret" {
            for h in store.hosts where h.id != d.id("attic") {
                store.setDemoStatus(HostStatus(online: false, info: nil), for: h.id)
                HomeScreen.demoLines[h.id] = t("lastSeenAgo", ["duree": "5 min"])
            }
        }
        if state == "pret" {
            let until = Calendar.current.startOfDay(for: .now).addingTimeInterval(18 * 3600)
            store.setDemoLend(LendView(enabled: true, state: .lent, borrower: LendBorrower(name: "Sam", since: until.addingTimeInterval(-7200), until: until, connected: true)), for: d.id("main"))
        }
        var f = ClockDesk.facts(app, page: .root)
        let live = state == "session" || state == "rec", ms = fr ? "8,6 ms · 120 i/s · 55 Mbit/s" : "8.6 ms · 120 fps · 55 Mbit/s"
        if live {
            let title = t("inSessionOn", ["n": d.name("main")])
            f.session = ClockSession(id: d.id("main"), title: title, metrics: ms, picture: d.image("jeu.webp"), recording: state == "rec" ? "02:14" : nil, leave: t("disconnect"))
            (f.title, f.text) = (title, ms)
            f.computers = f.computers.filter { $0.id != d.id("main") }.map(quiet)
            f.recents = []
            f.groups[0].insert(ClockRow(id: "cmd", icon: .clavier, title: t("sessionControls"), trailing: .suite, page: .session(d.id("main"))), at: 0)
            MenuContent.demo = [MenuEntry(title: title, enabled: false), MenuEntry(title: ms, enabled: false), MenuEntry(title: t("disconnect")), MenuEntry(title: t("sessionControls"), children: []), .line]
        }
        // « Continuer la session ici ? » : dessiné, pas encore dans l'app.
        if state == "att" {
            let camille = "Camille", phone = fr ? "iPhone de Camille" : "Camille’s iPhone"
            (f.title, f.text) = (Ecran.system("status.aRequestIsWaitingFor"), t("requestFrom", ["personne": camille]))
            f.card = ClockCard(title: t("continueTheSessionHere"), text: t("isOnThePictureWill", ["n": d.name("main"), "appareil": phone]),
                               buttons: [ClockButton(title: t("acceptOnce"), primary: true, action: nil), ClockButton(title: t("alwaysAccept"), action: nil), ClockButton(title: Ecran.system("request.decline"), action: nil)], three: true)
            f.computers = f.computers.map(quiet)
            f.recents = []
            MenuContent.demo = [MenuEntry(title: t("continueTheSessionHere"), children: []), .line]
        }
        return f
    }

    private static func quiet(_ c: ClockComputer) -> ClockComputer {
        ClockComputer(id: c.id, name: c.name, picture: c.picture, tint: c.tint, dot: c.dot, state: c.state, off: c.off, button: c.button.map { ClockButton(title: $0.title, action: $0.action) })
    }

    static func scene(_ id: String, _ app: AppModel, _ d: VitrineData) -> VitrineScene? {
        guard id.hasPrefix("barre.mac.link.") || id == "barre.mac.avis.ferme" else { return nil }
        let f = pose(String(id.split(separator: ".").last ?? ""), app, d)
        return VitrineScene(view: AnyView(ClockPanel(facts: f, page: .root, act: { _ in }, play: { _ in }, go: { _ in }).knTheme(.spectre).background { ClockGround() }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)))
    }

    /// Le premier lancement (`linkinstall.mac.*`).
    static func firstRun(_ id: String, _ app: AppModel, _ d: VitrineData) -> VitrineScene? {
        let page: FirstRun.Page
        var posed = FirstRunView.Posed()
        switch String(id.dropFirst("linkinstall.mac.".count)) {
        case "copier": page = .copy
        // La question de macOS s'affiche par-dessus : le banc compare la page.
        case "reseau", "reseau.demande": page = .network
        case "reseau.detail": (page, posed.detail) = (.network, true)
        case "refus": page = .refused
        case "compte": page = .account
        case "ordis": (page, posed.rows) = (.computers, [("main", "Windows 11 Pro"), ("studio", "macOS 26")].map { k, os in .init(id: k, name: d.name(k), system: os) {} })
        case "rien": (page, posed.none) = (.computers, true)
        default: return nil
        }
        app.firstRun.pose(page)
        var v = FirstRunView(app: app, run: app.firstRun, found: app.found, accounts: app.accounts, discovery: app.discovery)
        v.posed = posed
        return VitrineScene(view: AnyView(v))
    }

    /// Les entrées du menu, ou les mots de la notification.
    static func words(_ id: String, _ app: AppModel, to path: String) {
        let said: [String]
        if id.hasPrefix("barre.mac.link.menu.") {
            said = MenuContent.entries(app).filter { !$0.separator }.flatMap { [$0.title] + ($0.key.isEmpty ? [] : ["⌘\($0.key.uppercased())"]) }
        } else if id == "barre.mac.avis.ferme" {
            said = [fr ? "maintenant" : "now"] + Notifier.stillHereWords
        } else { return }
        let json: [String: Any] = ["taille": [0, 0], "elements": said.map { ["texte": $0, "r": [0, 0, 0, 0]] as [String: Any] }]
        try? JSONSerialization.data(withJSONObject: json).write(to: URL(fileURLWithPath: path).deletingPathExtension().appendingPathExtension("json"))
    }
}
#endif
