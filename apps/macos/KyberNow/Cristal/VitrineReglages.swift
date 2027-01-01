#if DEBUG
// La vitrine des réglages : les vues de l'app, avec les valeurs des maquettes
// (docs/refonte-0.90/cristal/computer.js). Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

@MainActor
enum VitrineReglages {
    private static var fr: Bool { LanguageChoice.effective == "fr" }

    #if os(macOS)
    static func scene(_ id: String, _ d: VitrineData) -> VitrineScene? {
        id.hasPrefix("computer.") ? computer(String(id.dropFirst(9)), d) : app(String(id.dropFirst(9)))
    }
    #endif

    // MARK: Un ordinateur

    private static func base(_ key: String, _ d: VitrineData) -> ComputerDesk {
        let mac = key == "studio"
        var k = ComputerDesk(name: d.name(key), os: ["main": "Windows 11 Pro", "studio": "macOS 26", "attic": "Windows 10", "montage": "Windows 11 Pro"][key] ?? "", screen: .init(width: 2560, height: 1440, hz: 120))
        k.tint = key == "montage" ? .glacier : .spectre
        k.isMac = mac
        k.isWindows = !mac
        k.gpu = ["main": "GeForce RTX 3080", "studio": "Apple M2 Max", "attic": "Radeon RX 580", "montage": "GeForce RTX 4080"][key]
        k.address = ["main": "192.168.1.24:8080", "studio": "192.168.1.31:8080", "attic": "192.168.1.40:8080", "montage": "10.0.4.12:8080"][key] ?? ""
        k.fingerprint = "7F:3A 91:C4 2D:08 E6:5B"
        (k.stationVersion, k.linkVersion) = ("0.90", "0.90")
        if key != "montage" { k.refused["av1"] = mac ? k.t("formats.av1Mac") : rg("formats.av1Non") }
        k.pyrowave = key != "attic"
        if !k.pyrowave { k.refused["pyrowave"] = k.t("formats.pyroNon") }
        k.padDriver = key != "montage"
        k.demoUpscale = (true, 40)
        if key == "montage" { k.settings.apply(.bureau); k.settings.hdr = false }
        k.accessWords = rg("computerCard.acces")
        k.last = .init(when: fr ? "Hier, 42 min · exemple" : "Yesterday, 42 min · example", median: 8.9, p95: 14.2, chain: [0.6, 2.1, 0.3, 2.4, 1.3, 2.2])
        let app: (String, String) -> [String: Any] = { ["kind": "uri", "target": $0, "name": $1] }
        k.json = RgJSON([
            "screen": ["trigger": "apps", "on_mode_change": "follow", "hdr": "auto", "hdr_desktop_gamma": "2.2"], "sound": ["trigger": "apps", "quality": "hd"],
            "awake": ["session": true], "startup": ["with_computer": true], "waking": ["others": true, "computers": [Any]()],
            "share": ["enabled": true], "lend": ["enabled": true, "steam": false, "duration": 7200, "host_name": "Camille", "apps": [app("steam://open/bigpicture", "Steam"), app("playnite", "Playnite")]],
            "recordings": ["allowed": true, "keep_days": 30, "folder": ""], "update": ["channel": "stable", "available": false, "latest": "0.91"],
        ])
        k.hostName = "Camille"
        k.freeSpace = fr ? "412\u{A0}Go" : "412\u{A0}GB"
        let one: (String, String, String, [String: Any]?) -> [String: Any] = { id, shown, kind, launch in ["id": id, "shown": shown, "kind": kind, "launch": launch ?? NSNull()] }
        let steam: [String: Any] = ["kind": "uri", "target": "steam://open/bigpicture", "name": "Steam", "close_at_end": true, "skip_desktop": true, "can_close": true]
        k.devices = RgJSON(["devices": [one("laptop", rg("thisDevice"), "Mac", nil), one("tv", d.device("tv"), "Apple TV", steam), one("tablet", d.device("tablet"), "iPad", nil), one("phone", d.device("phone"), "iPhone", nil)]])
        k.launchDefaults = true
        k.friends = RgJSON(["friends": [["name": "Sam", "slots": [["days": [2], "start": "17:00", "end": "19:00"], ["days": [5], "start": "14:00", "end": "18:00"]]]]])
        k.recordings = RgJSON(["files": [["name": "0", "shown": fr ? "Hier, 21:14" : "Yesterday, 21:14", "detail": fr ? "42 min · 5,1\u{A0}Go" : "42 min · 5.1\u{A0}GB", "picture": "exemple-jeu"],
                                         ["name": "1", "shown": fr ? "20 décembre, 15:02" : "20 December, 15:02", "detail": fr ? "12 min · 1,4\u{A0}Go" : "12 min · 1.4\u{A0}GB", "picture": "exemple-pro"]]])
        k.shareNote = fr ? "Hors de chez vous, vous acceptez chaque invité avant qu’il entre." : "Away from home, you accept each guest before they come in."
        k.wakers = ["main", "studio"].filter { $0 != key }.map { .init(id: $0, name: d.name($0)) }
        let stars = d.favourites(key)
        k.titles = RgTitles(show: true, guests: 0, list: d.gameTitles(key).map { var g = $0; g.source = RgTitles.stores[g.origin] ?? g.source; return .init(title: g, initials: String($0.name.prefix(1)), favourite: stars.contains($0.id), shown: true) })
        k.sleeper = key == "main" || key == "studio" ? .init(id: "attic", name: d.name("attic")) : nil
        k.wake = [.init(id: key, name: k.name)]
        k.canWake = true
        return k
    }

