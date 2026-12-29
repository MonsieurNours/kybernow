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

    func run(_ action: () -> Void) {
        if now() - changed >= Self.pause { action() }
    }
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
