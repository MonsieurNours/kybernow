#if DEBUG
// La vitrine de l'iPhone et de l'iPad (tests/maquettes/vitrine/CONTRAT.md) :
// KYBERNOW_VITRINE. L'app affiche un écran des maquettes avec leurs données, ne
// bouge plus, et le banc photographie le simulateur. Absente des versions
// livrées : tout le fichier est sous DEBUG.
//
//   KYBERNOW_VITRINE=phone.accueil …              un écran
//   KYBERNOW_VITRINE_SUITE=/tmp/suite.json …      plusieurs, l'un après l'autre
//
// La suite évite de relancer l'app à chaque écran : le banc y écrit l'écran
// voulu et le fichier à créer quand il est prêt, l'app le lit et s'y met.
//
// L'app remplit son vrai modèle, puis montre ses vraies vues. Ni réseau, ni
// trousseau, ni préférences : rien n'est lu ni gardé.

import KyberKit
import SwiftUI

@MainActor
enum TouchVitrine {
    struct Shot: Decodable, Equatable {
        let ecran: String
        var theme = "sombre"
        var instant: Double?
        var pret: String?
    }

    nonisolated private static let env = ProcessInfo.processInfo.environment
    /// La vitrine est demandée : l'app part sur son modèle de démonstration, vide.
    nonisolated static let on = env["KYBERNOW_VITRINE"] != nil || env["KYBERNOW_VITRINE_SUITE"] != nil
    private static var data: VitrineData!
    /// Un écran d'une autre taille (« 375x667 »), sans simulateur de plus.
    nonisolated static let size: CGSize? = {
        let n = (env["KYBERNOW_VITRINE_PLACE"] ?? "").split(separator: "x").compactMap { Double($0) }
        return n.count == 2 ? CGSize(width: n[0], height: n[1]) : nil
    }()

    /// La taille du texte, sans toucher au réglage du simulateur.
    nonisolated static let text: DynamicTypeSize? = [
        "large": .large, "xxxLarge": .xxxLarge, "accessibility1": .accessibility1, "accessibility2": .accessibility2,
        "accessibility3": .accessibility3, "accessibility4": .accessibility4, "accessibility5": .accessibility5,
    ][env["KYBERNOW_VITRINE_TEXTE"] ?? ""]

    /// Descend la page ou le tiroir le plus long, sans dépasser sa fin.
    private static func scroll(by points: Double) {
        guard let w = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        var all: [UIScrollView] = []
        func walk(_ v: UIView) { if let s = v as? UIScrollView, s.contentSize.height > s.bounds.height + 1 { all.append(s) }; v.subviews.forEach(walk) }
        walk(w)
        guard let s = all.max(by: { $0.contentSize.height < $1.contentSize.height }) else { return }
        s.setContentOffset(CGPoint(x: s.contentOffset.x, y: min(points, s.contentSize.height - s.bounds.height)), animated: false)
    }

