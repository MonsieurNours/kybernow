// Ajouter un ordinateur par un code, calculé avec l'ordinateur choisi, et avec
// lui seul. Une demande sans réponse, refusée ou expirée ne repart jamais
// sans un geste (essai : apps/tvos/tests/pair-one).

import KyberKit
import SwiftUI

@MainActor
final class PairOne: ObservableObject {
    enum Step: Equatable {
        case choosing, waiting, declined, expired
        /// Une Station d'avant la 0.90 : son empreinte se compare avant qu'un code parte.
        case compare(String)
        /// Il ne présente pas l'empreinte annoncée : ce n'est peut-être pas lui.
        case wrong
        case refused(PairRefusal)
    }

    @Published private(set) var step = Step.choosing
    /// Vide le temps de le calculer avec l'ordinateur.
    @Published private(set) var code = ""
    @Published private(set) var expires = Date.distantPast
    /// L'ordinateur choisi dont on cherche l'adresse.
    @Published private(set) var resolving: String?
    private(set) var chosen: Candidate?
    /// L'empreinte comparée de l'ordinateur choisi.
    private var compared: String?

    /// Faux en démonstration : l'écran, sans rien demander à personne.
    var asks = true
    /// Entre deux questions à l'ordinateur.
    var pace = Duration.seconds(1.5)
    /// Accepté : l'ordinateur, le compte et le mot de passe reçus, son empreinte.
    var accepted: (Candidate, _ username: String, _ password: String, _ fingerprint: String?) async -> Void = { _, _, _, _ in }
    private var task: Task<Void, Never>?
    /// Une réponse arrivée après un autre choix ne change plus rien.
    private var turn = 0

    /// Choisi dans la liste : son adresse d'abord, puis la demande. Retour pendant la recherche l'arrête :
    /// une adresse trouvée après ne demande plus rien à personne.
    func choose(_ id: String, resolve: @escaping () async -> Candidate?) {
        stop()
        resolving = id
        let mine = turn
        task = Task {
            let c = await resolve()
            guard mine == turn else { return }
            resolving = nil
            if let c { ask(c) }
        }
    }

    func ask(_ c: Candidate) {
        compared = nil
        start(c)
    }

    private func start(_ c: Candidate) {
        stop()
        (chosen, code) = (c, "")
        expires = Date().addingTimeInterval(300)
        step = .waiting
        guard asks else { return }
        let mine = turn
        task = Task { await follow(c, mine) }
    }

    /// Un nouveau code, au même ordinateur.
    func again() { if let chosen { start(chosen) } }

    /// Les quatre groupes sont les mêmes que dans Admin : le code peut partir.
    func same() {
        guard case let .compare(print) = step else { return }
        compared = print
        again()
    }

    /// Ils sont différents : on s'arrête là.
    func different() { if case .compare = step { step = .wrong } }

    /// Retour à la liste, ou la page se ferme : plus rien n'est attendu.
    func back() {
        stop()
        (chosen, compared, step) = (nil, nil, .choosing)
    }

    private func stop() {
        turn += 1
        task?.cancel()
        (task, resolving) = (nil, nil)
    }

    private func follow(_ c: Candidate, _ mine: Int) async {
        let console = ConsoleClient(host: c.address, port: c.port, username: "", password: "", fingerprint: compared)
        let asked: ConsoleClient.PairAsk
        do { asked = try await console.pairAsk(compared: compared != nil) } catch {
            if mine == turn { step = .refused(PairRefusal(error)) }
            return
        }
        guard mine == turn else { return }
        let id: String
        switch asked {
        case let .old(print):
            return step = c.expected == nil || Fingerprint.same(c.expected, print) ? .compare(print) : .wrong
        case let .ready(asked, digits, print):
            guard c.expected == nil || Fingerprint.same(c.expected, print) else { step = .wrong; return }
            (id, code) = (asked, digits)
        }
        var misses = 0
        while mine == turn {
            do { try await Task.sleep(for: pace) } catch { return }
            guard mine == turn else { return }
            let state: ConsoleClient.PairState
            do { (state, misses) = (try await console.pairStatus(id), 0) } catch {
                // Un réseau qui hoquette ne coupe pas la demande ; un ordinateur éteint, si.
                misses += 1
                if misses == 10, mine == turn { step = .refused(PairRefusal(error)); return }
                continue
            }
            guard mine == turn else { return }
            switch state {
            case .pending: continue
            case .refused: step = .declined
            case .expired: step = .expired
            case let .accepted(username, password):
                await accepted(c, username, password, console.fingerprint)
            }
            return
        }
    }
}
