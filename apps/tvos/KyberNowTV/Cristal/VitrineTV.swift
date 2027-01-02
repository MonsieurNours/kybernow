#if DEBUG
// La vitrine de l'Apple TV (tests/maquettes/vitrine/CONTRAT.md) :
// KYBERNOW_VITRINE. L'app affiche un écran des maquettes avec leurs données, ne
// bouge plus, et le banc photographie le simulateur. Absente des versions
// livrées : tout le fichier est sous DEBUG.
//
//   KYBERNOW_VITRINE=tv.accueil …              un écran
//   KYBERNOW_VITRINE_SUITE=/tmp/suite.json …   plusieurs, l'un après l'autre
//
// L'app remplit son vrai modèle, puis montre ses vraies vues. Ni réseau, ni
// trousseau, ni préférences : rien n'est lu ni gardé.

import KyberKit
import SwiftUI

@MainActor
enum TVVitrine {
    struct Shot: Decodable, Equatable {
        let ecran: String
        var instant: Double?
        var pret: String?
    }

    nonisolated private static let env = ProcessInfo.processInfo.environment
    /// La vitrine est demandée : l'app part sur son modèle de démonstration, vide.
    nonisolated static let on = env["KYBERNOW_VITRINE"] != nil || env["KYBERNOW_VITRINE_SUITE"] != nil
    private static var data: VitrineData!

    static func run(_ app: AppModel) {
        guard let d = VitrineData(env["KYBERNOW_VITRINE_DONNEES"], images: env["KYBERNOW_VITRINE_IMAGES"], lang: LanguageChoice.effective) else {
            fputs("vitrine : données illisibles (KYBERNOW_VITRINE_DONNEES)\n", stderr)
            exit(2)
        }
        data = d
        Available.everything = true
        app.stage.still = true
        UIView.setAnimationsEnabled(false)
        Task {
            if let id = env["KYBERNOW_VITRINE"] {
                if await !show(Shot(ecran: id, instant: env["KYBERNOW_VITRINE_INSTANT"].flatMap(Double.init), pret: env["KYBERNOW_VITRINE_PRET"]), app) { exit(3) }
                return
            }
            guard let path = env["KYBERNOW_VITRINE_SUITE"] else { return }
            var done: Shot?
            while true {
                if let raw = try? Data(contentsOf: URL(fileURLWithPath: path)), let shot = try? JSONDecoder().decode(Shot.self, from: raw), shot != done {
                    done = shot
                    if await !show(shot, app), let p = shot.pret { FileManager.default.createFile(atPath: p + ".inconnu", contents: nil) }
                }
                try? await Task.sleep(for: .milliseconds(40))
            }
        }
    }

    private static func show(_ s: Shot, _ app: AppModel) async -> Bool {
        let open = app.allTitles != nil || app.friendSheet != nil || app.store.stationConfirm != nil
        app.store.stationConfirm = nil
        app.allTitles = nil
        (app.vitrine, app.vitrineInstant, app.vitrineBanner, app.vitrineState, app.vitrineFocus) = (nil, nil, nil, nil, nil)
        (TVVitrineState.source, TVVitrineState.query, TVVitrineState.list, TVVitrineState.focus) = ("", "", 0, nil)
        app.vitrineWindowFocus = nil
        (app.vitrineSession, app.vitrineSettings, app.vitrineCover) = (nil, nil, nil)
        app.vitrineHeader = ["join", "ecran"]
        app.homePage = .home
        if app.welcome.showing { app.welcome.finish() }
        (app.screen, app.accountsManaging) = (.home, nil)
        app.closeFriendSheet()
        app.near.demo = true
        app.near.center.show()
        UserDefaults.standard.set(NearPlace.right.rawValue, forKey: "near.place")
        app.borrowed.computers.forEach(app.borrowed.remove)
        app.journey.close()
        app.hideNotice()
        if open { try? await Task.sleep(for: .milliseconds(700)) }
        app.stage.driver.block.pose(beam: 0, opening: 0)
        FoundComputers.demo = []
        data.fill(app)
        guard let wait = pose(s.ecran, app, data) else { return false }
        app.vitrineInstant = s.instant ?? 100_000
        app.objectWillChange.send()
        try? await Task.sleep(for: .milliseconds(Double(env["KYBERNOW_VITRINE_ATTENTE"] ?? "") ?? Double(wait)))
        if let p = s.pret { FileManager.default.createFile(atPath: p, contents: nil) }
        return true
    }