    private static func hand(_ k: inout ComputerDesk, _ change: (inout ConnectionSettings) -> Void) {
        if let p = k.settings.profile { (k.settings.profileBase, k.settings.profile) = (p, nil) }
        change(&k.settings)
    }

    private static func rate(_ place: Double, _ top: Double) -> Int { max(5, Int((5 * pow(top / 5, place / 1000) / 5).rounded()) * 5) }

    /// Une rubrique, ses valeurs, et où sa page est défilée.
    struct Pose { var desk: ComputerDesk, section: RgSection, scroll: RgScroll, query: String }

    #if os(macOS)
    private static func computer(_ id: String, _ d: VitrineData) -> VitrineScene? {
        if id.hasPrefix("test") && id != "test.applique" || id == "grenier.test" { return test(id, d) }
        return pose(id, d).map { VitrineScene(view: AnyView(ShowComputer(desk: $0.desk, section: $0.section, scroll: $0.scroll, query: $0.query)), wait: 700) }
    }
    #endif

    /// `screen` : au téléphone, son écran, ses mots, et le relais d'office.
    static func pose(_ id: String, _ d: VitrineData, phone: Bool = false) -> Pose? {
        let key = id.hasPrefix("mac.") ? "studio" : id.hasPrefix("studio.") || id.hasPrefix("image.av1") ? "montage" : id.hasPrefix("eteint.") || id.hasPrefix("grenier.") ? "attic" : "main"
        var k = base(key, d), section = RgSection.image, scroll = RgScroll.by(0), query = ""
        k.settings.hdr = key != "montage"
        #if !os(tvOS)
        if phone { asPhone(&k) }
        #endif
        let now = { (k: ComputerDesk) in k.picture.mbps }
        switch id {
        case "image", "mac.image", "studio.image", "grenier.image": break
        case "image.2": scroll = .by(600)
        case "image.3": scroll = .by(1200)
        case "image.bas": scroll = .by(9999)
        case "image.bureau": k.settings.apply(.bureau); k.settings.hdr = false
        case "image.max": k.settings.apply(.max)
        case "image.perso", "image.perso2":
            let r = now(k); hand(&k) { $0.codec = .h264; $0.bitrateMbps = r }
            if id.hasSuffix("2") { k.settings.hdr = false }
        case "image.pyrowave", "image.relais", "image.relais.2":
            if id != "image.pyrowave" { k.link = .relay }
            // Au téléphone, déjà relié par le relais, la maquette garde le profil.
            if !phone || id == "image.pyrowave" { hand(&k) { $0.codec = .pyrowave; $0.bitrateMbps = PyroWaveRules.mbps(width: 2560, height: 1440, refresh: 120, yuv444: false); $0.pyrowaveRateFollows = true } }
            if id.hasSuffix(".2") { scroll = .row("debit") }
        case "image.debit": hand(&k) { $0.bitrateMbps = rate(800, 500) }
        case "image.faible": hand(&k) { $0.bitrateMbps = rate(10, 500) }
        case "image.exces": hand(&k) { $0.bitrateMbps = rate(950, 500) }; scroll = .row("debit")
        case "image.sur", "image.agrandi", "image.etire":
            k.settings.display = .custom; (k.settings.customWidth, k.settings.customHeight, k.settings.customRefresh) = (1920, 1080, 120)
            if id == "image.etire" { k.demoUpscale = (false, 40) }
            if id != "image.sur" { scroll = .row("agrandir") }
        case "image.fenetre", "image.fenetre.2", "image.fenetre.3":
            k.settings.display = .window
            if id.hasSuffix("2") { scroll = .row("def") } else if id.hasSuffix("3") { scroll = .row("agrandir") }
        case "image.agrandir": k.demoUpscale = (false, 40)
        case "image.fiable", "image.fiable.2":
            let r = now(k); hand(&k) { $0.yuv444 = true; $0.transport = .reliable; $0.bitrateMbps = r }; k.settings.hdr = false
            if id.hasSuffix("2") { scroll = .row("transport") }
        case "image.standard": let r = now(k); hand(&k) { $0.bitrateMbps = r }; k.settings.hdr = false
        case "image.cable": k.link = .cable; k.settings.apply(.max)
        case "image.30": k.settings.display = .custom; (k.settings.customWidth, k.settings.customHeight, k.settings.customRefresh) = (2560, 1440, 30)
        case "image.av1", "image.av1.2": let r = now(k); hand(&k) { $0.codec = .av1; $0.yuv444 = false; $0.bitrateMbps = r }; if id.hasSuffix("2") { scroll = .row("couleurs") }
        case "test.applique", "image.limite", "image.net":
            // Le profil Auto, son test gardé.
            k.settings.autoResult = #"{"at":1798000000,"network":"maison","codec":"hevc","yuv444":false,"width":2560,"height":1440,"refresh":120,"mbps":202,"mode_mbps":185,"reliable":false}"#
            (k.settings.profile, k.settings.codec, k.settings.bitrateMbps) = (.auto, .hevc, 202)
            (k.limit, k.limitDate) = (480, fr ? "28 décembre" : "28 December")
            if phone {
                k.settings.autoResult = #"{"at":1798000000,"network":"maison","codec":"hevc","yuv444":false,"width":2622,"height":1206,"refresh":120,"mbps":35,"mode_mbps":35,"reliable":true}"#
                (k.settings.bitrateMbps, k.settings.transport) = (35, .reliable)
                (k.limit, k.limitDate) = (90, fr ? "28 décembre · exemple" : "28 December · example")
            }
            if id == "image.limite" { scroll = .row("debit") }
            if id == "image.net" { hand(&k) { $0.bitrateMbps = rate(990, 500) } }
        case "apps.2": section = .apps; scroll = .by(500)
        case "apps.bas", "apps.toutes.bas": section = .apps; scroll = .by(9999); k.titles?.opened = id.contains("toutes")
        case "apps.toutes": section = .apps; scroll = .by(407); k.titles?.opened = true
        case "apps.cache": section = .apps; scroll = .by(167); k.titles?.list[0].shown = false
        case "son": section = .son
        case "son.camera": section = .son; k.settings.microphone = true
        case "commandes": section = .commandes
        case "commandes.2": section = .commandes; scroll = .by(500)
        case "commandes.bas", "studio.commandes": section = .commandes; scroll = .by(9999)
        case "commandes.pastille": section = .commandes; k.settings.menu = .button
        case "commandes.manette": section = .commandes; k.demoPad = 2; scroll = .row("manette")
        case "commandes.des-jeux": section = .commandes; k.settings.mouse = .game; k.settings.pen = .mouse; k.settings.immersive = .never
        case "commandes.du-bureau": section = .commandes; k.settings.mouse = .desktop; k.demoPad = 1
        case "connexion": section = .connexion
        case "connexion.bas": section = .connexion; scroll = .by(9999)
        case "connexion.directe": section = .connexion; k.direct = true
        case "ecrans", "mac.ecrans": section = .ecrans
        case "ecrans.bas": section = .ecrans; scroll = .by(9999)
        case "ecrans.toujours": section = .ecrans; k.json = k.json.setting("screen.trigger", "all")
        case "ecrans.jamais": section = .ecrans; k.json = k.json.setting("screen.trigger", "off")
        case "eteint.ecrans": section = .ecrans; k.isWindows = false; k.alive = false; k.lock = .offline; (k.canRestart, k.canUpdate) = (false, false); k.wake = []
        case "eteint.veille": section = .veille; k.alive = false; k.lock = .offline; (k.canRestart, k.canUpdate) = (false, false)
        case "veille": section = .veille
        case "veille.bas": section = .veille; scroll = .by(9999)
        case "veille.envoi": section = .veille; k.waking = (.attente, k.name)
        case "veille.part": section = .veille; k.waking = (.envoi, k.name)
        case "veille.rien": section = .veille; k.waking = (.rien, k.name)
        case "apps": section = .apps
        case "invites": section = .invites
        case "invites.partage", "invites.accepte", "invites.copie", "invites.role":
            section = .invites
            var list: [[String: Any]] = [["id": "a", "name": d.guests[0], "role": "player", "detail": fr ? "Mac · depuis 12 min" : "Mac · for 12 min"], ["id": "b", "name": d.guests[1], "role": "spectator", "detail": fr ? "Navigateur · depuis 3 min" : "Browser · for 3 min"]]
            if id == "invites.accepte" { list.append(["id": "c", "name": "Sam", "role": "spectator", "detail": fr ? "iPhone · hors de chez vous" : "iPhone · away from home"]) }
            else { list.insert(["id": "c", "name": "Sam", "role": "spectator", "pending": true, "detail": fr ? "iPhone · hors de chez vous" : "iPhone · away from home"], at: 0) }
            if id == "invites.copie" { k.busy = "copie" }
            k.share = RgJSON(["share": ["open": true, "code": "305718", "guests": list, "guests_speak": false]])
        case "pret": section = .pret
        case "pret.bas": section = .pret; scroll = .by(9999)
        case "pret.encours": section = .pret; k.borrower = ("Sam", fr ? "18 h" : "6 pm")
        case "pret.coupe": section = .pret; k.json = k.json.setting("lend.enabled", false)
        case "videos", "videos.vide", "videos.format":
            section = .videos
            if id == "videos.vide" { k.recordings = RgJSON() }
            if id == "videos.format" { hand(&k) { $0.codec = .pyrowave } }
        case "videos.bas": section = .videos; scroll = .by(9999)
        case "maj": section = .maj
        case "maj.cherche": section = .maj; k.busy = "version"
        case "maj.dispo": section = .maj; k.json = k.json.setting("update.available", true); k.release = .ready("0.91", away: false)
        case "maj.cours": section = .maj; k.stationTask = rg("stationUpdate.cours")
        case "maj.finie": section = .maj; k.stationVersion = "0.91"
        case "fiche": section = .fiche
        case "fiche.glacier": section = .fiche; k.tint = .glacier
        case "fiche.sansdroit": section = .fiche; k.lock = .untrusted; (k.canRestart, k.canUpdate) = (false, false); k.accessWords = rg("computerCard.accesNon")
        case "recherche": query = "codec"
        case "recherche.rien": query = "zzz"
        case "sansdroit": section = .ecrans; k.lock = .untrusted; (k.canRestart, k.canUpdate) = (false, false)
        default: return nil
        }
        // Un clic du banc a parfois fait défiler la page : la même place ici.
        if !phone, let y = places[id] { scroll = .by(y) }
        return Pose(desk: k, section: section, scroll: scroll, query: query)
    }

