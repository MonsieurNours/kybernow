#if DEBUG
// La vitrine (tests/maquettes/vitrine/CONTRAT.md) : l'app affiche un écran des
// maquettes avec leurs données, ne bouge plus, et se photographie. Absente des
// versions livrées : tout le fichier est sous DEBUG.
//
//   KYBERNOW_VITRINE=link.accueil KYBERNOW_VITRINE_SORTIE=/tmp/a.png …    un écran
//   KYBERNOW_VITRINE_LISTE=liste.json …                                   plusieurs, une langue par lancement
//
// L'app remplit son vrai modèle (ordinateurs, états, comptes, titres), puis
// montre ses vraies vues. Ni réseau, ni trousseau, ni préférences : rien n'est
// lu ni gardé.

#if os(macOS)
import AppKit
#endif
import KyberKit
import SwiftUI

#if os(macOS)
@MainActor
enum Vitrine {
    struct Shot: Decodable {
        let ecran: String
        var langue = "fr"
        var theme = "sombre"
        var instant: Double?
        var taille: [Double]?
        var sortie: String?
    }

    nonisolated private static let env = ProcessInfo.processInfo.environment
    /// La vitrine est demandée : l'app part sur son modèle de démonstration, vide.
    nonisolated static let on = env["KYBERNOW_VITRINE"] != nil || env["KYBERNOW_VITRINE_LISTE"] != nil

    private static var window: NSWindow?
    private static var data: VitrineData!

    static func run(_ app: AppModel) {
        NSApp.setActivationPolicy(.accessory)
        guard let d = VitrineData(env["KYBERNOW_VITRINE_DONNEES"], images: env["KYBERNOW_VITRINE_IMAGES"], lang: LanguageChoice.effective) else {
            fputs("vitrine : données illisibles (KYBERNOW_VITRINE_DONNEES)\n", stderr)
            exit(2)
        }
        data = d
        Available.everything = true
        var shots: [Shot] = []
        if let path = env["KYBERNOW_VITRINE_LISTE"], let raw = try? Data(contentsOf: URL(fileURLWithPath: path)) {
            shots = (try? JSONDecoder().decode([Shot].self, from: raw)) ?? []
        } else if let id = env["KYBERNOW_VITRINE"] {
            let size = env["KYBERNOW_VITRINE_TAILLE"]?.split(separator: "x").compactMap { Double($0) }
            shots = [Shot(ecran: id, langue: LanguageChoice.effective, theme: env["KYBERNOW_VITRINE_THEME"] ?? "sombre",
                          instant: env["KYBERNOW_VITRINE_INSTANT"].flatMap(Double.init), taille: size, sortie: env["KYBERNOW_VITRINE_SORTIE"])]
        }
        // Les fenêtres de l'app restent cachées : la vitrine a la sienne, sans bord.
        NSApp.windows.forEach { $0.orderOut(nil) }
        Task {
            let single = env["KYBERNOW_VITRINE"] != nil
            for s in shots where s.langue == LanguageChoice.effective {
                guard await show(s, app) else {
                    fputs("vitrine : écran inconnu « \(s.ecran) »\n", stderr)
                    if single { exit(3) }
                    continue
                }
                if let film = env["KYBERNOW_VITRINE_FILM"] { await shoot(into: film) }
                if let out = s.sortie {
                    save(to: out)
                    VitrineHorloge.words(s.ecran, app, to: out)
                }
                if let ready = env["KYBERNOW_VITRINE_PRET"] { FileManager.default.createFile(atPath: ready, contents: nil) }
            }
            if !single { exit(0) }
        }
    }

    // MARK: Un écran