    /// Ce qu'un doigt n'atteint pas : hors de l'écran sans défilement, trop petit, ou sous un autre bouton.
    private static func unreachable(_ app: AppModel) -> [String] {
        guard let w = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return [] }
        let screen = CGRect(origin: .zero, size: size ?? w.bounds.size)
        var out: [String] = [], seen: [(String, CGRect)] = []
        for spot in KNTouchSpots.shared.spots.values.sorted(by: { ($0.frame.minY, $0.frame.minX) < ($1.frame.minY, $1.frame.minX) }) where spot.frame.width > 0.5 && spot.name != "(voisin)" {
            let f = spot.frame
            func line(_ why: String) { out.append("bouton\t\(why)\t\(spot.name.isEmpty ? "?" : spot.name)\t\(Int(f.minX)),\(Int(f.minY)),\(Int(f.width))x\(Int(f.height))") }
            if spot.words {
                if !spot.slides, f.minX < -1 || f.maxX > screen.maxX + 1 { out.append("texte\tsort\t\(spot.name.replacingOccurrences(of: "\n", with: " "))\t\(Int(f.minX)),\(Int(f.width))") }
                continue
            }
            let view = (spot.seen ?? screen).intersection(screen), now = f.intersection(view)
            // Une rangée de titres se fait glisser de côté ; le reste tient en largeur.
            if !spot.slides, f.minX < screen.minX - 1 || f.maxX > screen.maxX + 1 { line("sort") }
            else if spot.seen == nil, f.minY < -1 || f.maxY > screen.maxY + 1 { line("sort") }
            else if spot.main || spot.name == Ecran.link("connection.cancel"), now.isNull || now.height < f.height - 1 { line("caché") }
            else if view.height < min(44, f.height) { line("sort") }
            if !spot.name.isEmpty, !now.isNull, now.height > 4 { seen.append((spot.name, now)) }
            if !spot.name.isEmpty, f.height < 36 || f.width < 36 { line("petit") }
        }
        for i in seen.indices { for j in seen.indices where j > i {
            let c = seen[i].1.intersection(seen[j].1)
            if !c.isNull, c.width > 4, c.height > 4, !seen[i].1.contains(seen[j].1), !seen[j].1.contains(seen[i].1) { out.append("bouton\tcouvre\t\(seen[i].0)\t\(seen[j].0)") }
        } }
        return out
    }

    static func run(_ app: AppModel) {
        guard let d = VitrineData(env["KYBERNOW_VITRINE_DONNEES"], images: env["KYBERNOW_VITRINE_IMAGES"], lang: LanguageChoice.effective) else {
            fputs("vitrine : données illisibles (KYBERNOW_VITRINE_DONNEES)\n", stderr)
            exit(2)
        }
        data = d
        Available.everything = true
        KNTouchSpots.shared.on = env["KYBERNOW_VITRINE_BOUTONS"] != nil
        app.launched = true
        app.stage.still = true
        // Rien ne glisse ni ne s'efface pendant une photographie.
        UIView.setAnimationsEnabled(false)
        Task {
            if let id = env["KYBERNOW_VITRINE"] {
                let shot = Shot(ecran: id, theme: env["KYBERNOW_VITRINE_THEME"] ?? "sombre", instant: env["KYBERNOW_VITRINE_INSTANT"].flatMap(Double.init), pret: env["KYBERNOW_VITRINE_PRET"])
                if await !show(shot, app) { exit(3) }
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
        app.appearance = s.theme == "clair" ? .light : .dark
        // Le temps court entre deux écrans : ce qui était ouvert se ferme pour de bon.
        let open = app.toast != nil || app.panel != nil || app.menu != nil || app.store.stationConfirm != nil
        app.store.stationConfirm = nil
        app.vitrineInstant = nil
        app.vitrine = nil
        app.vitrineSession = nil
        app.vitrineSettings = nil
        VitrineParcours.rest(app)
        KNFonts.plainSpaces = s.ecran.hasPrefix("session.")
        app.vitrineBanner = nil
        TouchVitrineState.reset()
        app.vitrineState = nil
        app.menu = nil
        app.panel = nil
        app.toast = nil
        app.homePage = .home
        if open { try? await Task.sleep(for: .milliseconds(260)) }
        app.stage.demo(home: true)
        app.stage.driver.block.pose(beam: 0, opening: 0)
        data.fill(app)
        guard let wait = pose(s.ecran, app: app, data: data) else { return false }
        _ = KNTextLayout.cuts.take()
        app.vitrineInstant = s.instant ?? 100_000
        app.vitrineTurned = false
        app.vitrineTurned = await !turn(s.ecran)
        try? await Task.sleep(for: .milliseconds(Double(env["KYBERNOW_VITRINE_ATTENTE"] ?? "") ?? Double(wait)))
        if let down = env["KYBERNOW_VITRINE_DESCEND"].flatMap(Double.init) {
            scroll(by: down)
            try? await Task.sleep(for: .milliseconds(200))
        }
        if let p = s.pret { FileManager.default.createFile(atPath: p, contents: Data(((app.vitrineTurned ? ["tournee"] : []) + KNTextLayout.cuts.take().map { "coupe\t" + $0 } + (KNTouchSpots.shared.on ? ["boutons\t\(KNTouchSpots.shared.spots.values.filter { !$0.words }.count)"] + unreachable(app) : [])).joined(separator: "\n").utf8)) }
        return true
    }

    /// L'écran se couche ou se lève comme dans la maquette ; faux : un iPad qui refuse.
    private static func turn(_ id: String) async -> Bool {
        let lying = [".couche.", ".tab.", "tablette."].contains { id.contains($0) } || id.hasPrefix("session.telephone.")
        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first else { return true }
        AppDelegate.orientationLock = lying ? .landscapeRight : .portrait
        guard scene.interfaceOrientation.isLandscape != lying else { return true }
        scene.keyWindow?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
        scene.requestGeometryUpdate(.iOS(interfaceOrientations: AppDelegate.orientationLock)) { fputs("vitrine : orientation refusée, \($0)\n", stderr) }
        try? await Task.sleep(for: .milliseconds(900))
        return scene.interfaceOrientation.isLandscape == lying
    }

    // MARK: Un écran

    /// Met le modèle dans l'état de l'écran, et rend le temps de le poser ; nil : pas encore dans la vitrine.
    private static func pose(_ full: String, app: AppModel, data d: VitrineData) -> Int? {
        var id = full
        func pick(_ key: String) { app.selected = d.id(key) }
        func away(_ key: String) { app.store.setDemoStatus(HostStatus(online: true, info: nil, away: true), for: d.id(key)) }
        pick("main")
        // Les ordinateurs de la maquette, dans son ordre : quatre au téléphone, hors de chez soi ; ceux de chez soi sur iPad.
        let phone = id.hasPrefix("phone.") || id.contains(".tel."), keys = id.hasPrefix("compte.") ? ["main", "studio", "attic"] : phone ? ["main", "studio", "montage", "attic"] : ["main", "studio", "attic"]
        app.store.hosts.filter { h in !keys.contains { d.id($0) == h.id } }.forEach { app.store.remove($0) }
        for (i, key) in keys.enumerated() {
            guard var h = app.store.host(d.id(key)) else { continue }
            h.lastSession = Date(timeIntervalSinceNow: -Double(i))
            app.store.update(h)
        }
        if id.hasPrefix("phone.") { ["main", "studio", "montage"].forEach(away) }
        app.near.offering = false
        app.near.center.show()
        if id.hasPrefix("near.") { return near(id, app, d) }
        // Le parcours des mises à jour : aucun favori encore.
        if id.hasPrefix("bienvenue.") { app.titles.set(.titles(app.titles.ordered(d.id("main"))), for: d.id("main")) }
        // Sans la rangée des titres : ce que l'app montre aujourd'hui.
        if id.hasPrefix("phone.sans.") {
            id = "phone." + id.dropFirst("phone.sans.".count)
            app.titles.forget()
        }
        for form in ["tel", "couche", "tabp", "tab"] where id.hasPrefix("bienvenue.\(form).") || id.hasPrefix("ajouter.\(form).") {
            id = id.replacingOccurrences(of: ".\(form).", with: ".")
        }
        /// Une session arrêtée à une étape, ou à un échec.
        func session(_ page: StagePage, titles: Bool = false, beam: Double = 0) -> Int {
            app.vitrine = AppModel.VitrinePage(page: page, titles: titles)
            app.stage.demo(home: false)
            if beam > 0 { app.stage.driver.block.pose(beam: beam, opening: 0) }
            return 500
        }
        let name = d.name("main"), home = SessionProblem.backHome(true) {}
        if full.hasPrefix("session.") {
            app.vitrineSession = TouchVitrineSession.scene(full, d)
            return app.vitrineSession == nil ? nil : 500
        }
        if full.hasPrefix("tvset.tel.manettes") {
            app.vitrineSettings = TouchVitrineSettings.manettes(full, d)
            // L'accueil reste dessous : ses boutons ne se touchent pas, l'essai ne les compte pas.
            app.stage.demo(home: false)
            return app.vitrineSettings == nil ? nil : 700
        }
        if full.hasPrefix("phoneset.") {
            app.vitrineSettings = TouchVitrineSettings.scene(full, d)
            return app.vitrineSettings == nil ? nil : 700
        }
        if !phone, id.hasPrefix("bienvenue.m") {
            app.store.setDemoStatus(HostStatus(online: true, info: HostInfo(station: StationInfo(version: "0.90", updateAvailable: true, updateVersion: "0.91", installable: true, requiresSetup: false))), for: d.id("studio"))
        }
        switch id {
        case "phone.accueil", "bienvenue.h": break
        case "phone.accueil.bureau": d.profile(.bureau, app)
        case "phone.accueil.mac": pick("studio")
        case "phone.vide": app.titles.set(.titles([]), for: d.id("main"))
        case "phone.lecture": app.titles.set(.reading, for: d.id("main"))
        case "phone.travail": pick("montage")
        case "phone.eteint": pick("attic")
        case "phone.eteint.demande":
            pick("attic")
            app.store.setDemoWake(d.id("attic"), waking: true, unanswered: false, by: d.name("studio"))
        case "phone.muet.rien":
            pick("attic")
            app.store.setDemoWake(d.id("attic"), waking: false, unanswered: true, by: d.name("studio"))
        case "phone.eteint.reussi":
            pick("attic")
            away("attic")
            app.toast(Ecran.link("titles.wake.done", ["n": d.name("attic")]))
        case "phone.favori":
            if let t = app.titles.ordered(d.id("main")).first(where: { $0.id == "col" }) {
                app.titles.toggleFavorite(t, of: d.id("main"))
                app.toast(Ecran.link("titles.mis", ["t": t.name]), icon: .etoile)
            }
        case "phone.compte": app.panel = .account
        case "phone.accueil.titres": TouchVitrineState.titles = 260
        case "phone.accueil.titres.bout": TouchVitrineState.titles = 9999
        case "phone.eteint.bout":
            pick("attic")
            TouchVitrineState.titles = 9999
        case "phone.tout", "phone.tout.bas", "phone.tout.origines", "phone.tout.source", "phone.tout.recherche", "phone.tout.rien":
            switch id {
            case "phone.tout.bas": TouchVitrineState.list = 9999
            case "phone.tout.origines": TouchVitrineState.sources = 9999
            case "phone.tout.source": TouchVitrineState.source = "steam"
            case "phone.tout.recherche": TouchVitrineState.query = "col"
            case "phone.tout.rien": TouchVitrineState.query = "zzz"
            default: break
            }
            app.panel = .titles(d.id("main"))
        case "phone.connexion": return session(.steps(steps(name, .connecting)), titles: !full.contains(".sans."), beam: 1 / 3)
        case "phone.connexion.titre":
            var s = steps("Col de Minuit", .connecting)
            s.detail = Ecran.link("titles.sur", ["n": name])
            let wait = session(.steps(s), titles: true, beam: 1 / 3)
            if let url = app.titles.ordered(d.id("main")).first(where: { $0.id == "col" })?.art, let src = CGImageSourceCreateWithURL(url as CFURL, nil) {
                app.vitrine?.picture = CGImageSourceCreateImageAtIndex(src, 0, nil)
            }
            return wait
        case "bienvenue.v0":
            app.store.setDemo([])
            app.accounts.setDemo(name: "", email: "")
        case "bienvenue.m1": app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "aboutAMinute", go: "home.update.action")
        case "bienvenue.m2":
            app.vitrineBanner = banner(.working, "updatingTheStation", [:], "willBeBackInAbout", ["n": name])
            app.vitrineState = Ecran.link("start.update.updatingTheStation")
        case "bienvenue.m3":
            app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "aboutAMinute", go: "home.update.action")
            app.store.stationConfirm = StationConfirm(hostID: d.id("main"), kind: .update, device: Ecran.link("home.connect") == "Connect" ? "Camille’s iPhone" : "iPhone de Camille", home: true)
        case "bienvenue.m4":
            app.vitrineBanner = banner(.failed, "theUpdateDidntGoThrough", [:], phone ? nil : "stillWorksWithThePrevious", ["n": name], go: "home.retry")
            if !phone { app.vitrineBanner?.secondary = .init(id: "admin", title: Ecran.link("start.update.openAdmin")) {} }
        case "bienvenue.m5": app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "itInstallsOnTheComputer")
        case "bienvenue.m6":
            app.vitrineBanner = banner(.update, "kybernowStationIsAvailable", ["v": "0.91"], "itCantBeInstalledWhile")
            app.vitrineState = Ecran.link("home.states.away")
        case "ajouter.x1": return session(.problem(.silent(name, again: {}, home: home)))
        case "ajouter.x2": return session(.problem(.asleep(name, wake: {}, home: home)))
        case "ajouter.x3": return session(.problem(.noPicture(name, again: {}, home: home)))
        case "ajouter.x4": return session(.problem(.revoked(name, ask: {}, home: home)))
        case "ajouter.x6": return session(.problem(.away(name, signIn: {}, home: home)))
        case "ajouter.x7": return session(.problem(.offline(name, again: {}, home: home)))
        case "ajouter.x5": return session(.problem(.remoteOff(name, home: home)))
        // Au téléphone, la connexion est dessinée deux fois : l'app suit `phone.connexion`.
        case "ajouter.c1", "ajouter.c2", "ajouter.c3" where full.contains(".tel."): return nil
        case "ajouter.c1": return session(.steps(steps(name, .connecting)), beam: 1 / 3)
        case "ajouter.c2": return session(.steps(steps(name, .firstImages, long: true)), beam: 2 / 3)
        case "ajouter.c3": return session(.steps(steps(name, .restarting)), beam: 2 / 3)
        case "ajouter.f1", "ajouter.f2":
            let sam = d.lent("nom"), end: SessionProblem = id.hasSuffix("f1")
                ? .shareStopped(sam, sentence: Ecran.link("start.shareStopped.stoppedSharing", ["personne": "Sam"]), join: {}, home: home)
                : .shareRemoved(sam, sentence: Ecran.link("start.removedFromShare.removedYouFromTheShare", ["personne": "Sam"]), home: home)
            let wait = session(.problem(end))
            app.vitrine?.picture = d.image(d.lent("image"))
            return wait
        case "ajouter.f3": return session(.problem(.elsewhere(name, device: LanguageChoice.effective == "fr" ? "Télé du salon" : "The living room TV", back: {}, home: home)))
        case "ajouter.f4": return session(.problem(.stopped(name, reason: Ecran.link("start.sessionStopped.hasntAnsweredFor20Seconds", ["n": name]), again: {}, home: home)))
        case "suite.partie": return session(.problem(.moved(name, to: d.device("laptop"), back: {}, home: home)))
        case "suite.pas.passee": return session(.problem(.notPassed(name, why: Near.word("take_failed_here", ["computer": name, "from": d.device("laptop")]), again: {}, home: home)))
        case "ajouter.p1": app.homePage = .password(d.id("main"))
        case "ajouter.p2": app.homePage = .reinstalled(d.id("main"))
        case "ajouter.a4": app.journey.pose(.scan)
        case _ where id.hasPrefix("pret.ami.tel."):
            let what = String(id.dropFirst("pret.ami.tel.".count))
            if let page = VitrinePret.page(what, d.game("cap")) { return session(page) }
            // Le préavis, sur l'image du jeu. Le lanceur et l'écran couvert sont à la Station.
            if what == "preavis" {
                app.vitrineSession = TouchVitrineSession(picture: d.game("cap"), handle: false, notice: AnyView(LendLeaving(notice: LendNotice(reason: .takenBack, at: Date().addingTimeInterval(117.6)), host: "Camille")))
                app.stage.demo(home: false)
                return 500
            }
            guard VitrinePret.home("pret.ami.ordi." + what, app, d) else { return nil }
            app.launched = true
        case _ where id.hasPrefix("pret.hote.tel.") || id.hasPrefix("pret.hote.tab."):
            guard VitrinePret.home("pret.hote.app." + id.dropFirst("pret.hote.tel.".count), app, d) else { return nil }
            app.launched = true
        default:
            // Les parcours : les mêmes valeurs que sur le Mac.
            var key = full
            for form in ["tel", "couche", "tabp", "tab"] { key = key.replacingOccurrences(of: ".\(form).", with: ".ordi.") }
            guard VitrineParcours.pose(key, app, d) else { return nil }
            app.launched = true
            // Le bloc finit de s'éteindre ou de s'allumer.
            return 1200
        }
        return 500
    }

    /// Les appareils proches (docs/ecran-en-plus.md) : `near.tel.…` debout, `near.tab.…` sur l'iPad couché.
    private static func near(_ full: String, _ app: AppModel, _ d: VitrineData) -> Int? {
        let phone = full.contains(".tel."), name = d.name("main")
        func session(_ change: (inout TouchVitrineSession) -> Void) -> Int {
            var s = TouchVitrineSession(picture: d.picture("main"))
            change(&s)
            app.vitrineSession = s
            return 500
        }
        switch full.replacingOccurrences(of: ".tel.", with: ".").replacingOccurrences(of: ".tab.", with: ".") {
        case "near.demande":
            app.near.center.show(request: NearRequest(id: "1", what: .screen, place: .right, from: nil, computerID: d.id("main").uuidString, computer: name, until: Date().addingTimeInterval(41.5)))
        case "near.recevoir":
            app.near.center.show(request: NearRequest(id: "1", what: .session, place: .right, from: .init(id: "2", name: d.device("laptop")), computerID: d.id("main").uuidString, computer: name, until: Date().addingTimeInterval(41.5), stops: ["share"]))
        case "near.accueil": app.near.center.show(sessions: [d.id("main").uuidString: NearSession(device: d.device("laptop"))])
        case "near.proposer": app.near.offering = true
        case "near.fin": app.show(Ecran.link("titles.useAsDisplay.fin", ["n": name]))
        case "near.ecran", "near.ecran.retire":
            return session {
                ($0.picture, $0.handle) = (d.picture("montage"), false)
                $0.dialog = AnyView(KNAsDisplay(name: name, place: .right, leaving: full.hasSuffix("retire"), top: phone ? 48 : 22) {})
            }
        case "near.session.reprendre", "near.session.suite":
            let r = NearRequest(id: "1", what: .bring, place: .right, from: .init(id: "2", name: d.device("laptop")), computerID: "1", computer: name, until: Date(), stops: ["share", "recording"])
            let n = full.hasSuffix("suite") ? NearNotice.moves(to: d.device("laptop")) {} : NearNotice.asks(r) { _ in }
            return session { $0.notice = AnyView(SessionNotice(icon: n.icon, title: n.title, text: n.text, actions: n.actions, room: phone ? 390 : 1180, wraps: phone, paired: n.paired)) }
        case "near.session.demande":
            let r = NearRequest(id: "1", what: .screen, place: .right, from: .init(id: "2", name: d.device("laptop"), code: "KQ7M-4XPA"), adds: true, computerID: "1", computer: name, until: Date())
            let n = NearNotice.asks(r) { _ in }
            return session { $0.notice = AnyView(SessionNotice(icon: n.icon, title: n.title, text: n.text, actions: n.actions, room: phone ? 390 : 1180, wraps: phone, paired: n.paired)) }
        case "near.ajouter", "near.ajouter.vide", "near.continuer", "near.continuer.vide":
            var f = AddDisplayFacts(computer: name, devices: [.init(id: "1", name: d.device("laptop"), icon: .laptop), .init(id: "2", name: d.device("tv"), icon: .tv, busy: true)])
            if full.hasSuffix("vide") { f.devices = [] }
            f.continues = full.contains("continuer")
            return session {
                $0.facts = DrawerFacts(bar: VitrineSessions.bar(name), keyboard: false, pad: false)
                $0.over = .panel(AnyView(AddDisplayPanel(facts: f, close: {}) { _ in }))
            }
        default: return nil
        }
        return 500
    }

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
        // La maquette est photographiée 1 100 ms après le geste : la lumière finit de passer.
        let last = start + (long ? 8.0 : 3) * 1600 + 1100
        for t in stride(from: start + 4000, to: last, by: 100) { _ = s.moment(at: t) }
        return ConnectionSteps(title: name, source: .still(s.moment(at: last)), cancel: {})
    }
}

