// Règles de session sans interface, communes à l'iPhone, l'iPad et l'Apple
// TV (le fichier est aussi compilé dans l'app tvOS) : quand la veille est
// retenue, quand la perte du premier plan relâche tout, quand Retour et la
// combinaison de la manette ouvrent le menu. Vérifiées sans simulateur par
// `apps/ios/tests/session-rules/run.sh`.

import Foundation
#if canImport(UIKit)
import UIKit
#endif

/// Les étapes d'une session d'ordinateur, vues par ces règles (le `Phase`
/// de chaque `SessionController` s'y ramène).
enum SessionStep: Equatable {
    case preparing, connecting, starting, streaming, reconnecting, ending, ended, failed
}

/// « Le réseau ralentit » : le débit visé reste sous les deux tiers de celui voulu depuis
/// trois secondes, et c'est le réseau. Dit une fois toutes les dix minutes, si rien d'autre ne se lit.
struct WeakNetwork {
    private var since: Date?
    private(set) var told = Date.distantPast

    mutating func tells(wanted: Double, aimed: Double, byNetwork: Bool, free: Bool, now: Date = Date()) -> Bool {
        guard byNetwork, wanted > 0, aimed < 0.67 * wanted else { since = nil; return false }
        let from = since ?? now
        since = from
        guard now.timeIntervalSince(from) >= 3, now.timeIntervalSince(told) > 600, free else { return false }
        told = now
        return true
    }
}

enum SessionRules {
    /// Ce que la session change de son ordinateur, posé sur celui de la liste tel
    /// qu'il est maintenant : un nom, une couleur ou un profil changés entre-temps
    /// dans les réglages ne sont pas écrasés. nil : il a été retiré.
    static func committed<Computer>(_ change: (inout Computer) -> Void, on kept: Computer?) -> Computer? {
        guard var next = kept else { return nil }
        change(&next)
        return next
    }

    /// L'appareil ne se met pas en veille de la préparation à la fin, reconnexion
    /// comprise : l'image ne passe ni par `AVPlayer` ni par une vidéo du système,
    /// rien d'autre ne retient la veille (spectateur, manette, vidéo sur le PC).
    static func keepsAwake(_ stage: SessionStep) -> Bool {
        switch stage {
        case .preparing, .connecting, .starting, .streaming, .reconnecting: true
        case .ending, .ended, .failed: false
        }
    }

    /// Perdre le premier plan relâche tout sur l'ordinateur et plafonne le débit
    /// à toute étape vivante, pas seulement pendant l'image (verrouillage pendant
    /// « Reconnexion… » ou juste avant la première image).
    static func reactsToBackground(_ stage: SessionStep) -> Bool {
        keepsAwake(stage)
    }

    /// Apple TV : Retour et la combinaison de la manette ouvrent le menu pendant
    /// l'image et pendant la reconnexion (le menu a « Se déconnecter » : sans lui,
    /// rien ne sortait d'une reconnexion à un PC éteint).
    static func opensMenu(_ stage: SessionStep) -> Bool {
        stage == .streaming || stage == .reconnecting
    }

    /// iPhone et iPad : une fenêtre de l'app devant l'image (le tiroir, la liste
    /// des raccourcis, les réglages) garde pour elle le clavier, la souris et
    /// la manette ; rien n'agit derrière. Sur un écran externe, le tiroir reste
    /// sur l'iPhone et ne couvre pas l'image.
    static func keepsInputs(drawer: Bool, shortcuts: Bool, settings: Bool, external: Bool) -> Bool {
        shortcuts || settings || drawer && !external
    }

    /// Agrandissement (docs/agrandissement.md) : la personne vient de le rallumer
    /// elle-même, une coupure automatique s'efface. Un changement de profil
    /// n'y touche pas : `nil`, rien choisi.
    static func upscaleAgain(was: Bool?, now: Bool?) -> Bool { now == true && was != true }

    /// Partir pose une question quand cela arrête autre chose : un prêt à rendre,
    /// un enregistrement, des invités. Un invité part sans rien arrêter.
    static func asksBeforeLeaving(borrower: Bool, guest: Bool, recording: Bool, guests: Int) -> Bool {
        borrower || !guest && (recording || guests > 0)
    }