    private static func show(_ s: Shot, _ app: AppModel) async -> Bool {
        data.fill(app)
        app.homePage = .home
        app.toast = nil
        app.firstRun.pose(nil)
        HomeStartup.frozen = nil
        guard let scene = VitrineScenes.pose(s.ecran, app: app, data: data) else { return false }
        let size = s.taille.flatMap { $0.count == 2 ? CGSize(width: $0[0], height: $0[1]) : nil } ?? CGSize(width: 1280, height: 800)
        let dark = s.theme != "clair"
        app.appearance = dark ? .dark : .light
        let screen = screen
        let w = NSWindow(contentRect: NSRect(origin: NSPoint(x: screen.frame.minX, y: screen.frame.maxY - size.height), size: size),
                         styleMask: .borderless, backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        w.colorSpace = .sRGB
        w.isOpaque = true
        w.hasShadow = false
        w.contentView = NSHostingView(rootView: AnyView(scene.view
            .environmentObject(app)
            .environment(\.knFrozen, s.instant ?? 100_000)
            .environment(\.colorScheme, dark ? .dark : .light)
            .frame(width: size.width, height: size.height)))
        // Devant, le temps de la photographie : cachée, elle n'aurait plus d'horloge
        // d'écran, et le bloc ne se dessinerait pas. Elle ne prend ni clic ni clavier.
        w.ignoresMouseEvents = true
        w.orderFrontRegardless()
        window?.close()
        window = w
        // Le temps que le bloc charge ses textures et que les vues se posent.
        try? await Task.sleep(for: .milliseconds(120))
        w.makeFirstResponder(nil)
        try? await Task.sleep(for: .milliseconds(Double(env["KYBERNOW_VITRINE_ATTENTE"] ?? "") ?? Double(scene.wait)))
        // Cachée, la fenêtre n'a pas d'horloge d'écran : le bloc manque sur la photographie.
        if !w.occlusionState.contains(.visible) { fputs("vitrine : fenêtre cachée, le bloc manquera sur « \(s.ecran) »\n", stderr) }
        return true
    }

    /// L'écran où se photographier : à deux pixels par point, le principal d'abord. Les
    /// profils de couleur des autres déplacent les verts vifs ou les ombres d'un ou deux niveaux.
    private static let screen: NSScreen = {
        let named = env["KYBERNOW_VITRINE_ECRAN"].flatMap { n in NSScreen.screens.first { $0.localizedName == n } }
        let double = NSScreen.screens.first { $0.backingScaleFactor == 2 }
        return named ?? double ?? NSScreen.screens[0]
    }()

    /// Un film : la même fenêtre, avancée de `VitrineTime.step` ms entre deux photographies.
    private static func shoot(into folder: String) async {
        let time = VitrineTime.shared
        guard time.end > 0 else { return }
        var n = 0
        for ms in stride(from: 0, through: time.end, by: 1000 / 30) {
            time.now = ms
            // Deux images d'écran : le bloc a dessiné l'instant demandé.
            try? await Task.sleep(for: .milliseconds(40))
            save(to: folder + String(format: "/%04d.png", n))
            n += 1
        }
    }

    // MARK: La photographie

    private typealias Capture = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
    /// L'image de sa propre fenêtre, Metal et flous compris, sans l'autorisation
    /// d'enregistrer l'écran. L'appel n'est plus dans le SDK : cherché à la main.
    private static let capture: Capture? = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage").map { unsafeBitCast($0, to: Capture.self) }

    private static func save(to path: String) {
        guard let window, let capture,
              let shot = capture(.null, 1 << 3, UInt32(window.windowNumber), 1 << 0 | 1 << 3)?.takeRetainedValue(),
              let ctx = CGContext(data: nil, width: shot.width, height: shot.height, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else {
            fputs("vitrine : pas d'image\n", stderr)
            return
        }
        ctx.draw(shot, in: CGRect(x: 0, y: 0, width: shot.width, height: shot.height))
        guard let image = ctx.makeImage(), let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else { return }
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        // D'un coup : le banc guette le fichier.
        try? png.write(to: url, options: .atomic)
    }
}

/// Ce qu'un identifiant du catalogue montre.
@MainActor
struct VitrineScene {
    let view: AnyView
    /// Millisecondes avant la photographie.
    var wait = 450
}

@MainActor
enum VitrineScenes {
    private static var alone = false
    /// Met le modèle dans l'état de l'écran ; nil : pas encore dans la vitrine.
    static func pose(_ id: String, app: AppModel, data d: VitrineData) -> VitrineScene? {
        // Les maquettes de session écrivent une espace ordinaire avant « : » ; l'app, une fine.
        KNFonts.plainSpaces = id.hasPrefix("session.") || id.hasPrefix("mouvement.") || id.hasPrefix("link.session")
        // Sans la rangée des titres : ce que l'app montre aujourd'hui.
        if id.hasPrefix("link.sans.") {
            alone = true
            defer { alone = false }
            let scene = pose("link." + id.dropFirst("link.sans.".count), app: app, data: d)
            app.titles.forget()
            return scene
        }
        let home = VitrineScene(view: AnyView(HomeView()))
        func pick(_ key: String) { app.selectedID = d.id(key) }
        func offline() { pick("attic") }
        pick("main")
        VitrineParcours.rest(app)
        switch id {
        case "link.accueil": break
        case "link.accueil.bureau": d.profile(.bureau, app)
        case "link.accueil.max": d.profile(.max, app)
        case "link.accueil.auto": d.profile(.auto, app)
        case "link.accueil.mac": pick("studio")
        case "link.accueil.teinte": d.tint(.glacier, of: "main", app)
        case "link.vide": app.titles.set(.titles([]), for: d.id("main"))
        case "link.lecture": app.titles.set(.reading, for: d.id("main"))
        case "link.travail": pick("montage")
        case "link.eteint": offline()
        case "link.eteint.demande":
            offline()
            app.store.setDemoWake(d.id("attic"), waking: true, unanswered: false, by: d.name("studio"))
        case "link.eteint.titre":
            offline()
            app.store.setDemoWake(d.id("attic"), waking: true, unanswered: false, by: d.name("studio"))
            if let t = app.titles.ordered(d.id("attic")).first { app.titles.planned = .init(host: d.id("attic"), title: t) }
        case _ where id.hasPrefix("link.tout"):
            if id == "link.tout.travail" { pick("montage") } else if id == "link.tout.studio" { pick("studio") }
            app.demoSearch = TitleSearch(words: id == "link.tout.recherche" ? "col" : id == "link.tout.rien" ? "zzz" : "", source: id == "link.tout.source" ? "steam" : "")
            app.demoMenu = "titles"
        case "link.favori", "link.favori.enleve":
            guard let t = app.titles.ordered(d.id("main")).first(where: { $0.id == "col" }) else { return nil }
            if id == "link.favori" { app.titles.set(.titles(d.gameTitles("main")), favorites: Set(d.favourites("main") + ["col"]), for: d.id("main")) }
            app.show(Ecran.link(id == "link.favori" ? "titles.mis" : "titles.enleve", ["t": t.name]), icon: .etoile)
        case "link.connexion.titre":
            guard let t = d.gameTitles("main").first(where: { $0.id == "col" }) else { return nil }
            return stage(steps(t.name, .connecting, detail: Ecran.link("titles.sur", ["n": d.name("main")])), .withTitles, beam: 1 / 3, d)
        case "link.connexion": return stage(steps(d.name("main"), .connecting), alone ? .alone : .withTitles, beam: 1 / 3, d)
        case _ where id.hasPrefix("computer.") || id.hasPrefix("settings."): return VitrineReglages.scene(id, d)
        case _ where id.hasPrefix("linkinstall."): return VitrineHorloge.firstRun(id, app, d)
        // La fenêtre se montre avec sa première image : rien à photographier avant.
        case _ where id.hasPrefix("demarrage.ordi.normal."):
            guard let at = id.split(separator: ".").last.flatMap({ Double($0) }) else { return nil }
            HomeStartup.frozen = at
            return VitrineScene(view: home.view, wait: 1500)
        case _ where id.hasPrefix("barre."): return VitrineHorloge.scene(id, app, d)
        case "link.compte": app.demoMenu = "account"
        case "link.plus": app.demoMenu = "add"
        case "ajouter.ordi.c1": return stage(steps(d.name("main"), .connecting), .journey, beam: 1 / 3, d)
        case "ajouter.ordi.c2": return stage(steps(d.name("main"), .firstImages, long: true), .journey, beam: 2 / 3, d)
        case "ajouter.ordi.c3": return stage(steps(d.name("main"), .restarting), .journey, beam: 2 / 3, d)
        case "ajouter.ordi.x1": return stage(.problem(.silent(d.name("main"), again: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.x2": return stage(.problem(.asleep(d.name("main"), wake: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.x3": return stage(.problem(.noPicture(d.name("main"), again: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.x4": return stage(.problem(.revoked(d.name("main"), ask: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.x5": return stage(.problem(.remoteOff(d.name("main"), home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.x6": return stage(.problem(.away(d.name("main"), signIn: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.x7": return stage(.problem(.offline(d.name("main"), again: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.f1", "ajouter.ordi.f2":
            let sam = d.lent("nom"), end: SessionProblem = id.hasSuffix("f1") ? .shareStopped(sam, sentence: Ecran.link("start.shareStopped.stoppedSharing", ["personne": "Sam"]), join: {}, home: SessionProblem.backHome(true) {}) : .shareRemoved(sam, sentence: Ecran.link("start.removedFromShare.removedYouFromTheShare", ["personne": "Sam"]), home: SessionProblem.backHome(true) {})
            return stage(.problem(end), d, picture: d.lent("image"))
        case "ajouter.ordi.f3":
            let tv = LanguageChoice.effective == "fr" ? "Télé du salon" : "Living room TV"
            return stage(.problem(.elsewhere(d.name("main"), device: tv, back: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.f4": return stage(.problem(.stopped(d.name("main"), reason: Ecran.link("start.sessionStopped.hasntAnsweredFor20Seconds", ["n": d.name("main")]), again: {}, home: SessionProblem.backHome(true) {})), d)
        case "ajouter.ordi.p1": app.homePage = .password(d.id("main"))
        case "ajouter.ordi.p2": app.homePage = .reinstalled(d.id("main"))
        case _ where VitrinePret.absent(id): return nil
        case _ where id.hasPrefix("console."): if let s = VitrineConsoles.scene(id, app, d) { return s }
        case _ where VitrineParcours.pose(id, app, d): break
        case _ where id.hasPrefix("pret."): if let s = VitrinePret.scene(id, app, d) { return s }
        case _ where id.hasPrefix("session.") || id.hasPrefix("mouvement.barre.") || id.hasPrefix("mouvement.panneau"): return VitrineSessions.scene(id, d)
        case "link.session":
            return VitrineSessions.scene(id, d)
        case "bienvenue.ordi.v0":
            app.store.setDemo([])
            app.accounts.setDemo(name: "", email: "")
        case _ where id.hasPrefix("near."): return VitrineNear.scene(id, app, d)
        case "link.fin": app.homePage = .ended(SessionEnd(host: d.id("main"), name: d.name("main"), restored: true))
        default: return nil
        }
        return home
    }
}

extension VitrineScenes {
    /// Un instant de la connexion : l'étape installée, la lumière au repos dans sa boucle.
    private static func steps(_ name: String, _ stage: CrystalSteps.Stage, long: Bool = false, route: CrystalSteps.Route = .computer, detail: String? = nil) -> ConnectionSteps {
        let s = CrystalSteps(route), start = 1_600_000.0
        s.at(stage == .restarting ? .firstImages : stage)
        for i in 0 ..< 20 { _ = s.moment(at: start + Double(i) * 100) }
        if stage == .restarting {
            s.at(.restarting)
            for i in 20 ..< 40 { _ = s.moment(at: start + Double(i) * 100) }
        }
        let last = start + (long ? 8.0 : 3) * 1600 + 1450
        for t in stride(from: start + 4000, to: last, by: 100) { _ = s.moment(at: t) }
        return ConnectionSteps(title: name, detail: detail, source: .still(s.moment(at: last)), cancel: {})
    }

    private static func stage(_ s: ConnectionSteps, _ kind: HomeLayout.Kind, beam: Double, _ d: VitrineData) -> VitrineScene {
        stage(.steps(s), kind: kind, beam: beam, alive: true, d)
    }

    /// La fenêtre d'une partie, avant l'image.
    static func consoleStage(asleep: Bool, title: String, _ d: VitrineData) -> VitrineScene {
        VitrineScene(view: AnyView(VitrineStage(page: .steps(steps(title, asleep ? .preparing : .firstImages, route: asleep ? .consoleAsleep : .console)), kind: .console, beam: asleep ? 0 : 0.5, alive: true, faded: false, picture: d.image("jeu2.webp"))))
    }
    static func lendStage(_ page: StagePage, _ d: VitrineData) -> VitrineScene { stage(page, kind: .lend, beam: 0, alive: true, d) }
    private static func stage(_ page: StagePage, _ d: VitrineData, picture: String? = nil) -> VitrineScene { stage(page, kind: .journey, beam: 0, alive: true, d, picture: picture) }

    /// La fenêtre d'une session avant l'image : les vues de l'app, et son bloc.
    private static func stage(_ page: StagePage, kind: HomeLayout.Kind, beam: Double, alive: Bool, _ d: VitrineData, picture: String? = nil) -> VitrineScene {
        VitrineScene(view: AnyView(VitrineStage(page: page, kind: kind, beam: beam, alive: alive, faded: { if case .problem = page { true } else { false } }(), picture: picture.flatMap { d.image($0) } ?? d.picture("main"))))
    }
}

private struct VitrineStage: View {
    let page: StagePage
    let kind: HomeLayout.Kind
    let beam: Double
    let alive: Bool
    let faded: Bool
    let picture: CGImage?
    @StateObject private var driver = BlockDriver()
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack {
            CrystalBlockSurface(driver.block)
            StageContent(page: page, kind: kind, tint: kind == .console ? .rubis : .spectre, overPicture: picture != nil)
        }
        .onAppear {
            driver.show(BlockScene(id: UUID(), stele: kind == .console, tint: kind == .console ? .rubis : .spectre, alive: alive, faded: faded, dark: scheme == .dark, picture: picture), at: HomeLayout(size: HomeLayout.reference, kind: kind).block)
            if beam > 0 { driver.block.pose(beam: beam, opening: 0) }
        }
    }
}
#endif

/// Les données communes à toutes les apps (`vitrine/donnees.json`), posées dans le modèle.
@MainActor
final class VitrineData {
    private let tree: [String: Any]
    private let images: URL?
    /// Les quatre dernières images des maquettes.
    private let pictures: URL
    private var ids: [String: UUID] = [:]
    private var read: [URL: CGImage] = [:]

    init?(_ path: String?, images: String?, lang: String) {
        guard let path, let raw = try? Data(contentsOf: URL(fileURLWithPath: path)),
              let all = try? JSONSerialization.jsonObject(with: raw) as? [String: Any], let t = all[lang] as? [String: Any] else { return nil }
        tree = t
        self.images = images.map { URL(fileURLWithPath: $0) }
        pictures = URL(fileURLWithPath: path).deletingLastPathComponent().appendingPathComponent("../../../docs/refonte-0.90/cristal/img").standardized
    }

    private var computers: [[String: Any]] { tree["ordinateurs"] as? [[String: Any]] ?? [] }
    func id(_ key: String) -> UUID {
        if let i = ids[key] { return i }
        let i = UUID()
        ids[key] = i
        return i
    }
    func name(_ key: String) -> String { computers.first { $0["id"] as? String == key }?["nom"] as? String ?? key }

    func image(_ file: String?) -> CGImage? {
        guard let file, let images else { return nil }
        // Les dernières images sont celles des maquettes ; les jaquettes, celles du banc.
        for url in [images.appendingPathComponent(file), pictures.appendingPathComponent(file)] {
            if let i = read[url] { return i }
            if let s = CGImageSourceCreateWithURL(url as CFURL, nil), let i = CGImageSourceCreateImageAtIndex(s, 0, nil) {
                read[url] = i
                return i
            }
        }
        return nil
    }

    func device(_ key: String) -> String { (tree["appareils"] as? [[String: Any]] ?? []).first { $0["id"] as? String == key }.flatMap { $0["name"] as? String } ?? key }
    var guests: [String] { ((tree["gens"] as? [String: Any])?["guests"] as? [String]) ?? ["Nadia", "Léo"] }
    func picture(_ key: String) -> CGImage? { image(computers.first { $0["id"] as? String == key }?["image"] as? String) }

    /// La grande image d'un titre.
    func game(_ key: String) -> CGImage? { ((tree["titres"] as? [String: [String: Any]])?[key]?["image"] as? String).flatMap { image($0) } }
    /// L'ordinateur de Sam, prêté.
    func lent(_ key: String) -> String { (tree["pret"] as? [String: Any])?[key] as? String ?? "" }
    func gameTitles(_ key: String) -> [GameTitle] { computers.first { $0["id"] as? String == key }.map(titles) ?? [] }
    func favourites(_ key: String) -> [String] { computers.first { $0["id"] as? String == key }?["favoris"] as? [String] ?? [] }

    func fill(_ app: AppModel) {
        app.demoMenu = nil
        #if os(macOS)
        app.demoLive = nil
        app.demoSearch = TitleSearch()
        #endif
        #if !os(tvOS)
        app.near.offering = false
        app.near.center.show()
        #endif
        let lists = tree["listes"] as? [String: String] ?? [:]
        app.demoLists = [:]
        app.demoHomeList = lists["maison"]
        var hosts: [Host] = [], date = Date()
        for c in computers {
            guard let key = c["id"] as? String else { continue }
            var h = Host(name: name(key), address: "192.0.2.\(hosts.count + 10)", consolePort: 9443, username: "vitrine")
            h.id = id(key)
            h.os = c["systeme"] as? String
            h.tint = c["teinte"] as? String
            h.lastSession = date
            h.wake = [WakeTarget(mac: "02:00:00:00:00:01", kind: "ethernet")]
            h.settings.apply(c["liste"] as? String == "studio" ? .bureau : .jeu)
            date -= 60
            if let l = c["liste"] as? String, l != "maison" { app.demoLists[h.id] = lists[l] ?? l }
            HomeScreen.demoLines[h.id] = c["affichage"] as? String
            hosts.append(h)
        }
        app.store.setDemo(hosts)
        for c in computers {
            guard let key = c["id"] as? String, let h = app.store.host(id(key)) else { continue }
            app.store.setDemoStatus(HostStatus(online: c["enLigne"] as? Bool ?? true, info: nil), for: h.id)
            app.store.setDemoWake(h.id, waking: false, unanswered: false)
            if let i = image(c["image"] as? String) { app.store.imagery.demoSet(i, for: h, source: .lastSession, thumbnail: image((c["image"] as? String).map { "v-" + $0 })) }
            app.titles.set(.titles(titles(c)), favorites: Set(c["favoris"] as? [String] ?? []), for: h.id)
        }
        app.accounts.setDemo(name: tree["personne"] as? String ?? "", email: tree["courriel"] as? String ?? "")
    }

    private func titles(_ c: [String: Any]) -> [GameTitle] {
        let all = tree["titres"] as? [String: [String: Any]] ?? [:], when = c["quand"] as? [String: String] ?? [:]
        return (c["titres"] as? [String] ?? []).compactMap { key in
            guard let t = all[key] else { return nil }
            func url(_ k: String) -> URL? { (t[k] as? String).flatMap { images?.appendingPathComponent($0) } }
            return GameTitle(id: key, name: t["nom"] as? String ?? key, origin: t["origine"] as? String ?? "", source: t["origineNom"] as? String ?? "",
                             isApp: t["app"] as? Bool ?? false, cover: url("jaquette"), art: url("image"), lastPlayed: when[key])
        }
    }

    func profile(_ p: Profile, _ app: AppModel) {
        guard var h = app.store.host(id("main")) else { return }
        h.settings.profile = p
        app.store.update(h)
    }

    func tint(_ t: KN.Tint, of key: String, _ app: AppModel) {
        guard var h = app.store.host(id(key)) else { return }
        h.tint = t.rawValue
        app.store.update(h)
    }
}
#endif
