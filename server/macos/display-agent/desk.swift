// macOS qui ne rend plus la main (docs/station-macos.md).
//
// Éteindre ou changer un écran passe par le pilote d'écran. S'il se bloque,
// l'appel ne revient pas, et insister peut faire tomber tout l'affichage. Donc :
// le travail se fait sur une file à part, avec un délai ; passé ce délai on
// répond « figé », et plus rien n'est demandé à macOS tant que l'appel n'est
// pas revenu. S'il revient, l'agent rend les écrans calmement et s'arrête.

import Foundation

private final class Box<T>: @unchecked Sendable { var value: T? }

final class Desk: @unchecked Sendable {
    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.desk")
    private let lock = NSLock()
    private var late = false
    /// Un appel en retard qui changeait les écrans a fini par revenir (sur la file).
    var thawed: () -> Void = {}

    /// Un appel n'est jamais revenu, ou pas encore.
    var stuck: Bool { lock.withLock { late } }

    /// Fait `work`, `seconds` au plus ; nil : macOS ne répond pas. Un travail
    /// en retard n'est ni arrêté ni refait. `changes` faux : une lecture ; en
    /// retard, tout reprend simplement quand elle revient.
    func run<T>(_ seconds: Double, changes: Bool = true, _ work: @escaping () -> T) -> T? {
        if stuck { return nil }
        let done = DispatchSemaphore(value: 0)
        let box = Box<T>()
        queue.async { [self] in
            let value = work()
            let wasLate = lock.withLock {
                box.value = value
                return late
            }
            done.signal()
            if wasLate {
                if changes { thawed() }
                lock.withLock { late = false }
            }
        }
        if done.wait(timeout: .now() + seconds) == .success { return lock.withLock { box.value } }
        return lock.withLock {
            // Revenu juste à la limite.
            if let value = box.value { return value }
            late = true
            return nil
        }
    }
}

/// Ce que l'on fait d'une liste d'écrans éteints trouvée sur le disque.
enum Verdict: Equatable {
    /// Son agent travaille encore : c'est à lui.
    case leave
    /// L'affichage de macOS a redémarré depuis : tout est déjà rallumé, on oublie.
    case forget
    case giveBack

    static func of(ownerAlive: Bool, desktopThen: ProcessMark?, desktopNow: ProcessMark?) -> Verdict {
        if let then = desktopThen, let now = desktopNow, then != now { return .forget }
        return ownerAlive ? .leave : .giveBack
    }
}

func deskSelfTest() throws {
    func check(_ ok: Bool, _ what: String) throws { if !ok { throw Failure(message: "macOS figé : \(what)") } }
    let desk = Desk(), release = DispatchSemaphore(value: 0), back = DispatchSemaphore(value: 0)
    var asked = 0
    desk.thawed = { back.signal() }
    try check(desk.run(1) { asked += 1; return 7 } == 7, "un appel normal")
    let begun = DispatchTime.now().uptimeNanoseconds
    let hung: Int? = desk.run(0.2) { asked += 1; release.wait(); return 1 }
    try check(hung == nil && desk.stuck, "un appel qui ne revient pas est abandonné")
    for _ in 0..<50 { _ = desk.run(5) { asked += 1; return 0 } }
    let ms = Double(DispatchTime.now().uptimeNanoseconds - begun) / 1e6
    try check(asked == 2 && ms < 1000, "ensuite plus rien n'est demandé, et la réponse est immédiate (\(asked), \(Int(ms)) ms)")
    release.signal()
    try check(back.wait(timeout: .now() + 2) == .success, "l'appel revenu est vu")

    // Une lecture lente : la session continue, rien n'est rendu.
    let reading = Desk(), slow = DispatchSemaphore(value: 0)
    var ended = false
    reading.thawed = { ended = true }
    let late: Int? = reading.run(0.1, changes: false) { slow.wait(); return 1 }
    try check(late == nil && reading.stuck, "lecture lente : la réponse n'attend pas")
    slow.signal()
    waitUntil(seconds: 2) { !reading.stuck }
    try check(!ended && reading.run(1) { 5 } == 5, "lecture lente : la session continue")

    let (a, b) = (ProcessMark(pid: 10, started: 1), ProcessMark(pid: 11, started: 2))
    try check(Verdict.of(ownerAlive: true, desktopThen: a, desktopNow: a) == .leave, "un agent qui vit garde sa liste")
    try check(Verdict.of(ownerAlive: false, desktopThen: a, desktopNow: a) == .giveBack, "un agent parti : on rend")
    try check(Verdict.of(ownerAlive: false, desktopThen: a, desktopNow: b) == .forget, "affichage redémarré : macOS n'est pas rappelé")
    try check(Verdict.of(ownerAlive: false, desktopThen: nil, desktopNow: b) == .giveBack, "liste d'une Station d'avant")
    try check(ProcessMark.desktop() != nil, "l'affichage de macOS se reconnaît")
}