    #if !os(tvOS)
    private static func asPhone(_ k: inout ComputerDesk) {
        (k.device, k.here, k.hereInline) = (.phone, rg("thisPhone"), rg("thisPhoneInline"))
        k.screen = .init(width: 2622, height: 1206, hz: 120)
        k.link = .relay
        k.chosenDevice = "phone"
        k.first = [k.toggle("clavauto", true) { _ in }]
    }
    #endif

    private static let places: [String: CGFloat] = [
        "commandes.manette": 279, "image.30": 1299, "image.agrandir": 778, "image.cable": 98, "image.fenetre": 679, "image.fiable": 414, "image.relais": 160,
        "image.standard": 193, "image.sur": 679,
    ]

    #if os(macOS)
    private static func test(_ id: String, _ d: VitrineData) -> VitrineScene? {
        let page = ShowComputer(desk: testDesk(id, d), section: .image, scroll: .by(id.contains("cable") || id == "grenier.test" ? 98 : 0), query: "")
        return VitrineScene(view: AnyView(ZStack { page; AutoTestView(facts: testFacts(id, d), picture: d.picture("main")) { _ in }.knTheme(.spectre) }), wait: 900)
    }
    private static func testDesk(_ id: String, _ d: VitrineData) -> ComputerDesk {
        var k = base(id == "grenier.test" ? "attic" : "main", d)
        if id.contains("cable") || id == "grenier.test" { k.link = .cable }
        return k
    }
    #endif

