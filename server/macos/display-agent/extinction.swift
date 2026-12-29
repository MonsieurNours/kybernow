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
import ScreenCaptureKit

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
    /// Une première image de cet écran est vraiment arrivée, `within` secondes au plus.
    func firstImage(within: Double) -> Bool
    /// Rend l'erreur de macOS, 0 si l'appel est passé.
    func set(_ id: CGDirectDisplayID, on: Bool) -> Int32
    func name(_ id: CGDirectDisplayID) -> String
    func log(_ text: String)
}

/// Pourquoi les écrans du Mac restent allumés (`kept_on` de la réponse).
enum KeptOn: String {
    case busy, noPicture = "no_picture", refused, unconfirmed, noGuard = "no_guard", otherAgent = "other_agent"
}

enum Extinction {
    /// macOS n'a rien changé depuis ce temps.
    static let quiet = 2.0
    /// La première image de l'écran virtuel.
    static let image = 3.0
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
    /// dernier d'abord, et dit pourquoi ; `keptOn` nil : tous éteints.
    /// `doubtful` : ce que macOS n'a pas confirmé, à rendre encore à la fin.
    static func run(_ ids: [CGDirectDisplayID], _ s: ScreenControl) -> (keptOn: KeptOn?, doubtful: Set<CGDirectDisplayID>) {
        let limit = s.now() + patience
        var off: [CGDirectDisplayID] = []
        var unsure: Set<CGDirectDisplayID> = []
        func giveUp(_ why: KeptOn, _ doubtful: CGDirectDisplayID? = nil) -> (keptOn: KeptOn?, doubtful: Set<CGDirectDisplayID>) {
            s.log("écrans du Mac laissés allumés : \(why.rawValue)")
            // Un écran pas confirmé peut encore s'éteindre en retard : redemandé aussi.
            if let doubtful {
                unsure.insert(doubtful)
                change(doubtful, on: true, s)
            }
            for id in off.reversed() where change(id, on: true, s) != .done { unsure.insert(id) }
            return (why, unsure)
        }
        for (i, id) in ids.enumerated() {
            guard settled(s, for: i == 0 ? quiet : between, until: limit) else { return giveUp(.busy) }
            guard s.virtualReady(), i > 0 || s.firstImage(within: image) else { return giveUp(.noPicture) }
            switch change(id, on: false, s) {
            case .done: off.append(id)
            case .refused: return giveUp(.refused)
            case .unconfirmed: return giveUp(.unconfirmed, id)
            }
        }
        return (nil, [])
    }