    /// « Vous êtes toujours là ? » ne compte comme lu que s'il se voit : ni app
    /// cachée, ni réglages ouverts par-dessus.
    static func confirmsIdle(background: Bool, settings: Bool) -> Bool { !background && !settings }

    /// HDR montré allumé : voulu, et vraiment dans l'image. Le temps que l'image
    /// reparte après l'avoir demandé, le choix se voit déjà.
    static let hdrPatience: TimeInterval = 8
    static func showsHDR(wanted: Bool, active: Bool, asked: Date?, now: Date = Date()) -> Bool {
        wanted && (active || asked.map { now.timeIntervalSince($0) < hdrPatience } == true)
    }

    /// La manette et la télécommande vont au jeu (Retour compris) seulement
    /// pendant l'image ; pendant la reconnexion, Retour revient à l'app.
    static func gameOwnsRemote(_ stage: SessionStep) -> Bool {
        stage == .streaming
    }
}

/// Les crans du débit : ronds, et de plus en plus larges.
enum BitrateSteps {
    static func next(from now: Int, by n: Int, in range: ClosedRange<Int>) -> Int {
        // En descendant, le cran est celui d'en dessous : 100 donne 95, pas 90.
        let at = n < 0 ? now - 1 : now
        let step = at < 20 ? 1 : at < 100 ? 5 : at < 300 ? 10 : 50
        let next = n < 0 ? (now - 1) / step * step : now / step * step + step
        return min(max(next, range.lowerBound), range.upperBound)
    }
}

/// Ce que l'app fait d'une session qui se termine. Le cœur annonce la fin deux
/// fois : « fin en cours », avec sa raison, puis « terminée ». La première décide.
enum SessionFate: Equatable {
    /// Voulue ici : retour à l'accueil.
    case leave
    /// Un invité ou un ami, sans aucune raison : l'accueil, et un avis bref.
    case stopped
    /// Subie : sa raison reste à l'écran.
    case fail(String)
    /// Un ordinateur prêté qui ne répond plus : « Revenir » est possible.
    case lost
    /// Admin, ou un autre appareil.
    case elsewhere

    /// nil : déjà dit, rien à faire.
    /// - Parameters:
    ///   - idle: fermée faute d'activité ; ni une panne, ni l'hôte.
    ///   - share: l'hôte a arrêté le partage ou retiré l'invité.
    ///   - lend: la fin du prêt, dite par l'hôte ou par l'ordinateur.
    ///   - reason: ce que le cœur ou le relais donne.
    ///   - visitor: invité ou ami ; personne ne lui « prend la main ».
    ///   - comesBack: l'ordinateur prêté l'est toujours.
    static func decide(_ stage: SessionStep, idle: String? = nil, share: String? = nil, lend: String? = nil, reason: String? = nil,
                       givingBack: Bool = false, visitor: Bool = false, comesBack: Bool = false) -> SessionFate? {
        switch stage {
        case .ending, .ended, .failed: return nil
        case .preparing, .connecting, .starting, .streaming, .reconnecting: break
        }
        if let said = [idle, share, lend, reason].lazy.compactMap({ $0 }).first(where: { !$0.isEmpty }) { return .fail(said) }
        if givingBack { return .leave }
        if comesBack { return .lost }
        return visitor ? .stopped : .elsewhere
    }
}

/// Qui retient la veille : chaque session (ordinateur, console) s'y inscrit ;
/// la veille revient quand plus aucune ne la tient.
struct WakeHolds {
    private var holders = Set<ObjectIdentifier>()

    /// `true` : au moins une session retient encore la veille.
    @discardableResult
    mutating func set(_ owner: ObjectIdentifier, _ on: Bool) -> Bool {
        if on { holders.insert(owner) } else { holders.remove(owner) }
        return !holders.isEmpty
    }

    var held: Bool { !holders.isEmpty }
}

#if canImport(UIKit)
/// La veille de l'iPhone, de l'iPad ou de l'Apple TV, retenue par les sessions.
@MainActor
enum SleepGuard {
    private static var holds = WakeHolds()

    static func hold(_ owner: AnyObject, _ on: Bool) {
        let held = holds.set(ObjectIdentifier(owner), on)
        if UIApplication.shared.isIdleTimerDisabled != held {
            UIApplication.shared.isIdleTimerDisabled = held
        }
    }
}
#endif