    #if !os(tvOS)
    /// Le test du profil Auto, à une étape ou à sa proposition.
    static func testFacts(_ id: String, _ d: VitrineData, phone: Bool = false) -> AutoTestFacts {
        let cable = id.contains("cable") || id == "grenier.test", old = id == "grenier.test", key = old ? "attic" : "main"
        var k = base(key, d)
        if cable { k.link = .cable }
        if phone { asPhone(&k) }
        let screen = k.screen
        var f = AutoTestFacts(name: k.name)
        // La page derrière : celle d'« Image », le profil Auto encore à choisir.
        let step: Int? = ["test": 2, "test.cable.cours": 4, "test.cours": 4][id]
        let more = fr ? "\u{202F}" : ","
        let wifi = fr ? ["Wi-Fi", "4,8 ms, gigue 1,9 ms", "480 Mbit/s", "HEVC 4K : 240 images/s"] : ["Wi-Fi", "4.8 ms, jitter 1.9 ms", "480 Mbit/s", "HEVC 4K: 240 frames/s"]
        // Le réseau du téléphone, dans la maquette, est irrégulier.
        let loose = fr ? ["Wi-Fi", "24 ms, gigue 12 ms", "90 Mbit/s", "HEVC 4K : 240 images/s"] : ["Wi-Fi", "24 ms, jitter 12 ms", "90 Mbit/s", "HEVC 4K: 240 frames/s"]
        let wire = fr ? ["Câble", "1,1 ms, gigue 0,2 ms", "2\(more)350 Mbit/s", "PyroWave 4K : 180 images/s"] : ["Cable", "1.1 ms, jitter 0.2 ms", "2\(more)350 Mbit/s", "PyroWave 4K: 180 frames/s"]
        if let step {
            f.steps = (0..<5).map { i in AutoTestStep(key: "\(i)", title: k.t("test.etapes.\(i)"), state: i < step ? .done((cable ? wire : phone ? loose : wifi)[i]) : i == step ? .running : .waiting) }
        } else {
            let pyro = cable && !old, mbps = pyro ? PyroWaveRules.mbps(width: screen.width, height: screen.height, refresh: 120, yuv444: false) : cable ? 275 : phone ? 35 : 185, tient = cable ? "2\(more)350" : phone ? "90" : "480", firm = phone && !cable ? 1 : 0
            f.choices = [("codec", pyro ? "PyroWave" : "HEVC", k.t("test.pourquoi.codec.\(old ? "non" : pyro ? "pyrowave" : "hevc")")), ("def", "\(screen.width) × \(screen.height) · 120 Hz", rg("test.pourquoi.def")),
                         ("debit", RgRate.grouped(mbps) + " Mbit/s", rg("test.pourquoi.debit", ["x": tient])), ("couleurs", "HDR", rg("test.pourquoi.couleurs.0")),
                         ("transport", rg("value.transport.\(firm)"), rg("test.pourquoi.transport.\(firm)")), ("adaptatif", rg("yes"), rg("test.pourquoi.adaptatif"))].map { .init(id: $0.0, title: rg("setting.\($0.0).label"), value: $0.1, reason: $0.2) }
        }
        return f
    }
    #endif

