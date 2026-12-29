// Éteindre et rallumer les écrans du Mac avec prudence (docs/station-macos.md).
//
// macOS peut se figer quand un écran s'éteint pendant qu'il change déjà quelque
// chose. Donc : jamais pendant un changement, un écran à la fois, et au premier
// doute on rallume tout et la session continue, écrans allumés.
//
// L'extinction se fait pendant l'ouverture, avant l'image : les fenêtres sont
// déjà posées sur l'écran virtuel quand elle arrive. Le calme se regarde, il ne
// s'attend pas : Admin dit depuis quand rien n'a changé. S'il manque du temps,
// 2 s au plus ; ensuite la session s'ouvre, et la veille d'Admin finit
// (`switch_off`, un écran par seconde au plus).
//
// Le retour est garanti trois fois : par l'agent, par un gardien à part qui
// attend sa fin (`guard`), et par Admin (`recover`). Un verrou les fait passer
// l'un après l'autre.

import AppKit
import CoreGraphics
import Foundation

/// Ce que la règle demande aux écrans : macOS, ou un faux pour les essais.
protocol ScreenControl: AnyObject {
    /// Secondes, sans retour en arrière.
    func now() -> Double
    func pause(_ seconds: Double)
    /// Tout ce qui change quand macOS refait sa disposition.
    func layout() -> [String]
    func isOn(_ id: CGDirectDisplayID) -> Bool
    /// L'écran virtuel principal est actif, et c'est l'écran principal.
    func virtualReady() -> Bool
    /// Rend l'erreur de macOS, 0 si l'appel est passé.
    func set(_ id: CGDirectDisplayID, on: Bool) -> Int32
    func name(_ id: CGDirectDisplayID) -> String
    func log(_ text: String)
}

/// Pourquoi les écrans du Mac restent allumés (`kept_on` de la réponse).
enum KeptOn: String {
    case busy, noPicture = "no_picture", refused, unconfirmed, noGuard = "no_guard", otherAgent = "other_agent", frozen
}

final class Extinction {
    /// macOS n'a rien changé depuis ce temps.
    static let quiet = 2.0
    /// Attente du calme pendant l'ouverture, en tout.
    static let opening = 2.0
    /// Attente du calme par la veille, avant de renoncer.
    static let patience = 60.0
    /// Après un de nos changements, macOS finit de poser les écrans : ce n'est
    /// pas une agitation.
    static let settling = 0.5
    /// Un outil d'écrans (BetterDisplay…) réagit à l'écran virtuel qu'on vient de
    /// poser : le laisser finir avant d'éteindre.
    static let afterTool = 0.5
    static let confirm = 4.0

    /// Au-delà, l'appel lui-même a traîné : macOS s'est figé. On ne lui demande
    /// plus rien.
    static let slow = 8.0

    enum Outcome: Equatable { case done, refused, unconfirmed, slow }
    enum Step: Equatable { case wait, more, done, kept(KeptOn) }

    private(set) var left: [CGDirectDisplayID]
    private(set) var off: [CGDirectDisplayID] = []
    /// Ce que macOS n'a pas confirmé : à rendre encore à la fin.
    private(set) var doubtful: Set<CGDirectDisplayID> = []
    private let begun: Double
    private var layout: [String]
    private var calmSince: Double
    private var oursUntil: Double
    /// Dernier changement, les nôtres compris.
    private var stillSince: Double
    /// Calme demandé après la pose de l'écran virtuel : 0 sans outil d'écrans.
    private let still: Double

    /// `calm` : secondes sans changement d'écrans avant la session ; `tool` : un
    /// outil d'écrans tourne.
    init(_ ids: [CGDirectDisplayID], calm: Double, tool: Bool = false, _ s: ScreenControl) {
        (left, begun, layout, calmSince) = (ids, s.now(), s.layout(), s.now() - calm)
        oursUntil = s.now() + Self.settling
        (stillSince, still) = (s.now(), tool ? Self.afterTool : 0)
    }

    /// Pendant l'ouverture : tout, d'une traite si macOS est calme.
    func run(_ s: ScreenControl, claim: () -> Bool) -> Step {
        let limit = s.now() + Self.opening
        while true {
            let step = step(s, claim: claim)
            switch step {
            case .more: continue
            case .wait where s.now() < limit: s.pause(0.1)
            default: return step
            }
        }
    }

