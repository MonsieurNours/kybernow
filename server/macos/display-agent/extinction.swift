// Éteindre et rallumer les écrans du Mac avec prudence (docs/station-macos.md).
//
// macOS peut se figer quand un écran s'éteint pendant qu'il change déjà quelque
// chose. Donc : jamais pendant un changement, un écran à la fois, et au premier
// doute on rallume tout et la session continue, écrans allumés.
//
// Le retour est garanti trois fois : par l'agent, par un gardien à part qui
// attend sa fin (`guard`), et par Admin (`recover`). Un verrou les fait passer
// l'un après l'autre.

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
    /// L'écran virtuel principal a son image, et c'est l'écran principal.
    func virtualReady() -> Bool
    /// Rend l'erreur de macOS, 0 si l'appel est passé.
    func set(_ id: CGDirectDisplayID, on: Bool) -> Int32
    func name(_ id: CGDirectDisplayID) -> String
    func log(_ text: String)
}

/// Pourquoi les écrans du Mac restent allumés (`kept_on` de la réponse).
enum KeptOn: String {
    case busy, noPicture = "no_picture", refused, unconfirmed, noGuard = "no_guard"
}

enum Extinction {
    /// macOS n'a rien changé depuis ce temps.
    static let quiet = 1.0
    /// Entre deux de nos extinctions : seulement le temps de voir un autre changement.
    static let between = 0.3
    /// Attente du calme, en tout.
    static let patience = 10.0
    static let confirm = 4.0

    enum Outcome: Equatable { case done, refused, unconfirmed }

    /// Attend que rien ne change depuis `calm` secondes ; faux après `limit`.
    static func settled(_ s: ScreenControl, for calm: Double, until limit: Double) -> Bool {
        var last = s.layout(), since = s.now()
        while s.now() - since < calm {
            if s.now() >= limit { return false }
            s.pause(0.1)
            let seen = s.layout()
            if seen != last { (last, since) = (seen, s.now()) }
        }
        return true
    }

    /// Un écran, seul dans sa configuration, et la confirmation de macOS.
    @discardableResult
    static func change(_ id: CGDirectDisplayID, on: Bool, _ s: ScreenControl) -> Outcome {
        let name = s.name(id), begun = s.now()
        s.log("écran \(name) : \(on ? "retour demandé" : "extinction demandée")")
        let error = s.set(id, on: on)
        while error == 0, s.isOn(id) != on, s.now() - begun < confirm { s.pause(0.1) }
        let done = s.isOn(id) == on
        s.log("écran \(name) : " + Journal.outcome(on: on, done: done, error: error, ms: Int((s.now() - begun) * 1000)))
        return error != 0 ? .refused : done ? .done : .unconfirmed
    }

    /// Éteint `ids` un par un. Au premier doute, rallume ceux déjà éteints, le
    /// dernier d'abord, et dit pourquoi ; `nil` : tous éteints.
    static func run(_ ids: [CGDirectDisplayID], _ s: ScreenControl) -> KeptOn? {
        let limit = s.now() + patience
        var off: [CGDirectDisplayID] = []
        func giveUp(_ why: KeptOn, _ doubtful: CGDirectDisplayID? = nil) -> KeptOn {
            s.log("écrans du Mac laissés allumés : \(why.rawValue)")
            // Un écran pas confirmé peut encore s'éteindre en retard : redemandé aussi.
            if let doubtful { change(doubtful, on: true, s) }
            for id in off.reversed() { change(id, on: true, s) }
            return why
        }
        for (i, id) in ids.enumerated() {
            guard settled(s, for: i == 0 ? quiet : between, until: limit) else { return giveUp(.busy) }
            guard s.virtualReady() else { return giveUp(.noPicture) }
            switch change(id, on: false, s) {
            case .done: off.append(id)
            case .refused: return giveUp(.refused)
            case .unconfirmed: return giveUp(.unconfirmed, id)
            }
        }
        return nil
    }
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
    func log(_ text: String) { Journal.write(text) }
}

// MARK: retour garanti

