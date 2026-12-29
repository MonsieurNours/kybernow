// Jeux et apps à l'accueil (docs/titres.md) : la liste de chaque ordinateur,
// gardée sur l'appareil, et ce que devient le titre choisi. Tout vient du cœur
// (`kn_titles`, `kybernow_core::titles::call_json`) ; ici, sa forme en Swift.
// Mac, iPhone, iPad et Apple TV.
//
//   Titles.open(dossier)                 une fois, au lancement
//   client.syncTitles(computer: id)      après chaque réponse de l'ordinateur
//   Titles.view(computer: id)            ce que montre l'accueil
//   SessionEngine.Params.title = id      ouvrir un titre
//   SessionEngine.openTitle(id)          la session déjà ouverte
//   SessionEngine.onTitle                ce qu'il devient
//   Titles.pause(vrai)                   rien n'est demandé (une partie sur une console)

import Foundation
@_implementationOnly import CKyberNow

/// Un jeu ou une app d'un ordinateur.
public struct HomeTitle: Identifiable, Equatable, Sendable {
    public let id: String
    public let name: String
    /// Un jeu : une jaquette en portrait. Sinon une app : une icône au centre.
    public let game: Bool
    /// `steam`, `epic`, `gog`, `ubisoft`, `app` ; et son nom à l'écran.
    public let source: String
    public let sourceText: String
    /// Son image sur l'appareil ; nulle : la jaquette dessinée (`initials`, `tint`).
    public let image: URL?
    /// L'image elle-même : titres d'un partage ou d'un prêt.
    public let data: Data?
    public let initials: String
    /// Une teinte parmi huit, la même dans toutes les apps.
    public let tint: Int
    public let favourite: Bool
    /// Montré à l'accueil (réglages).
    public let shown: Bool
    /// « Hier, 1 h 20 », « Pas encore ouvert d'ici ».
    public let when: String

    init?(_ o: [String: Any]) {
        guard let id = o["id"] as? String, let name = o["name"] as? String else { return nil }
        let drawn = o["drawn"] as? [String: Any]
        self.id = id
        self.name = name
        game = o["game"] as? Bool ?? false
        source = o["source"] as? String ?? "app"
        sourceText = o["source_text"] as? String ?? ""
        image = (o["path"] as? String).map { URL(fileURLWithPath: $0) }
        data = (o["data"] as? String).flatMap { Data(base64Encoded: $0) }
        initials = drawn?["initials"] as? String ?? String(name.prefix(1))
        tint = (drawn?["tint"] as? NSNumber)?.intValue ?? 0
        favourite = o["favourite"] as? Bool ?? false
        shown = o["shown"] as? Bool ?? true
        when = o["when"] as? String ?? ""
    }
}

/// Ce que montre l'accueil sous un ordinateur.
public struct HomeTitles: Equatable, Sendable {
    /// La rangée : absente (le bloc prend la place), en lecture, vide, ou prête.
    public enum Shelf: String, Sendable { case hidden, reading, empty, ready }

    public let shelf: Shelf
    /// « Jeux et apps », ou « Apps ».
    public let heading: String
    /// Choisir un titre l'ouvre ; faux pour un invité.
    public let canLaunch: Bool
    /// « Reprendre » : le dernier ouvert.
    public let resume: String?
    /// Le filtre de « Tout voir » ; vide : pas de filtre.
    public let sources: [Source]
    /// Dans l'ordre de l'accueil.
    public let titles: [HomeTitle]
    /// À dire sous « Tout voir » : des titres sont laissés de côté.
    public let note: String?

    public struct Source: Equatable, Sendable { public let key, text: String }

    init(_ o: [String: Any]) {
        let titles = (o["titles"] as? [[String: Any]] ?? []).compactMap(HomeTitle.init)
        shelf = (o["shelf"] as? String).flatMap(Shelf.init) ?? (titles.isEmpty ? .hidden : .ready)
        heading = o["heading"] as? String ?? ""
        canLaunch = o["can_launch"] as? Bool ?? false
        resume = o["resume"] as? String
        sources = (o["sources"] as? [[String: String]] ?? []).map { Source(key: $0["key"] ?? "", text: $0["text"] ?? "") }
        self.titles = titles
        note = o["note"] as? String
    }
}

/// Où en est le titre choisi (`SessionEngine.onTitle`).
public struct TitleProgress: Equatable, Sendable {
    let json: String

    /// Ce que l'app dit. `text` vide : rien (il est ouvert, on le voit).
    /// `problem` : il ne s'ouvrira pas tout seul. `waiting` : à garder jusqu'au suivant.
    public func said(title: String, computer: String) -> (text: String, problem: Bool, waiting: Bool) {
        let progress = (try? JSONSerialization.jsonObject(with: Data(json.utf8))) ?? [:]
        let o = (try? Titles.call(nil, "text", ["progress": progress, "title": title, "computer": computer])) as? [String: Any]
        return (o?["text"] as? String ?? "", o?["problem"] as? Bool ?? false, o?["waiting"] as? Bool ?? false)
    }
}

/// Un refus de la Station, ou un appel qui n'aboutit pas.
public struct TitlesError: Error, Equatable, Sendable {
    public let message: String
    /// `not_trusted`, `lent`, `station_too_old`, `other`…
    public let kind: String
}

public enum Titles {
    /// `computer` : l'identifiant que l'app donne à l'ordinateur. `directory` :
    /// un dossier privé de l'app, hors d'iCloud et des sauvegardes.
    public static func open(directory: URL) {
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        var url = directory
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? url.setResourceValues(values)
        _ = try? call(nil, "open", ["root": directory.path])
    }