    /// Regarde si macOS a changé quelque chose (à chaque question d'Admin).
    func look(_ s: ScreenControl) {
        let seen = s.layout()
        guard seen != layout else { return }
        (layout, stillSince) = (seen, s.now())
        if s.now() > oursUntil { calmSince = s.now() }
    }

    /// Un écran, seul dans sa configuration, et la confirmation de macOS.
    @discardableResult
    static func change(_ id: CGDirectDisplayID, on: Bool, _ s: ScreenControl) -> Outcome {
        let name = s.name(id), begun = s.now()
        s.log("écran \(name) : \(on ? "retour demandé" : "extinction demandée")")
        let error = s.set(id, on: on)
        let took = s.now() - begun
        if took >= slow {
            s.log("écran \(name) : macOS a mis \(Int(took)) s à répondre, plus rien ne lui est demandé")
            return .slow
        }
        while error == 0, s.isOn(id) != on, s.now() - begun < confirm { s.pause(0.1) }
        let done = s.isOn(id) == on
        s.log("écran \(name) : " + Journal.outcome(on: on, done: done, error: error, ms: Int((s.now() - begun) * 1000)))
        return error != 0 ? .refused : done ? .done : .unconfirmed
    }

    /// Un écran au plus. `claim` : la liste est écrite, à notre nom, juste
    /// avant ; faux si un autre agent la tient encore.
    func step(_ s: ScreenControl, claim: () -> Bool) -> Step {
        guard let id = left.first else { return .done }
        look(s)
        guard s.now() - calmSince >= Self.quiet, !off.isEmpty || s.now() - stillSince >= still else {
            return s.now() - begun < Self.patience ? .wait : giveUp(.busy, s)
        }
        guard s.virtualReady() else { return giveUp(.noPicture, s) }
        guard claim() else { return giveUp(.otherAgent, s) }
        switch Self.change(id, on: false, s) {
        case .done:
            off.append(left.removeFirst())
            (layout, oursUntil) = (s.layout(), s.now() + Self.settling)
            return left.isEmpty ? .done : .more
        case .refused: return giveUp(.refused, s)
        case .slow:
            // Tout reste à rendre, plus tard et calmement (`Agent.thawed`).
            doubtful.formUnion(off + [id])
            (left, off) = ([], [])
            return .kept(.frozen)
        case .unconfirmed:
            doubtful.insert(id)
            return giveUp(.unconfirmed, s)
        }
    }

    /// Rallume ce qui est éteint, le dernier d'abord. Un écran pas confirmé
    /// peut encore s'éteindre en retard : redemandé aussi.
    private func giveUp(_ why: KeptOn, _ s: ScreenControl) -> Step {
        s.log("écrans du Mac laissés allumés : \(why.rawValue)")
        var frozen = false
        for id in Array(doubtful) + off.reversed() {
            let back = frozen ? .slow : Self.change(id, on: true, s)
            frozen = back == .slow
            if back != .done { doubtful.insert(id) }
        }
        (left, off) = ([], [])
        return .kept(why)
    }

    /// Les écrans du Mac à éteindre : ceux qui ne sont pas déjà notés éteints, et
    /// ceux qui le sont mais que macOS a rallumés.
    static func toSwitchOff(online: [CGDirectDisplayID], session: [CGDirectDisplayID], on: Set<CGDirectDisplayID>, noted: [CGDirectDisplayID]) -> [CGDirectDisplayID] {
        online.filter { !session.contains($0) && (!noted.contains($0) || on.contains($0)) }
    }

    /// Ce qu'il reste à rendre à la fin : éteint, ou jamais confirmé.
    static func stillOwed(_ ids: [CGDirectDisplayID], on: Set<CGDirectDisplayID>, doubtful: Set<CGDirectDisplayID>) -> [CGDirectDisplayID] {
        ids.filter { !on.contains($0) || doubtful.contains($0) }
    }
}

/// Des outils qui créent, éteignent ou règlent des écrans eux aussi. Par un mot
/// entier de leur identifiant : ils en changent parfois d'une version à l'autre.
func isDisplayTool(_ bundle: String) -> Bool {
    let tools: Set<String> = ["betterdisplay", "betterdummy", "switchresx", "lunar", "monitorcontrol", "displaylinkuseragent", "deskpad", "displaymaid"]
    return bundle.lowercased().split(separator: ".").contains { tools.contains(String($0)) }
}

