// macOS qui ne rend plus la main (docs/station-macos.md).
//
// Éteindre ou changer un écran passe par le pilote d'écran. S'il se bloque,
// l'appel ne revient pas, et insister peut faire tomber tout l'affichage. Donc :
// le travail se fait sur une file à part, avec un délai ; passé ce délai on
// répond « figé », et plus rien n'est demandé à macOS tant que l'appel n'est
// pas revenu. S'il revient, l'agent rend les écrans calmement et s'arrête.
// Une simple lecture en retard ne finit pas la session, sauf si une fin a été
// refusée entre-temps ; si elle ne revient jamais, le gardien prend le relais.

import Foundation

private final class Box<T>: @unchecked Sendable { var value: T? }

final class Desk: @unchecked Sendable {
    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.desk")
    private let lock = NSLock()
    private var late = false
    /// Les écrans sont à rendre dès que l'appel en retard revient.
    private var owed = false
    /// Le travail en cours change les écrans : jamais interrompu.
    private var changing = false
    /// L'agent s'en va : plus rien ne commence.
    private var gone = false
    /// L'appel en retard est revenu, et les écrans sont à rendre (sur la file).
    var thawed: () -> Void = {}
    /// Une lecture ne revient pas alors que les écrans sont à rendre : l'agent
    /// s'en va, ce qui est sans danger (rien n'est à moitié changé), et son
    /// gardien les rend.
    var abandoned: () -> Void = {}
    /// Le temps laissé à cette lecture.
    var handOver = 10.0

    /// Un appel n'est jamais revenu, ou pas encore.
    var stuck: Bool { lock.withLock { late } }

    /// Fait `work`, `seconds` au plus ; nil : macOS ne répond pas. Un travail
    /// en retard n'est ni arrêté ni refait. `changes` faux : une lecture ; en
    /// retard, tout reprend simplement quand elle revient. `owes` : refusée
    /// pendant un retard, cette demande fait rendre les écrans ensuite.
    func run<T>(_ seconds: Double, changes: Bool = true, owes: Bool? = nil, _ work: @escaping () -> T) -> T? {
        let refused = lock.withLock {
            if late, owes ?? changes { owe() }
            return late
        }
        if refused { return nil }
        let done = DispatchSemaphore(value: 0)
        let box = Box<T>()
        queue.async { [self] in
            guard lock.withLock({ changing = changes; return !gone }) else { return }
            let value = work()
            let giveBack = lock.withLock {
                box.value = value
                // Une demande qui arrive maintenant est encore refusée, et rendue avec le reste.
                if late, owed, !gone { changing = true; return true }
                late = false
                return false
            }
            done.signal()
            if giveBack {
                thawed()
                lock.withLock { (late, owed) = (false, false) }
            }
        }
        if done.wait(timeout: .now() + seconds) == .success { return lock.withLock { box.value } }
        return lock.withLock {
            // Revenu juste à la limite.
            if let value = box.value { return value }
            late = true
            if changes { owe() }
            return nil
        }
    }

    /// Sous le verrou.
    private func owe() {
        if owed { return }
        owed = true
        DispatchQueue.global().asyncAfter(deadline: .now() + handOver) { [self] in
            let leave = lock.withLock {
                gone = late && owed && !changing
                return gone
            }
            if leave { abandoned() }
        }
    }
}

/// Ces demandes ne font que lire : en retard, elles ne finissent pas la session.
func isReading(_ command: String?) -> Bool { ["state", "ping", "hdr", "displays"].contains(command ?? "") }
/// Refusées pendant une lecture en retard, ces demandes font rendre les écrans.
/// Pas l'extinction (les écrans restent allumés) ni un changement de taille
/// (l'écran garde la sienne) : rien n'est dû, la session continue.
func owesScreens(_ command: String?) -> Bool { !isReading(command) && !["switch_off", "set_mode"].contains(command) }

/// L'agent s'arrête net, en erreur : son gardien rend les écrans, et Admin
/// lance `recover`.
func yieldToGuard() {
    Journal.write("macOS ne répond pas à une lecture : l'agent s'en va, son gardien rend les écrans", sync: true)
    _exit(1)
}

