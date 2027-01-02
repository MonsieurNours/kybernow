// Les règles des premiers pas, sans écran ni réseau (essai : apps/macos/tests/journey).

import KyberKit
import SwiftUI

/// Une liste d'ordinateurs trouvés change pendant qu'on vise : un nouveau venu
/// ferait partir la demande ailleurs. Clic et Entrée attendent donc une demi-seconde
/// après chaque changement, et après l'arrivée de la page.
@MainActor
final class ListGate {
    static let pause: TimeInterval = 0.5
    private var shown: [String]?
    private var changed = -TimeInterval.infinity
    private let now: () -> TimeInterval

    init(now: @escaping () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }) { self.now = now }

    /// Ce qui est à l'écran, dans l'ordre.
    func show(_ ids: [String]) {
        guard ids != shown else { return }
        (shown, changed) = (ids, now())
    }

    /// Ce qu'il reste à attendre.
    var wait: TimeInterval { max(0, Self.pause - (now() - changed)) }

    func run(_ action: () -> Void) {
        if now() - changed >= Self.pause { action() }
    }
}

/// Une demande dont la réponse tarde : un mot de passe vérifié, un ordinateur
/// ajouté. Revenu en arrière, ou redemandé entre-temps, la réponse d'avant
/// n'ouvre plus rien et ne dit plus rien.
@MainActor
final class AskTurn {
    private var turn = 0
    /// Une demande part ; le numéro rendu dit si sa réponse compte encore.
    func ask() -> Int { turn += 1; return turn }
    /// La page se ferme.
    func leave() { turn += 1 }
    func current(_ mine: Int) -> Bool { mine == turn }
}

private struct ListGateKey: EnvironmentKey {
    static let defaultValue: ListGate? = nil
}

extension EnvironmentValues {
    var listGate: ListGate? {
        get { self[ListGateKey.self] }
        set { self[ListGateKey.self] = newValue }
    }
}

extension ListGate? {
    @MainActor func run(_ action: () -> Void) { if let self { self.run(action) } else { action() } }
}

/// Pourquoi l'ordinateur n'a pas pris la demande.
enum PairRefusal: Equatable {
    /// Une Station qui ne connaît pas les codes.
    case noCodes
    case tooMany
    /// Rien ne répond.
    case silent
    /// Ce que dit la Station, ou le certificat qui a changé.
    case said(String)

    init(_ error: Error) {
        switch error {
        case ConsoleError.http(404, _): self = .noCodes
        case ConsoleError.http(429, _): self = .tooMany
        case ConsoleError.http, ConsoleError.certificateChanged: self = .said(error.localizedDescription)
        default: self = .silent
        }
    }
}

/// Les textes que les maquettes n'ont pas ; les mêmes mots dans toutes les apps.
enum PairText {
    static var expired: String { String(localized: "La demande a expiré") }
    static func expiredHelp(_ computer: String) -> String { String(localized: "Personne ne l’a acceptée à temps sur \(computer).") }
    static var tooMany: String { String(localized: "Trop de demandes en peu de temps. Réessayez dans quelques minutes.") }
    static var compare: String { String(localized: "Comparez avec ce qu’affiche Admin") }
}