/// Rallume les écrans notés sur le disque, s'il y en a. Un seul à la fois :
/// l'agent suivant, le gardien et `recover` peuvent arriver ensemble.
func recoverScreens(_ who: String) {
    try? FileManager.default.createDirectory(at: OffState.file.deletingLastPathComponent(), withIntermediateDirectories: true)
    let lock = open(OffState.file.path + ".lock", O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
    if lock >= 0 { flock(lock, LOCK_EX) }
    defer { if lock >= 0 { close(lock) } }
    guard let left = OffState.load() else { return }
    if !left.isEmpty { Journal.write("écrans laissés éteints par un agent arrêté en route (\(who))") }
    left.switchOn()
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
    recoverScreens("gardien")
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
    /// Écrans que macOS refuse, ou ne confirme jamais.
    var refuses: Set<CGDirectDisplayID> = [], ignores: Set<CGDirectDisplayID> = []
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
        if !wanted, refuses.contains(id) { return 1001 }
        if !wanted, ignores.contains(id) { return 0 }
        if wanted { on.insert(id) } else { on.remove(id) }
        return 0
    }
    func name(_ id: CGDirectDisplayID) -> String { "\(id)" }
    func log(_: String) {}
}

func extinctionSelfTest() throws {
    func check(_ ok: Bool, _ what: String) throws { if !ok { throw Failure(message: "extinction : \(what)") } }
    var s = FakeScreens([1, 2, 3])
    try check(Extinction.run([1, 2, 3], s) == nil && s.on.isEmpty && s.asked == ["-1", "-2", "-3"], "un à un, dans l'ordre")
    try check(s.time >= Extinction.quiet && s.time < 3, "le calme d'abord, sans traîner (\(s.time) s)")

    s = FakeScreens([1, 2]); s.movingUntil = 4
    try check(Extinction.run([1, 2], s) == nil && s.time > 5, "attend la fin d'un autre changement")
    s = FakeScreens([1, 2]); s.movingUntil = 60
    try check(Extinction.run([1, 2], s) == .busy && s.asked.isEmpty && s.time < 11, "renonce si macOS ne se calme pas")

    s = FakeScreens([1, 2]); s.ready = false
    try check(Extinction.run([1, 2], s) == .noPicture && s.asked.isEmpty, "rien sans image sur l'écran virtuel")

    s = FakeScreens([1, 2, 3]); s.refuses = [2]
    try check(Extinction.run([1, 2, 3], s) == .refused && s.on == [1, 2, 3] && s.asked == ["-1", "-2", "+1"], "refusé : le premier revient, le troisième n'est pas touché")
    s = FakeScreens([1, 2, 3]); s.ignores = [2]
    try check(Extinction.run([1, 2, 3], s) == .unconfirmed && s.on == [1, 2, 3] && s.asked == ["-1", "-2", "+2", "+1"], "pas confirmé : tout revient")

    // Le vrai gardien, face à un programme qui s'arrête, avec une liste vide :
    // aucun écran n'est nommé, macOS n'est pas appelé.
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("kybernow-gardien-\(getpid())")
    defer { try? FileManager.default.removeItem(at: dir) }
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let file = dir.appendingPathComponent("display-off.json")
    try? Data(#"{"ids":[],"origins":{}}"#.utf8).write(to: file)
    let agent = Process(), hold = Pipe(), guardian = Process(), said = Pipe()
    agent.executableURL = URL(fileURLWithPath: "/bin/cat")
    agent.standardInput = hold
    guardian.executableURL = Bundle.main.executableURL
    guardian.standardOutput = said
    guardian.environment = ["KYBERNOW_DISPLAY_OFF_FILE": file.path, "HOME": dir.path]
    do {
        try agent.run()
        guardian.arguments = ["guard", "\(agent.processIdentifier)"]
        try guardian.run()
    } catch { throw Failure(message: "gardien : \(error)") }
    let first = said.fileHandleForReading.availableData
    try check(!first.isEmpty && guardian.isRunning && FileManager.default.fileExists(atPath: file.path), "le gardien est à son poste et attend")
    // Tué net, comme un agent qui plante.
    kill(agent.processIdentifier, SIGKILL)
    guardian.waitUntilExit()
    try check(guardian.terminationStatus == 0 && !FileManager.default.fileExists(atPath: file.path), "l'agent parti, le gardien rend les écrans")
}