    // MARK: Un écran

    /// Met le modèle dans l'état de l'écran, et rend le temps de le poser ; nil : pas encore dans la vitrine.
    private static func pose(_ id: String, _ app: AppModel, _ d: VitrineData) -> Int? {
        func pick(_ key: String) { app.selected = d.id(key) }
        app.stage.poseHome()
        if let scene = TVVitrineSession.scene(id, d) {
            app.vitrineSession = (id, scene)
            return 700
        }
        if let scene = TVVitrineSettings.scene(id, d) {
            app.vitrineSettings = (id, scene)
            return 900
        }
        if let view = TVVitrinePads.scene(id, d) {
            app.vitrineCover = (id, view)
            return 900
        }
        func cover(_ key: String) { app.vitrineFocus = "ti-\(key)" }
        func session(_ page: StagePage, titles: Bool = false, beam: Double = 0) -> Int {
            app.vitrine = AppModel.VitrinePage(page: page, titles: titles, journey: !id.hasPrefix("tv."))
            app.stage.sessionBegins()
            if beam > 0 { app.stage.driver.block.pose(beam: beam, opening: 0) }
            return 600
        }
        pick("main")
        // Les quatre ordinateurs de la planche, dans son ordre ; aucune console d'un essai passé.
        let keys = ["main", "studio", "attic", "montage"]
        app.store.hosts.filter { h in !keys.contains { d.id($0) == h.id } }.forEach { app.store.remove($0) }
        app.playstation.demoSet(consoles: [], accounts: [], pairings: [:], found: [:], away: nil)
        let french = LanguageChoice.effective == "fr"
        app.vitrineTile = HomeTile(id: "ps5", kind: .console, name: french ? "PS5 du salon" : "Living-room PS5", state: french ? "En veille" : "In rest mode", dot: .waiting, tint: .rubis, picture: d.image("v-jeu2.webp")) {}
        let name = d.name("main"), home = SessionProblem.backHome(true) {}
        if id.hasPrefix("bienvenue.") {
            app.vitrineHeader = ["compte"]
        }
        if ["ajouter.tele.a5.cherche", "ajouter.tele.a5.rien", "compte.tele.r1.muet", "compte.tele.r1.verif"].contains(id) { TVVitrineState.focus = "" }
        // Les parcours communs : mêmes états, mêmes valeurs que sur Mac.
        if id.hasPrefix("ajouter.tele.") || id.hasPrefix("compte.tele."), journeys.contains(where: { id.hasPrefix($0) }),
           VitrineParcours.pose(id.replacingOccurrences(of: ".tele.", with: ".ordi."), app, d) { return 900 }
        if id.hasPrefix("pret.ami.tele.") {
            let mac = id.replacingOccurrences(of: ".tele.", with: ".ordi."), what = String(id.dropFirst("pret.ami.tele.".count))
            app.vitrineTile = nil
            guard !VitrinePret.absent(mac), what != "preavis" else { return nil }
            if let p = VitrinePret.page(what, d.game("cap")) {
                // Le bloc garde l'ordinateur et l'image de Camille.
                _ = VitrinePret.home("pret.ami.ordi.libre", app, d)
                let wait = session(p)
                app.vitrine?.picture = d.picture("main")
                return wait
            }
            return VitrinePret.home(mac, app, d) ? 1200 : nil
        }
        if ["bienvenue.tele.b1", "bienvenue.tele.b2", "bienvenue.tele.b3"].contains(id) {
            app.accounts.setDemo(name: "", email: "")
            app.welcome.show(page: id.hasSuffix("b1") ? .intro : id.hasSuffix("b3") ? .computer : .account)
            return 1200
        }
        if id == "console.tele" || id == "console.telerecevoir" {
            let ids = app.playstation.demoPose(names: [(french ? "PS5 du salon" : "Living room PS5", "PS5"), (french ? "PS4 de la chambre" : "Bedroom PS4", "PS4")], accounts: ["Camille_K", "Leo-du-salon"],
                                               game: french ? "Nuit boréale" : "Northern Night", paired: [true, true], standby: false, gone: false, away: nil)
            if let p = d.image("jeu2.webp") { app.store.imagery.demoSet(p, for: Host.console(ids[0]), source: .lastSession, thumbnail: d.image("v-jeu2.webp")) }
            app.vitrineTile = nil
            app.selected = ids[0]
            if id.hasSuffix("recevoir") {
                app.consoles.handoff.demoPose(code: "482913")
                app.consoles.until = Date().addingTimeInterval(299.9)
                app.consoles.accounts = .receive
            }
            return 1200
        }
        if id.hasPrefix("session.tele.console.") || id == "console.telepartie" {
            let ids = app.playstation.demoPose(names: [(french ? "PS5 du salon" : "Living room PS5", "PS5")], accounts: ["Camille_K"], game: "", paired: [true], standby: false, gone: false, away: nil)
            guard let c = app.playstation.console(ids[0]), let scene = TVVitrineSession.console(String(id.split(separator: ".").last ?? ""), c, app.playstation, d.image("jeu2.webp")) else { return nil }
            app.vitrineSession = (id, scene)
            return 900
        }
        if id == "compte.tele.g1" {
            app.accounts.setDemo(name: "Camille", email: french ? "camille@exemple.org" : "camille@example.org")
            app.showAccounts(from: .home, managing: app.accounts.accounts.first?.key)
            return 900
        }
        if id.hasPrefix("compte.tele.k"), id != "compte.tele.k3" {
            app.journey.signIn("")
            app.journey.tvCode?.demo(denied: id == "compte.tele.k2")
            return 900
        }
        switch id {
        case "tv.accueil", "tv.accueil.connexion", "bienvenue.tele.h": break
        case "tv.accueil.titres": cover("valrouge")
        case "tv.accueil.titre3": cover("quin")
        case "tv.accueil.fin": app.vitrineFocus = "tout"
        case "tv.accueil.autres": app.vitrineFocus = "pc-\(d.id("attic").uuidString)"
        case "tv.accueil.haut": app.vitrineFocus = "add"
        case "tv.accueil.profil": d.profile(.bureau, app); app.vitrineFocus = "p-\(Profile.bureau.rawValue)"
        case "tv.accueil.mac": pick("studio")
        case "tv.vide": app.titles.set(.titles([]), for: d.id("main"))
        case "tv.lecture": app.titles.set(.reading, for: d.id("main"))
        case "tv.travail": pick("montage")
        case "tv.eteint": pick("attic")
        case "tv.eteint.demande":
            pick("attic")
            app.store.setDemoWake(d.id("attic"), waking: true, unanswered: false, by: d.name("studio"))
        case "tv.eteint.reussi":
            pick("attic")
            app.store.setDemoStatus(HostStatus(online: true, info: nil), for: d.id("attic"))
            app.show(Ecran.link("titles.wake.done", ["n": d.name("attic")]))
        case "tv.muet.rien":
            pick("attic")
            app.store.setDemoWake(d.id("attic"), waking: false, unanswered: true, by: d.name("studio"))
        case "tv.favori":
            if let t = app.titles.ordered(d.id("main")).first(where: { $0.id == "col" }) { app.titles.toggleFavorite(t, of: d.id("main")) }
            cover("col")
            app.show(Ecran.link("titles.mis", ["t": "Col de Minuit"]), icon: .etoile)
        case "tv.tout", "tv.tout.bas", "tv.tout.source", "tv.tout.recherche", "tv.tout.rien":
            switch id {
            case "tv.tout.bas": app.vitrineWindowFocus = "ti-veilleuse"; TVVitrineState.list = 65
            case "tv.tout.source": TVVitrineState.source = "steam"; app.vitrineWindowFocus = "src-steam"
            case "tv.tout.recherche": TVVitrineState.query = "col"; app.vitrineWindowFocus = "q"
            case "tv.tout.rien": TVVitrineState.query = "zzz"; app.vitrineWindowFocus = "q"
            default: break
            }
            app.vitrineFocus = "tout"
            app.allTitles = d.id("main")
            return 1200
        case "tv.connexion": return session(.steps(steps(name, .connecting)), titles: true, beam: 1 / 3)
        case "tv.connexion.titre":
            var s = steps("Cap Mistral", .connecting)
            s.detail = Ecran.link("titles.sur", ["n": name])
            let wait = session(.steps(s), titles: true, beam: 1 / 3)
            app.vitrine?.picture = d.game("cap")
            return wait
        case "bienvenue.tele.v0", "bienvenue.tele.v1":
            app.store.setDemo([])
            app.vitrineTile = nil
            app.accounts.setDemo(name: "", email: "")
            if id.hasSuffix("v1") {
                let near = LanguageChoice.effective == "fr" ? "PC du salon" : "Living room PC"
                FoundComputers.demo = [.init(id: "salon", name: near, candidate: Candidate(name: near, address: "192.0.2.40", port: 9443, expected: nil), fingerprint: nil)]
            }
        case "bienvenue.tele.m1": app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "aboutAMinute", go: "home.update.action")
        case "bienvenue.tele.m2":
            app.vitrineBanner = banner(.working, "updatingTheStation", [:], "willBeBackInAbout", ["n": name])
            app.vitrineState = Ecran.link("start.update.updatingTheStation")
        case "bienvenue.tele.m4":
            app.vitrineBanner = banner(.failed, "theUpdateDidntGoThrough", [:], "stillWorksWithThePrevious", ["n": name], go: "home.retry")
            app.vitrineBanner?.secondary = .init(id: "admin", title: Ecran.link("start.update.openAdmin")) {}
        case "bienvenue.tele.m5": app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "itInstallsOnTheComputer")
        case "bienvenue.tele.m6":
            app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "itCantBeInstalledWhile")
            app.vitrineState = Ecran.link("home.states.away")
        case "bienvenue.tele.s1", "bienvenue.tele.s2":
            app.accounts.setDemo(name: "", email: "")
            let card = id.hasSuffix("s1")
            app.vitrineBanner = HomeBanner(icon: .account, title: Ecran.link(card ? "start.accountHint.findYourComputersEverywhere" : "start.accountHint.findItAwayFromHome"),
                                           text: card ? Ecran.link("start.accountHint.onAllYourDevicesEven") : nil,
                                           primary: .init(id: "account", title: app.accounts.signInTitle) {}, secondary: .init(id: "notnow", title: Ecran.link("start.common.later")) {})
        case "demarrage.appletv.normal.fixe", "demarrage.appletv.normal.0", "demarrage.appletv.premier.fixe", "demarrage.appletv.premier.0", "demarrage.appletv.titre.fixe", "demarrage.appletv.titre.0": app.stage.pose(start: false)
        case "demarrage.appletv.normal.640": break
        case "tv.ecran", "tv.ecran.gauche":
            if id.hasSuffix("gauche") { UserDefaults.standard.set(NearPlace.left.rawValue, forKey: "near.place") }
            TVVitrineState.focus = id.hasSuffix("gauche") ? "ep-left" : nil
            // La planche n'a que deux ordinateurs à proposer.
            app.store.setDemoStatus(HostStatus(online: false), for: d.id("montage"))
            app.near.offering = true
            return 1500
        case "tv.demande.ecran":
            app.near.center.show(request: NearRequest(id: "1", what: .screen, place: .right, from: NearWho(id: "1", name: french ? "le portable de Camille" : "Camille’s laptop"), computerID: d.id("main").uuidString, computer: name, until: Date().addingTimeInterval(61)))
            return 1800
        case "tv.ecran.actif":
            let image = d.picture("montage")
            app.vitrineCover = (id, AnyView(ZStack {
                if let image { Image(decorative: image, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: 1920, height: 1080).clipped() }
                TVAsDisplay(name: name, place: .right, shown: true) {}
            }))
        case "tv.ecran.fini": app.show(Ecran.link("titles.useAsDisplay.fin", ["n": name]), icon: .ecranplus)
        case "demarrage.appletv.titre.1200":
            let wait = session(.steps(steps(LanguageChoice.effective == "fr" ? "Cap Mistral" : "Cape Mistral", .firstImages)), beam: 1)
            app.stage.pose(start: true)
            app.vitrine?.journey = false
            return wait
        case "ajouter.tele.x1": return session(.problem(.silent(name, again: {}, home: home)))
        case "ajouter.tele.x2": return session(.problem(.asleep(name, wake: {}, home: home)))
        case "ajouter.tele.x3": return session(.problem(.noPicture(name, again: {}, home: home)))
        case "ajouter.tele.x4": return session(.problem(.revoked(name, ask: {}, home: home)))
        case "ajouter.tele.x5": return session(.problem(.remoteOff(name, home: home)))
        case "ajouter.tele.x6": return session(.problem(.away(name, signIn: {}, home: home)))
        case "ajouter.tele.x7": return session(.problem(.offline(name, again: {}, home: home)))
        case "ajouter.tele.c1": return session(.steps(steps(name, .connecting)), beam: 1 / 3)
        case "ajouter.tele.c2": return session(.steps(steps(name, .firstImages, long: true)), beam: 2 / 3)
        case "ajouter.tele.c3": return session(.steps(steps(name, .restarting)), beam: 2 / 3)
        case "ajouter.tele.f1", "ajouter.tele.f2":
            let sam = d.lent("nom"), end: SessionProblem = id.hasSuffix("f1")
                ? .shareStopped(sam, sentence: Ecran.link("start.shareStopped.stoppedSharing", ["personne": "Sam"]), join: {}, home: home)
                : .shareRemoved(sam, sentence: Ecran.link("start.removedFromShare.removedYouFromTheShare", ["personne": "Sam"]), home: home)
            let wait = session(.problem(end))
            app.vitrine?.picture = d.image(d.lent("image"))
            return wait
        case "ajouter.tele.f3": return session(.problem(.elsewhere(name, device: LanguageChoice.effective == "fr" ? "Télé du salon" : "Living room TV", back: {}, home: home)))
        case "ajouter.tele.f4": return session(.problem(.stopped(name, reason: Ecran.link("start.sessionStopped.hasntAnsweredFor20Seconds", ["n": name]), again: {}, home: home)))
        case "ajouter.tele.p1": app.homePage = .password(d.id("main"))
        case "ajouter.tele.p2": app.homePage = .reinstalled(d.id("main"))
        default: return nil
        }
        return 600
    }

    private static let journeys = ["ajouter.tele.a", "ajouter.tele.j", "compte.tele.k3", "compte.tele.r", "compte.tele.d"]

    private static func banner(_ icon: HomeBanner.Icon, _ title: String, _ v: [String: String], _ text: String?, _ w: [String: String] = [:], go: String? = nil) -> HomeBanner {
        HomeBanner(icon: icon, title: Ecran.link("start.update.\(title)", v), text: text.map { Ecran.link("start.update.\($0)", w) },
                   primary: go.map { .init(id: "go", title: Ecran.link($0)) {} },
                   secondary: icon == .working ? nil : .init(id: "later", title: Ecran.link("home.update.later")) {})
    }

    /// Un instant de la connexion : l'étape installée, la lumière au repos dans sa boucle.
    private static func steps(_ name: String, _ stage: CrystalSteps.Stage, long: Bool = false) -> ConnectionSteps {
        let s = CrystalSteps(.computer), start = 1_600_000.0
        s.at(stage == .restarting ? .firstImages : stage)
        for i in 0 ..< 20 { _ = s.moment(at: start + Double(i) * 100) }
        if stage == .restarting {
            s.at(.restarting)
            for i in 20 ..< 40 { _ = s.moment(at: start + Double(i) * 100) }
        }
        let last = start + (long ? 8.0 : 3) * 1600 + 1100
        for t in stride(from: start + 4000, to: last, by: 100) { _ = s.moment(at: t) }
        return ConnectionSteps(title: name, source: .still(s.moment(at: last)), cancel: {})
    }
}

/// Ce qui est choisi dans « Tout voir ».
enum TVVitrineState {
    nonisolated(unsafe) static var source = ""
    nonisolated(unsafe) static var query = ""
    nonisolated(unsafe) static var list: CGFloat = 0
    /// Le bouton montré avec le focus ; vide : aucun, la maquette l'a ailleurs.
    nonisolated(unsafe) static var focus: String?
}

extension AppModel {
    /// La page de connexion ou d'échec d'un écran, sans session derrière.
    struct VitrinePage {
        let page: StagePage
        var titles = false
        var journey = false
        /// Le titre lancé : son image à la place de la dernière.
        var picture: CGImage?
    }
}

extension HostImagery {
    /// Vitrine : une image des maquettes et sa vignette, sans rien écrire sur l'appareil.
    func demoSet(_ image: CGImage, for host: Host, source: Source, thumbnail: CGImage?) {
        let date = Date()
        setPicture(Picture(image: UIImage(cgImage: image), date: date, source: source), for: host.id)
        small[host.id] = (date, thumbnail ?? image)
    }
}
#endif
