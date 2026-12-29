// La connexion à un compte en cours : une seule à la fois (essai : apps/macos/tests/journey).

/// « Annuler » la libère aussitôt, page du relais ouverte ou échange final en
/// route ; une réponse arrivée après n'est plus la sienne.
@MainActor
final class SignInTurn {
    private var number = 0
    private(set) var busy = false
    private var close: (() -> Void)?

    /// nil : une connexion est déjà en cours.
    func begin() -> Int? {
        guard !busy else { return nil }
        number += 1
        busy = true
        return number
    }

    /// Comment fermer la page du relais.
    func opened(_ n: Int, close: @escaping () -> Void) { if isCurrent(n) { self.close = close } }

    func isCurrent(_ n: Int) -> Bool { busy && n == number }

    /// Faux : elle a été annulée entre-temps.
    @discardableResult func end(_ n: Int) -> Bool {
        guard isCurrent(n) else { return false }
        (busy, close) = (false, nil)
        return true
    }

    /// Faux : rien n'était en cours.
    func cancel() -> Bool {
        guard busy else { return false }
        let close = close
        end(number)
        close?()
        return true
    }
}
