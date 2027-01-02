// Les règles de la recherche (⌘K), sans écran ni réseau (essai : apps/macos/tests/recherche) :
// ce qui répond, dans quel ordre, et les derniers choix. Les mêmes que sous Windows
// (Palette.svelte) et sous Linux, à une différence près, voulue : les titres d'un ordinateur
// prêté, ou montrés à un invité, se voient sans s'ouvrir ; Windows ne les propose pas.

import Foundation

/// Une réponse possible.
struct Found: Identifiable, Equatable {
    enum Group: String { case recents, ordis, titres, reglages, actions }
    enum Action: String, CaseIterable { case installer, rejoindre, ecran, reglagesapp, compte }
    enum Act: Equatable {
        case computer(UUID), friend(UUID), console(UUID)
        case title(UUID, String)
        case setting(app: Bool, section: String, row: String)
        case action(Action)
    }

    let group: Group
    let act: Act
    let name: String
    var detail = ""
    /// Ce que fait Entrée : « Se connecter », « Réveiller »…
    var verb = ""
    /// D'autres mots qui y mènent.
    var words = ""
    /// Faux : se voit sans s'ouvrir (ordinateur prêté, titres montrés à un invité) ; `detail` dit pourquoi.
    var opens = true

    /// La même d'une ouverture à l'autre : les derniers choix s'en souviennent.
    var id: String {
        switch act {
        case let .computer(c): "pc:\(c.uuidString)"
        case let .friend(c): "am:\(c.uuidString)"
        case let .console(c): "ps:\(c.uuidString)"
        case let .title(c, t): "ti:\(c.uuidString):\(t)"
        case let .setting(app, s, r): "rg:\(app ? "app" : "pc"):\(s):\(r)"
        case let .action(a): "ac:\(a.rawValue)"
        }
    }
}

extension Found {
    /// Ce qu'on vise : la ligne, et ce qu'elle fait. « Emprunter » devenu « Demander à… » n'est plus le même choix.
    var aim: String { "\(id) \(verb)" }
}

/// Tout ce que la recherche connaît, prêt à être comparé.
struct FoundIndex {
    struct Section: Equatable { let group: Found.Group; var items: [Found] }
    let all: [Found]
    private let folded: [(name: String, rest: String)]

    init(_ all: [Found]) {
        self.all = all
        folded = all.map { (TitleSearch.plain($0.name), " " + TitleSearch.plain("\($0.detail) \($0.words)")) }
    }

    func sections(_ query: String, recents: [String]) -> [Section] {
        let words = Self.words(query)
        guard !words.isEmpty else {
            let last = Array(recents.compactMap { id in all.first { $0.id == id } }.prefix(4))
            func rest(_ g: Found.Group, _ n: Int) -> [Found] { Array(all.filter { $0.group == g && !last.contains($0) }.prefix(n)) }
            return [Section(group: .recents, items: last), Section(group: .ordis, items: rest(.ordis, 4)), Section(group: .actions, items: rest(.actions, 3))].filter { !$0.items.isEmpty }
        }
        let rated = all.indices.compactMap { i in Self.rate(folded[i], words).map { (n: $0, i: i) } }.sorted { ($0.n, $0.i) < ($1.n, $1.i) }
        var seen: Set<String> = [], out: [(n: Int, section: Section)] = []
        for (n, i) in rated {
            let x = all[i]
            // Le même jeu sur plusieurs ordinateurs : une ligne, sauf si l'on tape son nom.
            if x.group == .titres {
                if seen.contains(folded[i].name), seen.count > 1, n > 0 { continue }
                seen.insert(folded[i].name)
            }
            if let g = out.firstIndex(where: { $0.section.group == x.group }) { out[g].section.items.append(x) } else { out.append((n, Section(group: x.group, items: [x]))) }
        }
        return out.enumerated().sorted { ($0.element.n, $0.offset) < ($1.element.n, $1.offset) }.map { _, s in
            Section(group: s.section.group, items: Array(s.section.items.prefix(s.section.group == .reglages ? 5 : 4)))
        }
    }

    private static func words(_ q: String) -> [String] { TitleSearch.plain(q).split(whereSeparator: \.isWhitespace).map(String.init) }

    /// Plus le mot est près du début du nom, mieux c'est ; nul : un mot manque.
    private static func rate(_ x: (name: String, rest: String), _ words: [String]) -> Int? {
        var sum = 0
        for w in words {
            if x.name.hasPrefix(w) { continue }
            if (" " + x.name).contains(" " + w) { sum += 1 } else if x.name.contains(w) { sum += 3 } else if x.rest.contains(" " + w) { sum += 4 }
            else if w.count > 2, x.rest.contains(w) { sum += 6 } else { return nil }
        }
        return sum
    }

    /// Le nom, coupé autour de ce qui a été tapé.
    static func cut(_ name: String, _ query: String) -> (String, String, String)? {
        let q = Array(TitleSearch.plain(query.trimmingCharacters(in: .whitespaces))), n = Array(TitleSearch.plain(name)), all = Array(name)
        guard !q.isEmpty, n.count == all.count, n.count >= q.count, let i = (0...(n.count - q.count)).first(where: { n[$0..<($0 + q.count)].elementsEqual(q) }) else { return nil }
        return (String(all[..<i]), String(all[i..<(i + q.count)]), String(all[(i + q.count)...]))
    }
}

/// Les derniers choix : sur ce Mac seulement, et sans aucun nom.
enum FoundRecents {
    static let key = "recentSearches"
    static func adding(_ id: String, to l: [String]) -> [String] { Array(([id] + l.filter { $0 != id }).prefix(6)) }
}

/// Les réglages que cet ordinateur n'a pas : la recherche les tait, comme sa page (`ComputerDesk.shows`).
struct SettingsFacts {
    var isMac = false, isWindows = true, upscales = true
    /// Sa Station connaît la connexion directe ; elle donne ses jeux et ses apps à cet appareil.
    var direct = true, titles = true
    /// Un autre ordinateur est connu ici ; l'un d'eux dort, et se réveille depuis celui-ci.
    var waker = true, sleeper = true
    /// Ce que sa page n'a pas trouvé, la dernière fois qu'elle a tout lu.
    var absent: Set<String> = []

    func shows(_ row: String) -> Bool {
        if absent.contains(row) { return false }
        switch row {
        case "clavauto": return false
        case "cmd": return !isMac
        case "gamma", "steam": return isWindows
        case "agrandir", "nettete": return upscales
        case "directe": return direct
        case "titres", "catalogue", "titresinv", "titrespret": return titles
        case "reveilpar": return waker
        case "essaireveil": return sleeper && !absent.contains("reveille")
        default: return true
        }
    }
}