/// Où en est une liste qui défile, et ce qui est écrit dans la recherche.
enum TouchVitrineState {
    nonisolated(unsafe) static var titles: CGFloat = 0
    nonisolated(unsafe) static var list: CGFloat = 0
    nonisolated(unsafe) static var sources: CGFloat = 0
    nonisolated(unsafe) static var query = ""
    nonisolated(unsafe) static var source = ""
    static func reset() { (titles, list, sources, query, source) = (0, 0, 0, "", "") }
}

/// Une vue qui défile, posée où la maquette l'a laissée.
struct VitrineScroll: ViewModifier {
    let offset: CGFloat
    var axis = Axis.horizontal
    @State private var position = ScrollPosition()
    func body(content: Content) -> some View {
        content.scrollPosition($position).onAppear { if offset > 0 { move() } }.onChange(of: offset) { _, _ in move() }
    }
    private func move() {
        if offset > 5000 { position.scrollTo(edge: axis == .horizontal ? .trailing : .bottom) }
        else if axis == .horizontal { position.scrollTo(x: offset) } else { position.scrollTo(y: offset) }
    }
}

extension AppModel {
    /// La page de connexion ou d'échec d'un écran, sans session derrière.
    struct VitrinePage {
        let page: StagePage
        var titles = false
        /// Le titre lancé : son image à la place de la dernière.
        var picture: CGImage?
    }

    func toast(_ text: String, icon: KN.Icon = .ok) { show(text, warning: false, icon: icon) }
}
#endif
