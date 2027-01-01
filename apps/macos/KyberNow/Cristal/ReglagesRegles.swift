// Les règles des réglages de l'ordinateur, sans vue ni réseau : ce qui s'ouvre
// d'après les droits que dit la Station (docs/droits.md), ce qu'une mise à jour
// permet, un changement montré avant sa réponse. Essai : tests/settings.

import Foundation

/// Un objet JSON de la Station, lu par chemin (« screen.trigger »).
struct RgJSON: Equatable {
    var root: NSDictionary = [:]
    init(_ d: [String: Any] = [:]) { root = d as NSDictionary }
    init(text: String) { self.init(data: Data(text.utf8)) }
    init(data: Data) { root = (try? JSONSerialization.jsonObject(with: data)) as? NSDictionary ?? [:] }
    func any(_ path: String) -> Any? {
        var v: Any? = root
        for k in path.split(separator: ".") { v = (v as? NSDictionary)?[String(k)] }
        return v is NSNull ? nil : v
    }
    func has(_ path: String) -> Bool { any(path) != nil }
    func text(_ path: String) -> String? { any(path) as? String }
    func bool(_ path: String) -> Bool? { (any(path) as? NSNumber)?.boolValue }
    func int(_ path: String) -> Int? { (any(path) as? NSNumber)?.intValue }
    func list(_ path: String) -> [RgJSON] { (any(path) as? [NSDictionary] ?? []).map { var j = RgJSON(); j.root = $0; return j } }
    /// La même, avec cette valeur (un changement montré avant la réponse).
    func setting(_ path: String, _ value: Any?) -> RgJSON {
        func put(_ d: NSDictionary, _ keys: ArraySlice<Substring>) -> NSDictionary {
            let m = d.mutableCopy() as! NSMutableDictionary, k = String(keys.first!)
            m[k] = keys.count == 1 ? value ?? NSNull() : put(m[k] as? NSDictionary ?? [:], keys.dropFirst())
            return m
        }
        var j = self
        j.root = put(root, path.split(separator: ".")[...])
        return j
    }
}

/// Ce que la Station a dit, et par-dessus, chaque changement qui attend sa
/// réponse. Refusé, un changement s'en va seul : les autres restent.
struct RgChanges {
    /// Ce que la Station a confirmé.
    private(set) var known = RgJSON()
    private var waiting: [(turn: Int, place: String, value: Any?)] = []
    private var settled: [String: Int] = [:]
    /// Le dernier changement demandé.
    private(set) var turn = 0

    var shown: RgJSON { waiting.reduce(known) { $1.place.isEmpty ? $0 : $0.setting($1.place, $1.value) } }
    var isWaiting: Bool { !waiting.isEmpty }

    mutating func begin(_ place: String, _ value: Any?) -> Int {
        turn += 1
        waiting.append((turn, place, value))
        return turn
    }

    mutating func accepted(_ t: Int) {
        guard let i = waiting.firstIndex(where: { $0.turn == t }) else { return }
        let c = waiting.remove(at: i)
        guard !c.place.isEmpty, settled[c.place] ?? 0 < t else { return }
        settled[c.place] = t
        known = known.setting(c.place, c.value)
    }

    mutating func refused(_ t: Int) { waiting.removeAll { $0.turn == t } }

    /// Une lecture complète ; commencée avant un changement plus récent, elle ne
    /// le connaît pas : on attend la suivante.
    mutating func read(_ j: RgJSON, since t: Int) { if t == turn { known = j } }
}

/// Ce que cet appareil peut faire sur l'ordinateur (`access`, docs/droits.md).
enum StationGate: Equatable {
    case open
    /// Prêté : tout se lit, rien ne se change, sauf reprendre l'ordinateur.
    case lent
    case untrusted, invited, tooOld
    case offline, loading
    /// La Station n'a pas pu être lue.
    case failed(String)

    /// `settings` : `ComputerRights.settings` ; nil, pas encore lu.
    static func of(alive: Bool, settings: String?, read: Bool, failed: String?) -> StationGate {
        guard alive else { return .offline }
        switch settings {
        case "not_trusted": return .untrusted
        case "invited": return .invited
        case "station_too_old": return .tooOld
        case "open" where read: return .open
        case "lent" where read: return .lent
        default: return failed.map(StationGate.failed) ?? .loading
        }
    }

    var isReadable: Bool { self == .open || self == .lent }
}

/// Une version plus récente de la Station, et ce qu'on peut en faire d'ici.
enum StationRelease: Equatable {
    case none
    /// « Mettre à jour » ; `away` : personne n'est devant l'ordinateur, on
    /// prévient qu'il ne répondra plus pendant ce temps.
    case ready(String, away: Bool)
    /// Avec l'installateur, sur l'ordinateur.
    case setup(String)
    /// Ce droit manque, ou manque par ce chemin.
    case forbidden(String)
    /// Publiée, mais son paquet ne s'installe pas d'ici.
    case blocked(String)

    static func of(available: Bool, version: String?, installable: Bool, requiresSetup: Bool, mayUpdate: Bool, away: Bool) -> StationRelease {
        guard available, let version, !version.isEmpty else { return .none }
        if requiresSetup { return .setup(version) }
        guard installable else { return .blocked(version) }
        return mayUpdate ? .ready(version, away: away) : .forbidden(version)
    }
}

/// Ce qu'on ouvre d'une vidéo reçue : un `.mp4`, et rien d'autre. Son nom vient
/// de l'ordinateur ; son contenu aussi.
enum ReceivedVideo {
    /// Un nom de fichier seul, sans dossier, visible, en `.mp4`.
    static func name(_ n: String) -> Bool {
        !n.hasPrefix(".") && !n.contains("/") && !n.contains(":") && !n.contains("\0") && (n as NSString).pathExtension.lowercased() == "mp4"
            && !n.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) || (0x202A...0x202E).contains($0.value) || (0x2066...0x2069).contains($0.value) }
    }

    /// Les premiers octets d'un MP4 : une boîte `ftyp`.
    static func content(_ head: Data) -> Bool { head.count >= 8 && head.dropFirst(4).prefix(4).elementsEqual("ftyp".utf8) }

    static func opens(_ file: URL) -> Bool {
        guard name(file.lastPathComponent), (try? file.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true, let f = try? FileHandle(forReadingFrom: file) else { return false }
        defer { try? f.close() }
        return content((try? f.read(upToCount: 12)) ?? Data())
    }
}

/// Au-delà de la fin, rien plutôt qu'un arrêt.
extension Array { subscript(safe i: Int) -> Element? { indices.contains(i) ? self[i] : nil } }