/// Celui qui tourne en ce moment, s'il y en a un.
func runningDisplayTool() -> String? {
    NSWorkspace.shared.runningApplications.lazy.compactMap(\.bundleIdentifier).first(where: isDisplayTool)
}

/// Les vrais écrans.
final class MacScreens: ScreenControl {
    private let primary: CGDirectDisplayID?
    init(primary: CGDirectDisplayID? = nil) { self.primary = primary }

    func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e9 }
    func pause(_ seconds: Double) { usleep(UInt32(seconds * 1e6)) }
    func layout() -> [String] {
        let active = Set(activeDisplays())
        return onlineDisplays().sorted().map { id in
            let b = CGDisplayBounds(id)
            return "\(id) \(active.contains(id)) \(CGDisplayIsMain(id)) \(CGDisplayIsAsleep(id)) \(b.origin.x) \(b.origin.y) \(b.width) \(b.height)"
        }
    }
    func isOn(_ id: CGDirectDisplayID) -> Bool { activeDisplays().contains(id) }
    func virtualReady() -> Bool {
        guard let primary else { return false }
        return isOn(primary) && CGDisplayIsMain(primary) != 0 && CGDisplayBounds(primary).width > 0
    }
    /// `CGSConfigureDisplayEnabled`, privé.
    func set(_ id: CGDirectDisplayID, on: Bool) -> Int32 {
        typealias Fn = @convention(c) (CGDisplayConfigRef?, CGDirectDisplayID, Bool) -> CGError
        guard let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGSConfigureDisplayEnabled") else { return -1 }
        var config: CGDisplayConfigRef?
        let begun = CGBeginDisplayConfiguration(&config)
        guard begun == .success else { return begun.rawValue }
        let asked = unsafeBitCast(sym, to: Fn.self)(config, id, on)
        guard asked == .success else {
            CGCancelDisplayConfiguration(config)
            return asked.rawValue
        }
        return CGCompleteDisplayConfiguration(config, .forSession).rawValue
    }
    func name(_ id: CGDirectDisplayID) -> String { Journal.name(id) }
    func log(_ text: String) { Journal.write(text, sync: text.hasSuffix("demandée") || text.hasSuffix("demandé")) }
}

// MARK: retour garanti

/// Un processus, reconnu même si son numéro est repris par un autre.
struct ProcessMark: Equatable {
    var pid: pid_t
    /// Son départ, en microsecondes.
    var started: Int64

    static let me = ProcessMark(pid: getpid(), started: departure(getpid()) ?? 0)

    /// Le départ de `pid` ; nil s'il n'existe plus, ou s'il a fini et attend
    /// seulement d'être ramassé.
    static func departure(_ pid: pid_t) -> Int64? {
        guard pid > 0 else { return nil }
        var info = kinfo_proc(), size = MemoryLayout<kinfo_proc>.stride
        var name = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid]
        guard sysctl(&name, 4, &info, &size, nil, 0) == 0, size > 0, info.kp_proc.p_pid == pid, info.kp_proc.p_stat != SZOMB else { return nil }
        let t = info.kp_proc.p_starttime
        return Int64(t.tv_sec) * 1_000_000 + Int64(t.tv_usec)
    }

    var alive: Bool { Self.departure(pid).map { $0 == started } ?? false }

    /// WindowServer : il redémarre quand l'affichage tombe.
    static func desktop() -> ProcessMark? {
        var name = [CTL_KERN, KERN_PROC, KERN_PROC_ALL], size = 0
        guard sysctl(&name, 3, nil, &size, nil, 0) == 0 else { return nil }
        var all = [kinfo_proc](repeating: kinfo_proc(), count: size / MemoryLayout<kinfo_proc>.stride + 32)
        size = all.count * MemoryLayout<kinfo_proc>.stride
        guard sysctl(&name, 3, &all, &size, nil, 0) == 0 else { return nil }
        for p in all.prefix(size / MemoryLayout<kinfo_proc>.stride) {
            let comm = withUnsafeBytes(of: p.kp_proc.p_comm) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
            if comm == "WindowServer" { return departure(p.kp_proc.p_pid).map { ProcessMark(pid: p.kp_proc.p_pid, started: $0) } }
        }
        return nil
    }
}

