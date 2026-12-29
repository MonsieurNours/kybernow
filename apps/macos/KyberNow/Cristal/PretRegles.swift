// Les règles du prêt en session, sans écran ni réseau (essai : apps/macos/tests/lend).

import Foundation
import KyberKit

enum LendRules {
    /// La session de l'hôte vient de finir : un prêt commence-t-il ? Accordé ici ou
    /// dans Admin, un code donné, un créneau. Rien de tout cela : un autre appareil
    /// a sans doute pris la main, une question suffit.
    static func expected(_ view: LendView?, accepted: Bool) -> Bool {
        accepted || view.map { $0.isLent || $0.code != nil || $0.notice != nil || !$0.requests.isEmpty } ?? false
    }

    /// L'ordinateur est-il prêté ? Attendu, on lui laisse le temps de le dire.
    static func lent(expected: Bool, every: Duration = .milliseconds(400), tries: Int = 8, ask: () async -> LendView?) async -> LendView? {
        for i in 0 ..< (expected ? tries : 1) {
            if i > 0 { try? await Task.sleep(for: every) }
            if let v = await ask(), v.isLent { return v }
        }
        return nil
    }

    /// Le préavis, redit au lecteur d'écran : à une minute, puis à quinze secondes.
    static func reminders(_ end: Date, now: Date = Date()) -> [(after: TimeInterval, left: Int)] {
        [60, 15].compactMap { left in
            let after = end.timeIntervalSince(now) - Double(left)
            return after > 1 ? (after, left) : nil
        }
    }
}

/// Connexion perdue pendant un emprunt : « Revenir » tant que le prêt tient. On
/// redemande jusqu'au bout du quart d'heure, une réponse manquée ne dit rien.
@MainActor
final class LoanWatch {
    /// Le prêt attend quinze minutes.
    static let stays: TimeInterval = 900
    private var task: Task<Void, Never>?

    /// `ask` : tient-il encore ? nil : pas de réponse, ou un code, dont la Station
    /// ne dit rien : seul le temps compte alors.
    func start(every: Duration = .seconds(20), stays: TimeInterval = LoanWatch.stays, ask: @escaping () async -> Bool?, over: @escaping () -> Void) {
        task?.cancel()
        let end = Date().addingTimeInterval(stays)
        task = Task {
            while !Task.isCancelled, Date() < end {
                if await ask() == false { break }
                guard !Task.isCancelled else { return }
                try? await Task.sleep(for: min(every, .seconds(max(0, end.timeIntervalSinceNow))))
            }
            if !Task.isCancelled { over() }
        }
    }

    func stop() { task?.cancel(); task = nil }
}