    /// Ce qu'il reste à rendre à la fin : éteint, ou jamais confirmé.
    static func stillOwed(_ ids: [CGDirectDisplayID], on: Set<CGDirectDisplayID>, doubtful: Set<CGDirectDisplayID>) -> [CGDirectDisplayID] {
        ids.filter { !on.contains($0) || doubtful.contains($0) }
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
    /// Une vraie image, prise par ScreenCaptureKit comme le fait Kyber, avec
    /// l'autorisation que la Station a déjà. Sans elle, aucune preuve : écrans allumés.
    func firstImage(within: Double) -> Bool {
        guard let primary else { return false }
        guard CGPreflightScreenCaptureAccess() else {
            log("première image : la Station n'a pas l'autorisation d'enregistrer l'écran")
            return false
        }
        let begun = now(), probe = FirstImage()
        let seen = probe.wait(for: primary, seconds: within)
        log("première image de l'écran virtuel : \(seen ? "reçue" : "pas reçue") en \(Int((now() - begun) * 1000)) ms")
        return seen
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

/// Attend une image complète d'un écran, puis s'arrête.
private final class FirstImage: NSObject, SCStreamOutput, @unchecked Sendable {
    private let arrived = DispatchSemaphore(value: 0)
    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.first-image")
    private var stream: SCStream?

    func wait(for id: CGDirectDisplayID, seconds: Double) -> Bool {
        SCShareableContent.getExcludingDesktopWindows(false, onScreenWindowsOnly: true) { [self] content, _ in
            guard let display = content?.displays.first(where: { $0.displayID == id }) else { return }
            let small = SCStreamConfiguration()
            (small.width, small.height) = (64, 64)
            let stream = SCStream(filter: SCContentFilter(display: display, excludingWindows: []), configuration: small, delegate: nil)
            queue.sync { self.stream = stream }
            guard (try? stream.addStreamOutput(self, type: .screen, sampleHandlerQueue: queue)) != nil else { return }
            stream.startCapture { _ in }
        }
        let seen = arrived.wait(timeout: .now() + seconds) == .success
        queue.sync { stream }?.stopCapture { _ in }
        return seen
    }

    func stream(_: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of _: SCStreamOutputType) {
        let info = (CMSampleBufferGetSampleAttachmentsArray(buffer, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]])?.first
        if (info?[.status] as? Int).flatMap(SCFrameStatus.init(rawValue:)) == .complete { arrived.signal() }
    }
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
}

extension OffState {
    /// Le fichier est celui d'un autre agent, bien vivant.
    static var heldByOther: Bool { load().map { $0.agent != .me && $0.agent.alive } ?? false }

    /// Un seul programme à la fois touche au fichier et rend des écrans :
    /// l'agent, le suivant, le gardien et `recover`.
    static func locked<T>(_ work: () -> T) -> T {
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        let lock = open(file.path + ".lock", O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
        if lock >= 0 { flock(lock, LOCK_EX) }
        defer { if lock >= 0 { close(lock) } }
        return work()
    }
}

/// Rallume les écrans notés sur le disque, s'il y en a et que leur agent est parti.
func recoverScreens(_ who: String) {
    OffState.locked {
        guard let left = OffState.load() else { return }
        // Son agent travaille encore : c'est à lui de les rendre.
        if OffState.heldByOther { return Journal.write("écrans éteints par l'agent \(left.agent.pid), qui tourne : laissés (\(who))") }
        if !left.isEmpty { Journal.write("écrans laissés éteints par un agent arrêté en route (\(who))") }
        left.switchOn()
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
    /// Quand la première image arrive.
    var imageAt = 0.0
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
    func firstImage(within: Double) -> Bool {
        let seen = imageAt <= time + within
        time = seen ? max(time, imageAt) : time + within
        return seen
    }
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
    try check(Extinction.run([1, 2, 3], s).keptOn == nil && s.on.isEmpty && s.asked == ["-1", "-2", "-3"], "un à un, dans l'ordre")
    try check(s.time >= Extinction.quiet && s.time < 4, "le calme d'abord, sans traîner (\(s.time) s)")

    s = FakeScreens([1, 2]); s.movingUntil = 4
    try check(Extinction.run([1, 2], s).keptOn == nil && s.time > 6, "attend la fin d'un autre changement")
    s = FakeScreens([1, 2]); s.movingUntil = 60
    try check(Extinction.run([1, 2], s).keptOn == .busy && s.asked.isEmpty && s.time < 11, "renonce si macOS ne se calme pas")

    s = FakeScreens([1, 2]); s.ready = false
    try check(Extinction.run([1, 2], s).keptOn == .noPicture && s.asked.isEmpty, "rien sans écran virtuel principal")
    s = FakeScreens([1, 2]); s.imageAt = 4
    try check(Extinction.run([1, 2], s).keptOn == nil && s.on.isEmpty, "une image en retard, mais à temps")
    s = FakeScreens([1, 2]); s.imageAt = 30
    try check(Extinction.run([1, 2], s).keptOn == .noPicture && s.asked.isEmpty && s.time < 6, "pas de première image en 3 s : rien ne s'éteint")

    s = FakeScreens([1, 2, 3]); s.refuses = [2]
    try check(Extinction.run([1, 2, 3], s).keptOn == .refused && s.on == [1, 2, 3] && s.asked == ["-1", "-2", "+1"], "refusé : le premier revient, le troisième n'est pas touché")
    s = FakeScreens([1, 2, 3]); s.ignores = [2]
    let done = Extinction.run([1, 2, 3], s)
    try check(done.keptOn == .unconfirmed && s.on == [1, 2, 3] && s.asked == ["-1", "-2", "+2", "+1"], "pas confirmé : tout revient")
    // macOS l'éteint plus tard : il est encore dû à la fin.
    try check(done.doubtful == [2] && Extinction.stillOwed([1, 2, 3], on: [1, 2, 3], doubtful: done.doubtful) == [2], "l'écran douteux reste à rendre")
    try check(Extinction.stillOwed([1, 2, 3], on: [1, 3], doubtful: []) == [2], "un écran éteint reste à rendre")

    try returnSelfTest()
}

/// Le vrai gardien et le vrai `recover`, face à un programme qui tient lieu
/// d'agent, avec une liste vide : aucun écran n'est nommé, macOS n'est pas appelé.
private func returnSelfTest() throws {
    func check(_ ok: Bool, _ what: String) throws { if !ok { throw Failure(message: "retour des écrans : \(what)") } }
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("kybernow-gardien-\(getpid())")
    defer { try? FileManager.default.removeItem(at: dir) }
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let file = dir.appendingPathComponent("display-off.json")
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

    // Le gardien attend, puis rend, l'agent tué net comme s'il plantait.
    let said = Pipe(), guardian = try launch(ours, ["guard", "\(mark.pid)"], output: said)
    try check(!said.fileHandleForReading.availableData.isEmpty && guardian.isRunning && here, "le gardien est à son poste et attend")
    kill(mark.pid, SIGKILL)
    try guardian.waitUntilExitAndCheck("gardien")
    try check(!here, "l'agent parti, le gardien rend les écrans")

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
}

private extension Process {
    func waitUntilExitAndCheck(_ what: String) throws {
        waitUntilExit()
        if terminationStatus != 0 { throw Failure(message: "\(what) : code \(terminationStatus)") }
    }
}