extension OffState {
    /// Le fichier est celui d'un autre agent, bien vivant.
    static var heldByOther: Bool { load().map { $0.agent != .me && $0.agent.alive } ?? false }
    /// Le programme d'affichage de macOS, qui a éteint ces écrans.
    static let desktopNow = ProcessMark.desktop()

    /// Écrit la liste à notre nom ; faux si un autre agent la tient encore. La
    /// question et l'écriture sous le même verrou : rien ne s'éteint sans être noté.
    func claim() -> Bool {
        Self.locked {
            guard !Self.heldByOther else { return false }
            save()
            return true
        } ?? false
    }

    /// Un seul programme à la fois touche au fichier et rend des écrans :
    /// l'agent, le suivant, le gardien et `recover`.
    /// Un programme figé ne le garde pas pour tous : 5 s au plus, puis `nil`.
    static func locked<T>(_ work: () -> T) -> T? {
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        let lock = open(file.path + ".lock", O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
        guard lock >= 0 else { return work() }
        defer { close(lock) }
        for _ in 0..<100 {
            if flock(lock, LOCK_EX | LOCK_NB) == 0 { return work() }
            usleep(50_000)
        }
        return nil
    }
}

/// Rallume les écrans notés sur le disque, s'il y en a et que leur agent est
/// parti. Un seul essai : si macOS ne répond pas, on n'insiste pas.
func recoverScreens(_ who: String) {
    let done: Void? = OffState.locked {
        guard let left = OffState.load() else { return }
        switch Verdict.of(ownerAlive: OffState.heldByOther, desktopThen: left.desktop, desktopNow: OffState.desktopNow) {
        case .leave: Journal.write("écrans éteints par l'agent \(left.agent.pid), qui tourne : laissés (\(who))")
        case .forget:
            Journal.write("l'affichage de macOS a redémarré : écrans déjà rallumés (\(who))")
            try? FileManager.default.removeItem(at: OffState.file)
        case .giveBack:
            if !left.isEmpty { Journal.write("écrans laissés éteints par un agent arrêté en route (\(who))") }
            left.switchOn()
        }
    }
    if done == nil { Journal.write("retour des écrans : un autre programme s'en occupe encore (\(who))") }
}

/// Le retour pour un programme de passage : rendu en 20 s, ou abandonné.
func recoverOnce(_ who: String) {
    if Desk().run(20, { recoverScreens(who) }) == nil {
        Journal.write("macOS ne répond pas : écrans laissés tels quels, sans insister (\(who))")
    }
}

/// `kybernow-display guard <pid>` : attend la fin de l'agent, puis rend les
/// écrans s'il ne l'a pas fait. Endormi jusque-là.
func guardAgent(_ rest: [String]) throws -> [String: Any] {
    guard let pid = rest.first.flatMap({ pid_t($0) }), pid > 1 else { throw Failure(message: "guard : numéro de l'agent manquant") }
    // Son propre groupe : arrêter Admin avec tout son groupe ne l'arrête pas.
    setpgid(0, 0)
    for sig in [SIGTERM, SIGINT, SIGHUP] { signal(sig, SIG_IGN) }
    let queue = kqueue()
    var watch = kevent(ident: UInt(pid), filter: Int16(EVFILT_PROC), flags: UInt16(EV_ADD | EV_ONESHOT), fflags: NOTE_EXIT, data: 0, udata: nil)
    let armed = kevent(queue, &watch, 1, nil, 0, nil) == 0
    // Déjà parti : ses écrans tout de suite.
    guard armed || errno == ESRCH else { throw Failure(message: "guard : agent \(pid) non suivi (\(errno))") }
    reply(["ok": true, "guarding": Int(pid)])
    if armed {
        var event = kevent()
        while kevent(queue, nil, 0, &event, 1, nil) < 0, errno == EINTR {}
    }
    recoverOnce("gardien")
    return [:]
}

/// Lance le gardien de `pid` et attend qu'il soit à son poste (3 s au plus).
func startGuard(of pid: pid_t) -> Bool {
    guard let path = Bundle.main.executablePath else { return false }
    let child = Process(), out = Pipe()
    child.executableURL = URL(fileURLWithPath: path)
    child.arguments = ["guard", "\(pid)"]
    child.standardInput = FileHandle.nullDevice
    child.standardOutput = out
    guard (try? child.run()) != nil else { return false }
    let ready = DispatchSemaphore(value: 0)
    var said = Data()
    DispatchQueue.global().async {
        said = out.fileHandleForReading.availableData
        ready.signal()
    }
    return ready.wait(timeout: .now() + 3) == .success && !said.isEmpty
}

// MARK: essais, sans toucher à un écran

/// De faux écrans et une fausse horloge.
private final class FakeScreens: ScreenControl {
    var time = 0.0
    var on: Set<CGDirectDisplayID>
    var asked: [String] = []
    var ready = true
    /// Un autre agent tient la liste.
    var held = false
    /// Écrans que macOS refuse, ou ne confirme jamais.
    var refuses: Set<CGDirectDisplayID> = [], ignores: Set<CGDirectDisplayID> = []
    /// Écrans dont l'extinction fige macOS, ce nombre de secondes.
    var freezes: [CGDirectDisplayID: Double] = [:]
    /// macOS change encore quelque chose jusqu'à cet instant.
    var movingUntil = 0.0
    init(_ ids: [CGDirectDisplayID]) { on = Set(ids) }
    func now() -> Double { time }
    func pause(_ seconds: Double) { time += seconds }
    func layout() -> [String] { on.sorted().map(String.init) + (time < movingUntil ? ["\(time)"] : []) }
    func isOn(_ id: CGDirectDisplayID) -> Bool { on.contains(id) }
    func virtualReady() -> Bool { ready }
    func set(_ id: CGDirectDisplayID, on wanted: Bool) -> Int32 {
        asked.append((wanted ? "+" : "-") + "\(id)")
        if !wanted, let seconds = freezes[id] { time += seconds }
        if !wanted, refuses.contains(id) { return 1001 }
        if !wanted, ignores.contains(id) { return 0 }
        if wanted { on.insert(id) } else { on.remove(id) }
        return 0
    }
    func name(_ id: CGDirectDisplayID) -> String { "\(id)" }
    func log(_: String) {}
}

/// Rend ce que coûtent les protections, en millisecondes (`costs_ms`).
func extinctionSelfTest() throws -> [String: Double] {
    func check(_ ok: Bool, _ what: String) throws { if !ok { throw Failure(message: "extinction : \(what)") } }
    /// L'ouverture, puis la veille d'Admin, une question par seconde.
    func play(_ ids: [CGDirectDisplayID], _ s: FakeScreens, calm: Double = 60) -> (opened: Double, end: Extinction.Step, e: Extinction) {
        let e = Extinction(ids, calm: calm, s), begun = s.time
        var step = e.run(s) { !s.held }
        let opened = s.time - begun
        while step == .wait || step == .more {
            s.pause(1)
            step = e.step(s) { !s.held }
        }
        return (opened, step, e)
    }
    var s = FakeScreens([1, 2, 3])
    var r = play([1, 2, 3], s)
    try check(r.end == .done && s.on.isEmpty && s.asked == ["-1", "-2", "-3"], "un à un, dans l'ordre")
    try check(r.opened == 0, "Mac calme : aucune attente (\(r.opened) s)")
    s = FakeScreens([1, 2])
    r = play([1, 2], s, calm: 1.5)
    try check(r.end == .done && r.opened > 0.4 && r.opened < 0.7, "seulement ce qui manque (\(r.opened) s)")

    s = FakeScreens([1, 2]); s.movingUntil = 8
    r = play([1, 2], s, calm: 0)
    try check(r.opened < 2.2 && r.end == .done && s.time > 9, "macOS agité : la session s'ouvre, la veille finit")
    s = FakeScreens([1, 2]); s.movingUntil = 900
    r = play([1, 2], s, calm: 0)
    try check(r.opened < 2.2 && r.end == .kept(.busy) && s.asked.isEmpty, "renonce si macOS ne se calme pas")
    s = FakeScreens([1, 2]); s.ready = false
    try check(play([1, 2], s).end == .kept(.noPicture) && s.asked.isEmpty, "rien sans écran virtuel principal")
    s = FakeScreens([1, 2]); s.held = true
    try check(play([1, 2], s).end == .kept(.otherAgent) && s.asked.isEmpty, "rien tant qu'un autre agent tient la liste")

    s = FakeScreens([1, 2, 3]); s.refuses = [2]
    try check(play([1, 2, 3], s).end == .kept(.refused) && s.on == [1, 2, 3] && s.asked == ["-1", "-2", "+1"], "refusé : le premier revient, le troisième n'est pas touché")
    s = FakeScreens([1, 2, 3]); s.ignores = [2]
    r = play([1, 2, 3], s)
    try check(r.end == .kept(.unconfirmed) && s.on == [1, 2, 3] && s.asked == ["-1", "-2", "+2", "+1"], "pas confirmé : tout revient")
    // macOS l'éteint plus tard : il est encore dû à la fin.
    try check(r.e.doubtful == [2] && Extinction.stillOwed([1, 2, 3], on: [1, 2, 3], doubtful: r.e.doubtful) == [2], "l'écran douteux reste à rendre")
    try check(Extinction.stillOwed([1, 2, 3], on: [1, 3], doubtful: []) == [2], "un écran éteint reste à rendre")
    try check(Extinction.stillOwed([1, 2, 3], on: [1, 2, 3], doubtful: []).isEmpty, "session très courte : rien à rallumer, macOS n'est pas rappelé")

    // Un outil d'écrans : une demi-seconde de calme après la pose, une seule fois.
    func withTool(_ s: FakeScreens) -> (end: Extinction.Step, seconds: Double) {
        let e = Extinction([1, 2], calm: 60, tool: true, s), begun = s.time
        return (e.run(s) { true }, s.time - begun)
    }
    var t = withTool(FakeScreens([1, 2]))
    try check(t.end == .done && t.seconds > 0.45 && t.seconds < 0.65, "outil d'écrans : une demi-seconde, pas plus (\(t.seconds) s)")
    s = FakeScreens([1, 2]); s.movingUntil = 0.4
    t = withTool(s)
    try check(t.end == .done && t.seconds > 0.85 && t.seconds < 1.15, "l'outil réagit : une demi-seconde après lui (\(t.seconds) s)")
    let known = ["pro.betterdisplay.BetterDisplay", "fyi.lunar.Lunar", "com.displaylink.DisplayLinkUserAgent"]
    try check(known.allSatisfy(isDisplayTool) && !["com.apple.Safari", "com.example.lunarcalendar", ""].contains(where: isDisplayTool), "outils d'écrans reconnus par leur identifiant")

    // macOS se fige sur le deuxième écran, puis revient : ni suite, ni retour en rafale.
    s = FakeScreens([1, 2, 3]); s.freezes = [2: 90]
    r = play([1, 2, 3], s)
    try check(r.end == .kept(.frozen) && s.asked == ["-1", "-2"], "figé : plus rien n'est demandé à macOS (\(s.asked))")
    try check(r.e.doubtful == [1, 2], "figé : tout reste à rendre")

    // Noté éteint mais rallumé par macOS : à éteindre de nouveau.
    try check(Extinction.toSwitchOff(online: [1, 2, 3, 9], session: [9], on: [1, 9], noted: [1, 2]) == [1, 3], "un écran noté mais rallumé n'est pas oublié")
    return try returnSelfTest()
}

/// Le vrai gardien et le vrai `recover`, face à un programme qui tient lieu
/// d'agent, avec une liste vide : aucun écran n'est nommé, macOS n'est pas appelé.
private func returnSelfTest() throws -> [String: Double] {
    func check(_ ok: Bool, _ what: String) throws { if !ok { throw Failure(message: "retour des écrans : \(what)") } }
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("kybernow-gardien-\(getpid())")
    let real = OffState.file
    defer {
        OffState.file = real
        try? FileManager.default.removeItem(at: dir)
    }
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let file = dir.appendingPathComponent("display-off.json")
    OffState.file = file
    var here: Bool { FileManager.default.fileExists(atPath: file.path) }
    func launch(_ path: String, _ arguments: [String] = [], input: Any? = FileHandle.nullDevice, output: Any? = FileHandle.nullDevice) throws -> Process {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: path)
        p.arguments = arguments
        p.standardInput = input
        p.standardOutput = output
        p.standardError = FileHandle.nullDevice
        p.environment = ["KYBERNOW_DISPLAY_OFF_FILE": file.path, "HOME": dir.path]
        do { try p.run() } catch { throw Failure(message: "\(path) : \(error)") }
        return p
    }
    let ours = Bundle.main.executablePath ?? CommandLine.arguments[0]
    func note(_ agent: ProcessMark) {
        try? Data(#"{"ids":[],"origins":{},"agent":\#(agent.pid),"agent_started":\#(agent.started)}"#.utf8).write(to: file)
    }

    let hold = Pipe(), agent = try launch("/bin/cat", input: hold)
    guard let started = ProcessMark.departure(agent.processIdentifier) else { throw Failure(message: "départ d'un programme illisible") }
    let mark = ProcessMark(pid: agent.processIdentifier, started: started)
    try check(mark.alive && !ProcessMark(pid: mark.pid, started: started - 1).alive, "un numéro repris par un autre programme ne trompe pas")

    // Un second Admin : l'agent vit, rien n'est rendu.
    note(mark)
    try launch(ours, ["recover"]).waitUntilExitAndCheck("recover")
    try check(here, "recover laisse les écrans d'un agent qui tourne")
    try check(FileManager.default.fileExists(atPath: dir.appendingPathComponent("display-journal.log").path), "le journal des essais reste dans leur dossier")

    // Un nouvel agent, l'ancien encore là : il ne note rien, donc n'éteint rien.
    let mine = OffState(ids: [], origins: [:])
    try check(!mine.claim() && OffState.load()?.agent == mark, "la liste d'un agent vivant n'est pas prise")

    // Le gardien attend, puis rend, l'agent tué net comme s'il plantait.
    let said = Pipe(), guardian = try launch(ours, ["guard", "\(mark.pid)"], output: said)
    try check(!said.fileHandleForReading.availableData.isEmpty && guardian.isRunning && here, "le gardien est à son poste et attend")
    kill(mark.pid, SIGKILL)
    try guardian.waitUntilExitAndCheck("gardien")
    try check(!here, "l'agent parti, le gardien rend les écrans")
    note(mark)
    try check(mine.claim() && OffState.load()?.agent == .me, "l'ancien parti, la liste est écrite à notre nom avant d'éteindre")

    // Une lecture qui ne revient jamais, une fin refusée : l'agent s'en va de
    // lui-même, en erreur, et son vrai gardien rend les écrans.
    try? FileManager.default.removeItem(at: file)
    let stuck = try launch(ours, ["stuck-reading"])
    waitUntil(seconds: 5) { here }
    try check(here, "l'agent à la lecture bloquée a noté sa liste")
    stuck.waitUntilExit()
    try check(stuck.terminationReason == .exit && stuck.terminationStatus == 1, "lecture sans retour : l'agent s'en va (\(stuck.terminationStatus))")
    waitUntil(seconds: 10) { !here }
    try check(!here, "lecture sans retour : le gardien rend les écrans")

    // Deux à la fois : le second attend le verrou du premier.
    note(mark)
    let lock = open(file.path + ".lock", O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
    flock(lock, LOCK_EX)
    let second = try launch(ours, ["recover"])
    usleep(500_000)
    let waited = second.isRunning && here
    close(lock)
    try second.waitUntilExitAndCheck("recover")
    try check(waited && !here, "un seul à la fois : le second attend, puis rend")

    func cost(_ work: () -> Void) -> Double {
        var all: [Double] = []
        for _ in 0..<15 {
            let t = DispatchTime.now().uptimeNanoseconds
            work()
            all.append(Double(DispatchTime.now().uptimeNanoseconds - t) / 1e6)
        }
        return (all.sorted()[7] * 100).rounded() / 100
    }
    let list = cost { _ = mine.claim() }
    let synced = cost { Journal.append("essai\n", to: dir.appendingPathComponent("a.log"), most: 1 << 20) }
    let plain = cost { Journal.append("essai\n", to: dir.appendingPathComponent("b.log"), most: 1 << 20, sync: false) }
    return ["list": list, "journal_before": synced, "journal_after": plain]
}

private extension Process {
    func waitUntilExitAndCheck(_ what: String) throws {
        waitUntilExit()
        if terminationStatus != 0 { throw Failure(message: "\(what) : code \(terminationStatus)") }
    }
}