    #if os(macOS)
    private struct ShowComputer: View {
        let desk: ComputerDesk
        let section: RgSection
        let scroll: RgScroll
        let query: String
        var body: some View {
            let groups = [(0, desk.here, RgSection.device), (1, desk.name, RgSection.computer)].map { i, t, l in
                RgNavGroup(id: i, title: t, computer: i == 1, items: l.map { .init(id: $0.rawValue, title: desk.t("section.\($0.rawValue).title"), icon: $0.icon, locked: desk.lock($0) != nil) })
            }
            RgShell(groups: groups, selection: section.rawValue, admin: {}, query: .constant(query), hits: desk.search(query), back: {}, go: { _ in }, aim: { _ in }, scrolled: scroll) {
                RgComputerHead(desk: desk, on: section == .fiche) {}
            } page: { _ in RgComputerPage(desk: desk, section: section) }
            .environment(\.rgStill, true)
            .knTheme(desk.tint)
        }
    }

    // MARK: L'app

    private static func app(_ id: String) -> VitrineScene? {
        var k = AppDesk(), section = RgAppSection.comptes, start = RgAppPage.Start(), query = ""
        k.accounts = [.init(id: "camille", name: "Camille", email: fr ? "camille@exemple.org" : "camille@example.org", relay: "share.kybernow.app"),
                      .init(id: "studio", name: "Studio Méridien", email: (fr ? "camille@meridien.exemple" : "camille@meridien.example") + ", " + rg("app.sso"), relay: "relais.exemple.org", tint: .glacier)]
        k.language = fr ? 0 : 1
        k.chip = "Apple M4 Pro"
        k.screen = "2560 × 1440 · 120 Hz · HDR"
        k.decoders = [.init(id: "HEVC", on: true, detail: rg("app.decodeL.0.1")), .init(id: "H.264", on: true, detail: rg("app.decodeOui")), .init(id: "AV1", on: true, detail: rg("app.decodeL.2.1")), .init(id: "PyroWave", on: true, detail: rg("app.decodeL.3.1"))]
        k.hdr = rg("app.auto")
        k.microphones = (0..<3).map { rg("value.quelmicro.\($0)") }
        k.keysLead = rg("app.avecT")
        k.keys = (0..<10).map { (rg("app.touches.\($0).0"), rg("app.touches.\($0).1")) }
        k.psn = [.init(id: "a", name: "Camille_K", detail: fr ? "2 consoles" : "2 consoles", paired: true), .init(id: "b", name: "Leo-du-salon", detail: "1 console", paired: true)]
        k.consoles = [.init(id: "a", name: fr ? "PS5 du salon" : "Living room PS5", detail: fr ? "PS5 · En veille" : "PS5 · Asleep", paired: true), .init(id: "b", name: fr ? "PS4 de la chambre" : "Bedroom PS4", detail: fr ? "PS4 · Allumée" : "PS4 · On", paired: false)]
        (k.version, k.system) = ("0.90", "macOS 26")
        switch id {
        case "comptes": break
        case "general": section = .general
        case "appareil": section = .appareil
        case "raccourcis": section = .raccourcis
        case "playstation": section = .playstation
        case "majapp": section = .majapp
        case "majapp.cherche": section = .majapp; k.searching = true
        case "apropos": section = .apropos
        case "comptes.relais": start.relay = .init()
        case "comptes.relais.faux": start.relay = .init(text: fr ? "pas une adresse" : "pas une adresse", line: rg("app.relaisF"), bad: true)
        case "comptes.relais.bon": start.relay = .init(text: "relais.exemple.org", line: rg("app.relaisV"), ready: true)
        case "comptes.sortir": start.signOut = "camille"
        case "manettes", "manettes.derive", "manettes.mesure", "manettes.tenu", "manettes.corrige", "manettes.usee":
            section = .manettes
            let state = { (l: String, x: Int) in Ecran.games("stickFix.battery", ["l": Ecran.games("controllers.\(l)"), "x": "\(x)"]) }, off = CGPoint(x: 0.14, y: -0.075)
            var s = PadsShot(lines: [.init(id: 0, name: "DualSense", detail: state("usb", 82), sony: true), .init(id: 1, name: "Xbox", detail: state("bluetooth", 47), sony: false)], chosen: 0, lean: .zero)
            (s.left.at, s.right.at) = (CGPoint(x: 0.01, y: 0.01), CGPoint(x: 0.01, y: 0.01))
            switch id {
            case "manettes.derive": s.left = .init(at: off, card: .drifts)
            case "manettes.mesure": s.left = .init(at: s.left.at, card: .measuring(done: 0.62, held: false))
            case "manettes.tenu": s.left = .init(at: CGPoint(x: 0.3, y: 0.22), card: .measuring(done: 0, held: true))
            case "manettes.corrige": s.left = .init(at: off, zone: 18)
            case "manettes.usee": s.left = .init(at: CGPoint(x: 0.47, y: -0.16), card: .worn)
            default: break
            }
            start.pads = s
        case "recherche": query = "langue"
        default: return nil
        }
        return VitrineScene(view: AnyView(ShowApp(desk: k, section: section, start: start, query: query)), wait: 600)
    }

