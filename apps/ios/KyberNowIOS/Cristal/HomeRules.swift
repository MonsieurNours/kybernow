// Ce que l'accueil et la scène décident, sans interface : essayé par
// tests/home-rules/run.sh.

import Foundation

enum HomeRules {
    /// L'accueil suit ses ordinateurs ; pendant une session, rien ne se redessine sur l'image.
    static func redraws(session: Bool, console: Bool) -> Bool { !session && !console }

    /// La rangée des titres. Sous la page d'un prêt (`page`), seulement si elle a des titres :
    /// prêté à quelqu'un, elle reste, inactive, avec sa raison ; rendu, elle s'ouvre tout de suite.
    static func showsTitles(available: Bool, page: Bool, lent: Bool, some: Bool) -> Bool { available && (!page && !lent || some) }

    /// Un ordinateur qu'iCloud publie. Déjà là, il garde l'accès d'ici, qui marche : celui d'iCloud, peut-être ancien,
    /// ne le remplace que si l'ordinateur refuse son mot de passe. Vrai : il est là.
    static func fromCloud<H>(known: H?, password: String?, refused: (H) -> Bool, add: (String) -> Void, renew: (H, String) -> Void) -> Bool {
        if let known {
            if let password, refused(known) { renew(known, password) }
            return true
        }
        guard let password else { return false }
        add(password)
        return true
    }

    /// Les titres se touchent : jamais ceux d'un ordinateur prêté ni d'un partage, qui se voient seulement.
    static func touchesTitles(allowed: Bool, lent: Bool) -> Bool { allowed && !lent }

    /// Un titre choisi ouvre une session : jamais à la place d'une autre, ni sur un ordinateur prêté.
    static func opensTitle(session: Bool, console: Bool, allowed: Bool, lent: Bool) -> Bool { !session && !console && allowed && !lent }

    /// Le titre gardé s'ouvre-t-il, l'ordinateur relu après son réveil ? Prêté
    /// entre-temps, non : l'ouvrir le reprendrait à la personne.
    static func opensKept(online: Bool, session: Bool, console: Bool, allowed: Bool, lent: Bool) -> Bool {
        online && opensTitle(session: session, console: console, allowed: allowed, lent: lent)
    }

    /// Un titre attend son ordinateur deux minutes au plus : aucune session ne s'ouvre seule bien après.
    static let patience: TimeInterval = 120
    static func forgets(since: Date, now: Date = Date()) -> Bool { now.timeIntervalSince(since) > patience }

    /// L'ordinateur montré. Celui que l'on regardait n'est plus là (une trouvaille
    /// qui quitte le réseau) : on reste à la même place de la suite, jamais au début.
    static func index<ID: Equatable>(_ items: [ID], selected: ID?, last: Int) -> Int {
        if let s = selected, let i = items.firstIndex(of: s) { return i }
        return selected == nil ? 0 : min(max(0, last), max(0, items.count - 1))
    }

    /// À l'accueil, comme on tient l'appareil ; une session ou une partie en décide
    /// seule (la manette à l'écran le couche). nil : ne rien changer.
    static func locksLandscape(session: Bool, console: Bool) -> Bool? { session || console ? nil : false }
}

/// Ce que la session dit du titre choisi. Avant l'image, seule la dernière étape
/// compte, et elle attend ; après, chacune se montre une fois.
struct TitleSteps {
    struct Step: Equatable { let text: String; let problem: Bool }
    private(set) var waiting: Step?
    private var shown: Step?

    /// nil : il est ouvert, il n'y a plus rien à dire.
    mutating func now(_ step: Step?) { waiting = step }
    /// L'étape à montrer maintenant.
    mutating func take(picture: Bool) -> Step? {
        guard picture, let s = waiting else { return nil }
        waiting = nil
        guard s != shown else { return nil }
        shown = s
        return s
    }
}

/// Où en est la personne, le temps d'une réponse (console réveillée, réglages
/// relus) : ailleurs, ou devant un autre ordinateur, rien ne s'ouvre tout seul.
struct HomePlace<Page: Equatable>: Equatable {
    let page: Page
    let selected: UUID?
    /// Une feuille, les réglages, un parcours : quelque chose couvre l'accueil.
    let covered: Bool
}

/// Dans l'image ou devant l'accueil, et à qui appartient le délai de sortie.
struct StageGate {
    /// On est dans l'image : ni bloc, ni accueil.
    private(set) var inside = false
    private var exits = 0

    mutating func entered() { inside = true }
    /// Une fin, une panne, « Annuler » : la page, avec sa raison et ses boutons, revient toujours.
    mutating func out() { inside = false }
    /// Une sortie commence ; le numéro rendu dit à son délai s'il compte encore.
    mutating func leaves() -> Int { inside = false; exits += 1; return exits }
    /// Une autre session a commencé : les délais d'avant ne comptent plus.
    mutating func begins() { exits += 1 }
    func current(_ exit: Int) -> Bool { exit == exits }
}
