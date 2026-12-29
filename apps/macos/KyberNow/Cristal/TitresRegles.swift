// Les règles des jeux et des apps à l'accueil, sans écran ni réseau (essai :
// apps/macos/tests/titles) : ce qu'est une liste, la recherche, et ce que fait
// un clic sur un titre.

import Foundation

struct GameTitle: Identifiable, Equatable {
    let id: String
    let name: String
    /// `steam`, `epic`, `gog`, `ubisoft` ou `app` ; `source` : son nom affiché.
    let origin: String
    var source: String
    let isApp: Bool
    /// La jaquette (un carré pour une app), et l'image large d'un jeu (maquettes seulement).
    let cover: URL?
    let art: URL?
    /// « Hier, 1 h 20 » ; nul : jamais ouvert d'ici.
    var lastPlayed: String?
    /// La jaquette elle-même : les apps d'un prêt.
    var data: Data?
    /// Sans image : ses initiales, sur une des huit teintes.
    var initials = ""
    var hue = 0
}

/// Une liste prête à montrer.
struct TitleList: Equatable {
    struct Source: Equatable { let key, text: String }
    /// « Jeux et apps », ou « Apps ».
    var heading: String
    /// Choisir un titre l'ouvre ; faux pour un invité, qui les voit seulement.
    var canLaunch = true
    /// Les titres d'un ami : il les ouvre, sans favoris à lui.
    var lent = false
    var canStar: Bool { canLaunch && !lent }
    /// Celui que l'on reprend ; nul : rien n'a encore été ouvert.
    var resume: GameTitle?
    /// Tous, dans l'ordre de l'accueil.
    var titles: [GameTitle]
    var favorites: Set<String> = []
    /// Le filtre de « Tout voir » ; vide : pas de filtre.
    var sources: [Source] = []
    /// Des titres sont laissés de côté.
    var note: String?

    /// Ceux de la rangée, après celui que l'on reprend.
    var others: [GameTitle] { titles.filter { $0.id != resume?.id } }
}

/// Ce que l'on cherche, le temps que la surface est ouverte.
struct TitleSearch: Equatable {
    var words = ""
    /// Vide : toutes les origines.
    var source = ""

    func found(_ l: TitleList) -> [GameTitle] {
        let all = Self.plain(words).split(separator: " ")
        return l.titles.filter { t in
            guard source.isEmpty || t.origin == source else { return false }
            let text = Self.plain("\(t.name) \(t.source)")
            return all.allSatisfy { text.contains($0) }
        }
    }

    /// Sans accents ni majuscules.
    static func plain(_ s: String) -> String { s.folding(options: [.diacriticInsensitive, .caseInsensitive, .widthInsensitive], locale: nil) }
}

/// Ce que fait un clic sur un titre.
enum TitleChoice: Equatable {
    /// Rien : un invité regarde, et ouvrir un ordinateur prêté le reprendrait à la personne.
    case nothing
    /// La session s'ouvre avec lui.
    case open
    /// L'ordinateur dort : le titre est gardé, et l'ordinateur réveillé s'il peut l'être.
    case keep(wake: Bool)

    /// `online` nul : pas encore de réponse, la connexion le dira.
    static func of(canLaunch: Bool, lent: Bool, online: Bool?, canWake: Bool) -> TitleChoice {
        if !canLaunch || lent { return .nothing }
        return online == false ? .keep(wake: canWake) : .open
    }

    /// Le titre gardé s'ouvre-t-il, maintenant que l'ordinateur répond ?
    static func opensKept(until: Date, now: Date, online: Bool, lent: Bool, busy: Bool) -> Bool { online && !lent && !busy && now < until }
}