    /// « Appareils acceptés », dans les réglages de l'app (docs/ecran-en-plus.md).
    static func accepted(_ list: [AppDesk.Accepted]) -> VitrineScene {
        var k = AppDesk()
        k.accepted = list
        k.chip = "Apple M4 Pro"
        k.screen = "2560 × 1440 · 120 Hz · HDR"
        k.microphones = (0..<3).map { rg("value.quelmicro.\($0)") }
        return VitrineScene(view: AnyView(ShowApp(desk: k, section: .appareil, start: .init(), query: "")), wait: 600)
    }

    private struct ShowApp: View {
        @Environment(\.colorScheme) private var scheme
        let desk: AppDesk
        let section: RgAppSection
        let start: RgAppPage.Start
        let query: String
        var body: some View {
            var k = desk
            k.appearance = scheme == .dark ? .dark : .light
            let now = k
            return RgShell(groups: [.init(id: 0, items: RgAppSection.allCases.map { .init(id: $0.rawValue, title: now.t("section.\($0.rawValue).title"), icon: $0.icon) })], selection: section.rawValue, admin: nil,
                           query: .constant(query), hits: now.search(query), back: {}, go: { _ in }, aim: { _ in }, scrolled: .by(0)) { RgAppHead() } page: { _ in RgAppPage(desk: now, section: section, start: start) }
                .environment(\.rgStill, true)
                .knTheme(.spectre)
        }
    }
    #endif
}
#endif