    /// Ce que montre l'accueil, d'après la copie de l'appareil : même éteint,
    /// l'ordinateur garde ses titres.
    public static func view(computer: String) -> HomeTitles {
        HomeTitles((try? call(nil, "view", ["computer": computer].merging(clock) { a, _ in a })) as? [String: Any] ?? [:])
    }

    /// « Tout voir » : les identifiants trouvés. `source` nulle : toutes.
    public static func search(computer: String, _ query: String, source: String? = nil) -> [String] {
        (try? call(nil, "search", ["computer": computer, "query": query, "source": source ?? ""])) as? [String] ?? []
    }

    /// L'ordinateur est retiré de l'app : ses titres et leurs images partent.
    public static func forget(computer: String) {
        _ = try? call(nil, "forget", ["computer": computer])
    }

    /// Au lancement : efface ce qui reste d'ordinateurs que l'app n'a plus.
    public static func keepOnly(_ computers: [String]) {
        _ = try? call(nil, "keep_only", ["computers": computers])
    }

    /// Aucune liste ni image n'est demandée tant que c'est vrai. Une session
    /// d'un ordinateur le fait seule ; à l'app de le dire pour le reste.
    public static func pause(_ on: Bool) {
        _ = try? call(nil, "pause", ["on": on])
    }

    static var clock: [String: Any] {
        ["now": Int(Date().timeIntervalSince1970), "utc_offset": TimeZone.current.secondsFromGMT()]
    }

    @discardableResult
    static func call(_ console: OpaquePointer?, _ name: String, _ fields: [String: Any] = [:]) throws -> Any? {
        let data = try JSONSerialization.data(withJSONObject: fields.merging(["call": name]) { _, n in n })
        let answer = Core.take(kn_titles(console, String(decoding: data, as: UTF8.self))) ?? "{}"
        let o = (try? JSONSerialization.jsonObject(with: Data(answer.utf8))) as? [String: Any] ?? [:]
        guard (o["code"] as? NSNumber)?.intValue == 0 else {
            throw TitlesError(message: o["error"] as? String ?? "", kind: o["kind"] as? String ?? "other")
        }
        return o["value"].flatMap { $0 is NSNull ? nil : $0 }
    }
}

extension LendTarget {
    /// Les apps que l'hôte prête à cet ami. Compte comme un essai de connexion :
    /// une fois par ouverture de la carte.
    public func titles(login: String, password: String) async throws -> HomeTitles {
        try await ConsoleClient(host: host, port: port, username: "", password: "", fingerprint: fingerprint, relay: routeJSON.flatMap(RelayRoute.init(json:)))
            .lentTitles(login: login, password: password)
    }
}

/// « Titres que voient les invités ».
public enum TitlesGuests: String, CaseIterable, Sendable { case none, favourites, home }

/// Les réglages des titres, pour un appareil de confiance : tous, cachés compris.
public struct TitlesSettings: Equatable, Sendable {
    /// « Montrer les titres sur l'accueil ».
    public let show: Bool
    public let guests: TitlesGuests
    /// Combien sont montrés.
    public let shown: Int
    public let titles: [HomeTitle]
    /// Ce que la liste ne montre pas, et pourquoi (trop de titres, disque externe).
    public let notes: [String]

    init(_ o: [String: Any]) {
        let list = o["list"] as? [String: Any] ?? [:]
        show = list["show"] as? Bool ?? true
        guests = (o["guests"] as? String).flatMap(TitlesGuests.init) ?? .none
        shown = (o["shown"] as? NSNumber)?.intValue ?? 0
        notes = o["notes"] as? [String] ?? []
        titles = (list["titles"] as? [[String: Any]] ?? []).compactMap(HomeTitle.init)
    }
}

extension ConsoleClient {
    /// Relit la liste si elle a changé, puis les images qui manquent. Vrai : à
    /// redessiner (`Titles.view`).
    public func syncTitles(computer: String) async throws -> Bool {
        try await call { try Titles.call($0, "sync", ["computer": computer]) as? String != "same" }
    }

    /// Met un titre dans les favoris, ou l'en retire.
    public func setFavourite(computer: String, title: String, _ on: Bool) async throws -> HomeTitles {
        try await call {
            HomeTitles(try Titles.call($0, "favourite", ["computer": computer, "id": title, "on": on].merging(Titles.clock) { a, _ in a }) as? [String: Any] ?? [:])
        }
    }

    public func titlesSettings() async throws -> TitlesSettings { try await settings([:]) }
    public func setTitlesShown(_ on: Bool) async throws -> TitlesSettings { try await settings(["show": on]) }
    public func setTitlesGuests(_ guests: TitlesGuests) async throws -> TitlesSettings { try await settings(["guests": guests.rawValue]) }
    /// Montre ou cache un titre à l'accueil, pour tous.
    public func setTitle(_ id: String, shown: Bool) async throws -> TitlesSettings { try await settings(["id": id, "shown": shown]) }

    private func settings(_ change: [String: any Sendable]) async throws -> TitlesSettings {
        try await call { TitlesSettings(try Titles.call($0, "settings", change) as? [String: Any] ?? [:]) }
    }

    /// Les titres que l'hôte d'un partage laisse voir (`canLaunch` faux).
    public func guestTitles(guest: String, secret: String) async throws -> HomeTitles {
        try await call { HomeTitles(try Titles.call($0, "guest", ["guest": guest, "secret": secret]) as? [String: Any] ?? [:]) }
    }

    /// Les apps que l'hôte prête à cet ami ; l'une d'elles peut accompagner la demande.
    public func lentTitles(login: String, password: String) async throws -> HomeTitles {
        try await call { HomeTitles(try Titles.call($0, "lend", ["login": login, "password": password]) as? [String: Any] ?? [:]) }
    }
}
