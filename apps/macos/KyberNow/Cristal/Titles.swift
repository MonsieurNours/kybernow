// Les jeux et les apps d'un ordinateur, à l'accueil (docs/refonte-0.90/
// FONCTIONS.md, fonction 3). La Station ne les donne pas encore : `Available.titles`
// garde la rangée invisible, et ce modèle ne reçoit que les données de la vitrine.

import Foundation

struct GameTitle: Identifiable, Equatable {
    let id: String
    let name: String
    /// `steam`, `epic`, `gog`, `ubisoft` ou `app` ; `source` : son nom affiché.
    let origin: String
    var source: String
    let isApp: Bool
    /// La jaquette (un carré pour une app), et l'image large d'un jeu.
    let cover: URL?
    let art: URL?
    /// « Hier, 1 h 20 ».
    var lastPlayed: String?
}

@MainActor
final class TitleStore: ObservableObject {
    enum Shelf: Equatable {
        case reading
        /// Du plus récent au plus ancien.
        case titles([GameTitle])

        /// La jaquette du titre de ce nom.
        func cover(named n: String) -> URL? {
            guard case let .titles(l) = self else { return nil }
            return l.first { $0.name.caseInsensitiveCompare(n) == .orderedSame }?.cover
        }
    }

    @Published private(set) var shelves: [UUID: Shelf] = [:]
    @Published private(set) var favorites: [UUID: Set<String>] = [:]

    func set(_ shelf: Shelf?, favorites f: Set<String> = [], for id: UUID) {
        shelves[id] = shelf
        favorites[id] = f
    }

    #if DEBUG
    /// Vitrine : aucune rangée de titres, comme dans l'app aujourd'hui.
    func forget() { shelves = [:] }
    #endif

    func isFavorite(_ title: GameTitle, of id: UUID) -> Bool { favorites[id]?.contains(title.id) == true }

    func toggleFavorite(_ title: GameTitle, of id: UUID) {
        if favorites[id]?.remove(title.id) == nil { favorites[id, default: []].insert(title.id) }
    }

    /// Celui que l'on reprend, puis les favoris, puis les plus récents.
    func ordered(_ id: UUID) -> [GameTitle] {
        guard case let .titles(all)? = shelves[id], let first = all.first else { return [] }
        let rest = all.dropFirst()
        return [first] + rest.filter { isFavorite($0, of: id) } + rest.filter { !isFavorite($0, of: id) }
    }
}
