// Les règles des jeux et des apps à l'accueil, sans écran ni réseau (essai :
// apps/macos/tests/titles) : ce qu'est une liste, la recherche, et ce que fait
// un clic sur un titre.

import Foundation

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
    /// La même liste, à voir sans l'ouvrir (ordinateur prêté en ce moment).
    func onlySeen(_ on: Bool) -> TitleList {
        var l = self
        if on { l.canLaunch = false }
        return l
    }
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

    /// Combien de temps un titre attend son ordinateur.
    static let patience: TimeInterval = 120

    /// `online` nul : pas encore de réponse, la connexion le dira.
    static func of(canLaunch: Bool, lent: Bool, online: Bool?, canWake: Bool) -> TitleChoice {
        if !canLaunch || lent { return .nothing }
        return online == false ? .keep(wake: canWake) : .open
    }

    /// Le titre gardé s'ouvre-t-il, maintenant que l'ordinateur répond ?
    static func opensKept(until: Date, now: Date, online: Bool, lent: Bool, busy: Bool) -> Bool { online && !lent && !busy && now < until }
}