/// `kybernow-display stuck-reading` : un agent dont une lecture ne revient
/// jamais, pour l'essai du gardien. Seulement sur une liste d'essai.
func stuckReading() throws -> [String: Any] {
    guard ProcessInfo.processInfo.environment["KYBERNOW_DISPLAY_OFF_FILE"] != nil else { throw Failure(message: "stuck-reading : réservé aux essais") }
    guard OffState(ids: [], origins: [:]).claim(), startGuard(of: getpid()) else { throw Failure(message: "stuck-reading : pas de gardien") }
    let desk = Desk()
    (desk.handOver, desk.abandoned) = (0.5, yieldToGuard)
    let _: Void? = desk.run(0.1, changes: false) { while true { sleep(60) } }
    let _: Void? = desk.run(30) {}
    sleep(20)
    throw Failure(message: "stuck-reading : l'agent ne s'en va pas")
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

    // Une fin refusée pendant une lecture en retard (fin de session, puis arrêt
    // d'Admin) : les écrans sont rendus dès son retour, une fois.
    for ending in ["remove", "restore", "Admin s'arrête"] {
        let desk = Desk(), slow = DispatchSemaphore(value: 0)
        var (back, left, did) = (0, 0, 0)
        (desk.thawed, desk.abandoned, desk.handOver) = ({ back += 1 }, { left += 1 }, 0.5)
        let _: Void? = desk.run(0.1, changes: false) { slow.wait() }
        for _ in 0..<2 { let _: Void? = desk.run(1, owes: owesScreens(ending)) { did += 1 } }
        slow.signal()
        waitUntil(seconds: 2) { !desk.stuck }
        usleep(700_000)
        try check(back == 1 && did == 0 && left == 0, "« \(ending) » refusé : rendu au retour, une fois (\(back), \(did), \(left))")
    }

    // L'extinction ou une taille refusée, seule : la session continue.
    for refused in ["switch_off", "set_mode"] {
        let desk = Desk(), slow = DispatchSemaphore(value: 0)
        var (closed, did) = (false, 0)
        desk.thawed = { closed = true }
        let _: Void? = desk.run(0.1, changes: false) { slow.wait() }
        let _: Void? = desk.run(1, owes: owesScreens(refused)) { did += 1 }
        slow.signal()
        waitUntil(seconds: 2) { !desk.stuck }
        try check(!closed && did == 0 && desk.run(1) { 5 } == 5, "« \(refused) » refusé : la session continue")
    }
    // Une taille déjà commencée et en retard la finit.
    let sizing = Desk(), slowMode = DispatchSemaphore(value: 0)
    var finished = 0
    sizing.thawed = { finished += 1 }
    let _: Void? = sizing.run(0.1, owes: owesScreens("set_mode")) { slowMode.wait() }
    slowMode.signal()
    waitUntil(seconds: 2) { !sizing.stuck }
    try check(finished == 1, "taille commencée, en retard : les écrans sont rendus")

    // Une lecture qui ne revient jamais : l'agent s'en va si les écrans sont à
    // rendre, et seulement alors ; jamais au milieu d'un changement.
    for (changes, asked, leaves) in [(false, true, true), (false, false, false), (true, true, false)] {
        let desk = Desk(), never = DispatchSemaphore(value: 0)
        var (left, after) = (0, 0)
        (desk.abandoned, desk.handOver) = ({ left += 1 }, 0.3)
        let _: Void? = desk.run(0.1, changes: changes) { never.wait() }
        if asked { let _: Void? = desk.run(1) { after += 1 } }
        usleep(800_000)
        try check(left == (leaves ? 1 : 0), "sans retour (changement : \(changes), fin demandée : \(asked)) : \(left) départ")
        never.signal()
        usleep(100_000)
        try check(after == 0, "rien ne commence après")
    }

    let (a, b) = (ProcessMark(pid: 10, started: 1), ProcessMark(pid: 11, started: 2))
    try check(Verdict.of(ownerAlive: true, desktopThen: a, desktopNow: a) == .leave, "un agent qui vit garde sa liste")
    try check(Verdict.of(ownerAlive: false, desktopThen: a, desktopNow: a) == .giveBack, "un agent parti : on rend")
    try check(Verdict.of(ownerAlive: false, desktopThen: a, desktopNow: b) == .forget, "affichage redémarré : macOS n'est pas rappelé")
    try check(Verdict.of(ownerAlive: false, desktopThen: nil, desktopNow: b) == .giveBack, "liste d'une Station d'avant")
    try check(ProcessMark.desktop() != nil, "l'affichage de macOS se reconnaît")
}
