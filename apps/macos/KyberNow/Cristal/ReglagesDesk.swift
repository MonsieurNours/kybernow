// Ce que « Votre ordinateur » sait et ce qu'on lui demande. Des valeurs, sans
// vue : l'app les remplit depuis l'ordinateur (ReglagesVrai.swift), la vitrine
// avec les données communes. Les règles sont celles du cœur ; seuls les rangs
// de 1 à 5 (« Ce que ça change ») viennent des maquettes.

import KyberKit
import SwiftUI

/// Un texte des réglages.
func rg(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

enum RgSection: String, CaseIterable {
    case image, son, commandes, connexion, ecrans, veille, apps, invites, pret, videos, maj, fiche
    static let device: [RgSection] = [.image, .son, .commandes, .connexion]
    static let computer: [RgSection] = [.ecrans, .veille, .apps, .invites, .pret, .videos, .maj]
    var onComputer: Bool { Self.computer.contains(self) }
    var icon: KN.Icon {
        switch self {
        case .image: .image
        case .son: .sound
        case .commandes: .pad
        case .connexion: .route
        case .ecrans: .ecran
        case .veille: .power
        case .apps: .apps
        case .invites: .guests
        case .pret: .lend
        case .videos: .recordings
        case .maj: .update
        case .fiche: .info
        }
    }
    /// Les réglages de chaque rubrique, dans leur ordre : la page et la recherche.
    var lines: [String] {
        switch self {
        case .image: ["codec", "debit", "adaptatif", "couleurs", "transport", "def", "agrandir", "nettete", "hz", "sync", "vus", "garder"]
        case .son: ["voies", "micro", "camera"]
        case .commandes: ["menu", "clavauto", "souris", "stylet", "immersif", "cmd", "manette", "presse"]
        case .connexion: ["chemin", "directe", "invrelais", "reconnexion"]
        case .ecrans: ["virtuel", "jeudef", "hdrpc", "gamma", "sonpc", "qualite", "essai"]
        case .veille: ["reveil", "reveilpar", "reveille", "essaireveil", "eveille", "demarrer"]
        case .apps: ["ouvrir", "fermer", "saufbureau", "titres", "catalogue", "titresinv", "titrespret"]
        case .invites: ["partage", "parler"]
        case .pret: ["pretok", "duree", "steam", "permises", "prenom"]
        case .videos: ["enreg", "gardervid", "dossier"]
        case .maj: ["version", "canal", "relance"]
        case .fiche: []
        }
    }
}

struct ComputerDesk {
    /// L'appareil qui montre ces réglages.
    enum Device { case mac, phone, tablet, tv }
    enum Link: Int { case cable, wifi, relay }
    /// Pourquoi les réglages de l'ordinateur ne se changent pas d'ici.
    /// `lent` : ils se lisent, et l'ordinateur se reprend.
    enum Lock: Equatable { case offline, untrusted, lent(title: String, text: String), other(title: String, text: String), loading }

    struct Screen: Equatable { var width: Int, height: Int, hz: Int }
    struct LastSession { var when: String, median: Double, p95: Double?, chain: [Double]? }
    struct Helper: Identifiable { var id: String, name: String }

    // L'ordinateur
    var name: String
    var os: String
    var tint: KN.Tint = .spectre
    var alive = true
    var isMac = false
    var isWindows = true
    var gpu: String?
    var address = ""
    var fingerprint: String?
    var stationVersion: String?
    /// La version écrite dans le schéma ; nil : celle de l'app.
    var linkVersion: String?
    // Cet appareil
    var device = Device.mac
    #if !os(tvOS)
    /// Les réglages que seul cet appareil a, à la suite des autres.
    var more: (RgSection) -> [RgRow] = { _ in [] }
    /// Et avant ceux des commandes : le doigt et le clavier de l'écran.
    var first: [RgRow] = []
    #endif
    /// « Ouvrir le clavier tout seul » est allumé.
    var autoKeyboard = true
    var here = rg("thisDevice")
    var hereInline = rg("thisDeviceInline")
    var settings = ConnectionSettings()
    var screen: Screen
    var windowSize: (Int, Int) = (1720, 968)
    var link: Link = .wifi
    /// Ce que ce réseau a tenu au test (Mbit/s), et quand.
    var limit: Int?
    var limitDate: String?
    /// Formats impossibles ici, avec la raison.
    var refused: [String: String] = [:]
    var pyrowave = true
    var hdrShown = true
    /// À la télé : cet ordinateur sait recevoir la caméra d'un iPhone ou d'un iPad.
    var cameraShown = false
    /// L'ordinateur n'a pas d'écran virtuel : ses écrans restent tels quels.
    var noVirtual = false
    var hdrRefused: String?
    var padsRefused: String?
    var last: LastSession?
    var micHelp: String?
    /// La sortie du son de cet appareil ne tient pas ce choix.
    var soundNote: String?
    /// Ce que ce débit coûte ici (données mobiles).
    var rateNote: String?
    var immersiveDenied = false
    // L'ordinateur, par sa Station
    var json = RgJSON()
    var lock: Lock?
    var trusted = true
    var apps = RgJSON()
    var devices = RgJSON()
    var friends = RgJSON()
    var share = RgJSON()
    var recordings = RgJSON()
    /// Les jeux et les apps ; nil : cette Station ne les donne pas.
    var titles: RgTitles?
    /// Ce qui est en cours (« essai », « relance », « version »).
    var busy = ""
    /// Vitrine : l'agrandissement, coupé ou non, et sa netteté.
    var demoUpscale: (on: Bool, sharpness: Int)?
    /// Vitrine : la manette vue par les jeux (Auto, DualSense, Xbox).
    var demoPad: Int?
    /// L'appareil choisi dans « Applications ».
    var chosenDevice = ""
    var stationTask: String?
    var stationTaskFailed = false
    /// Redémarrer et mettre à jour, même sans les autres réglages (docs/droits.md).
    var canRestart = true
    var canUpdate = true
    /// Pourquoi l'un ou l'autre manque, quand la rubrique reste ouverte.
    var restartRefused: String?
    var release = StationRelease.none
    /// Ce que dit le cœur d'une version à installer de loin.
    var releaseNote: String?
    var wake: [Helper] = []
    var waking: (state: Wake, by: String?)?
    enum Wake: String { case repos, envoi, attente, rien, ligne }
    var borrower: (name: String, until: String?)?
    /// Ses autres ordinateurs qui peuvent le réveiller, et celui choisi.
    var wakers: [Helper] = []
    var wokenBy: String?
    /// Le choix attend le réveil de l'ordinateur : le cœur le dit.
    var wakerNote: String?
    var wakeArmed = true
    var canWake = false
    /// Ce que le cœur dit du réveil en cours, quand il en sait plus.
    var wakeText: String?
    /// Un autre ordinateur endormi, à réveiller depuis celui-ci.
    var sleeper: Helper?
    /// Connexion directe hors de chez soi (docs/connexion-directe.md).
    var direct = false
    /// Une Station d'avant : pas de réglage qui n'agirait pas.
    var directKnown = Available.everything
    /// Admin ne l'autorise pas encore, mais cet appareil de confiance peut le faire d'ici, d'un même geste.
    var directGrant = false
    /// L'allumer d'ici l'autorise, ou vient de l'autoriser, pour tous les appareils ajoutés.
    var directForAll = false
    var directAllowed = true
    var relayName = "share.kybernow.app"
    var padDriver = true
    /// Pendant une session : ce que les jeux peuvent utiliser de la manette, dit par le cœur.
    var padParts: [(name: String, works: Bool)] = []
    var launchDefaults = false
    var canShare = true
    var shareNote = String(localized: "Se partage depuis une session : ouvrez-la, puis « Partager » dans la barre.")
    var hostName = ""
    /// Une session est ouverte avec cet ordinateur.
    var inSession = false
    var freeSpace: String?
    /// Les vidéos en route vers cet appareil : ce qu'on en dit.
    var downloads: [String: String] = [:]
    var accessWords = rg("computerCard.accesNon")
    /// L'empreinte qu'un ordinateur réinstallé présente, à comparer.
    var presented: String?
    var pickDevice: (String) -> Void = { _ in }

    var edit: (@escaping (inout ConnectionSettings) -> Void) -> Void = { _ in }
    var put: (_ path: String, _ body: [String: Any], _ json: String, _ value: Any?) -> Void = { _, _, _, _ in }
    var act: (Act) -> Void = { _ in }

    enum Act {
        case profile(Profile), test, hdr(Bool), microphone(Bool), admin, trust, remove, rename(String), tint(KN.Tint), wake, stopWaking
        case tryScreen, restoreScreens, restart, update, check, tryWake(String)
        case shareStart, shareStop, shareCode, shareCopy, guest(String, String), guestRole(String, String), guestOut(String)
        case lend, takeBack, launch(device: String, [String: Any]?), friendSlots(String, [[String: Any]])
        case play(String), download(String), stopDownload(String), deleteRecording(String), folder(String), accessibility, wokenBy(String?), refresh(RgSection), open(RgSection)
        case titlesShow(Bool), titlesGuests(Int), titleShown(String, Bool), titleFavourite(String, Bool)
    }

    func t(_ key: String, _ more: [String: String] = [:]) -> String {
        rg(key, ["n": name, "moi": here, "lemoi": hereInline, "l": "\(screen.width)", "h": "\(screen.height)", "hz": "\(screen.hz)"].merging(more) { $1 })
    }

    // MARK: L'image que la session demandera

    struct Picture: Equatable {
        var width: Int, height: Int, hz: Int, window: Bool
        var codec: VideoCodec, mbps: Int, colours: Int, reliable: Bool
    }

    var wired: Bool { link == .cable }

    func mode(_ s: ConnectionSettings) -> (w: Int, h: Int, hz: Int, window: Bool) {
        switch s.display {
        case .custom: return (s.customWidth, s.customHeight, s.customRefresh, false)
        case .window: return (windowSize.0, windowSize.1, screen.hz, true)
        case .match, .physical:
            if s.limit4K, screen.width > 3840 { return (3840, Int((Double(screen.height) * 3840 / Double(screen.width)).rounded()), screen.hz, false) }
            return (screen.width, screen.height, screen.hz, false)
        }
    }

    func picture(_ s: ConnectionSettings) -> Picture {
        let m = mode(s)
        let pyro = s.codec == .pyrowave || (s.profile != nil && s.takesPyroWave && wired && pyrowave)
        let codec: VideoCodec = pyro ? .pyrowave : s.codec
        let deep = ConnectionSettings.decodes444(codec)
        // Un profil sans HDR demande le texte net : la règle des maquettes, que la vitrine montre.
        let plain = demoUpscale != nil && s.profile == .bureau
        let colours = !plain && s.hdr && hdrShown && hdrRefused == nil && codec != .h264 ? 2 : s.yuv444 && deep ? 1 : 0
        let mbps = pyro && s.profile != nil ? PyroWaveRules.mbps(width: m.w, height: m.h, refresh: m.hz, yuv444: colours == 1) : s.bitrate(width: m.w, height: m.h, refresh: m.hz)
        return Picture(width: m.w, height: m.h, hz: m.hz, window: m.window, codec: codec, mbps: mbps, colours: colours, reliable: s.transport == .reliable)
    }

    var picture: Picture { picture(settings) }
    /// Le profil suivi, ou celui dont on est parti.
    var base: Profile? { settings.profile ?? settings.profileBase }
    var changes: Int { settings.profile == nil ? max(1, settings.changes(from: settings.profileBase)) : 0 }

    func settings(for p: Profile) -> ConnectionSettings? {
        if p == .auto, settings.auto == nil { return nil }
        var s = settings
        s.apply(p)
        return s
    }

    /// Un réglage qui fait quitter le profil : « Personnalisé, à partir de Jeu ».
    func byHand(_ change: @escaping (inout ConnectionSettings) -> Void) {
        edit {
            if let p = $0.profile { ($0.profileBase, $0.profile) = (p, nil) }
            change(&$0)
            // Revenu aux valeurs du profil : ce n'est plus un écart.
            if let p = $0.profileBase, $0.changes(from: p) == 0 { $0.profile = p; $0.profileBase = nil }
        }
    }

    // MARK: Ce que ça change

    struct Effects { var sharp: Int, sharpText: Int, delay: Int, delayText: Int, rateText: Int, tooMuch: Bool }

    var effects: Effects {
        let c = picture
        let weight: Double = switch c.codec { case .h264: 0.65; case .av1: 1.25; case .pyrowave: 0.45; default: 1 }
        let bpp = Double(c.mbps) * 1e6 / Double(max(1, c.width * c.height * c.hz)) * weight
        var n = bpp < 0.018 ? 1 : bpp < 0.06 ? 2 : bpp < 0.3 ? 4 : 5
        let full = c.colours == 1
        if !full, n == 5 { n = 4 }
        if !full, n == 4, bpp < 0.17 { n = 3 }
        if full, n == 4 { n = 5 }
        if !c.window, Double(c.width * c.height) < Double(screen.width * screen.height) * 0.8 { n = max(1, n - 1) }
        let tooMuch = limit.map { c.mbps > $0 } ?? (c.codec == .pyrowave && !wired)
        var l = c.codec == .pyrowave ? 1 : 2, k = l - 1
        if c.reliable { (l, k) = (4, 3) } else if c.hz <= 60 { (l, k) = c.hz <= 30 ? (4, 5) : (3, 2) }
        if tooMuch { (l, k) = (5, 4) }
        return Effects(sharp: n, sharpText: n - 1, delay: l, delayText: k, rateText: c.mbps <= 40 ? 0 : c.mbps <= 120 ? 1 : c.mbps <= 300 ? 2 : 3, tooMuch: tooMuch)
    }

    // MARK: Les rubriques

    func lock(_ s: RgSection) -> Lock? {
        guard s.onComputer else { return nil }
        if s == .maj, lock != .offline, lock != .loading, canRestart || canUpdate { return nil }
        // Endormi, on le réveille d'ici.
        if s == .veille, lock == .offline { return nil }
        return lock
    }

    /// Prêté : la rubrique se lit, et garde ce qui ne change rien.
    var readOnly: Bool { if case .lent = lock { true } else { false } }

    /// Un réglage que cette Station, ce système ou cette version n'a pas.
    func shows(_ id: String) -> Bool {
        if device != .mac, ["menu", "immersif", "cmd", "vus"].contains(id) || device == .phone && id == "stylet" { return false }
        switch id {
        case "clavauto": return device != .mac
        case "agrandir", "nettete": return Available.sharpUpscale
        case "directe": return Available.directPath && directKnown
        case "titres", "catalogue", "titresinv", "titrespret": return titles != nil
        case "cmd": return !isMac
        case "gamma": return Available.everything ? isWindows : json.has("screen.hdr_desktop_gamma")
        case "demarrer": return json.has("startup.with_computer") || lock != nil
        case "reveille", "reveilpar": return json.has("waking") || lock != nil
        case "essaireveil": return !wake.isEmpty
        case "steam": return isWindows || Available.everything
        default: return true
        }
    }

    func asks(_ name: String) -> String { ShareText.wantsToJoin(name) }
    func lentWords(_ b: (name: String, until: String?)) -> String {
        let end = rg("pret.enPret", ["personne": b.name, "heure": b.until ?? ""])
        return b.until == nil ? LendText.lentTo(b.name) : end + "."
    }

    static func plain(_ s: String) -> String { s.lowercased().folding(options: .diacriticInsensitive, locale: nil).replacingOccurrences(of: "’", with: "'") }

    struct Hit: Identifiable { var id: String, section: RgSection, title: String, place: String }

    /// La recherche comprend aussi les mots des habitués (codec, vsync, Alt+Tab).
    func search(_ text: String) -> [Hit] {
        let q = Self.plain(text.trimmingCharacters(in: .whitespaces))
        guard !q.isEmpty else { return [] }
        var found: [(Int, Hit)] = []
        for s in RgSection.device + RgSection.computer {
            for id in s.lines where shows(id) {
                if let n = RgWords.rank(id, q) { found.append((n, Hit(id: id, section: s, title: rg("setting.\(id).label"), place: t("section.\(s.rawValue).title")))) }
            }
        }
        return found.enumerated().sorted { ($0.element.0, $0.offset) < ($1.element.0, $1.offset) }.prefix(11).map(\.element.1)
    }
}

/// Les mots d'un réglage : son nom, ses valeurs, ceux des habitués.
enum RgWords {
    static func values(_ id: String) -> [String] {
        var out: [String] = []
        while let v = Ecran.known("settings", "value.\(id).\(out.count)") { out.append(v) }
        return out
    }
    static func rank(_ id: String, _ q: String) -> Int? {
        let title = ComputerDesk.plain(rg("setting.\(id).label"))
        if title.hasPrefix(q) { return 0 }
        if title.contains(q) { return 1 }
        let words = " " + ComputerDesk.plain((Ecran.known("settings", "searchWords.\(id)") ?? "") + " " + values(id).joined(separator: " "))
        if words.contains(" " + q.replacingOccurrences(of: "+", with: " ")) { return 2 }
        return ComputerDesk.plain(Ecran.known("settings", "setting.\(id).help") ?? "").contains(q) ? 3 : nil
    }
}

extension ConnectionSettings {
    var pyroRate: Bool { codec == .pyrowave }
}

/// Où la vitrine photographie une page : à tant de points, ou une ligne à 90 points du haut.
enum RgScroll: Equatable { case by(CGFloat), row(String) }
