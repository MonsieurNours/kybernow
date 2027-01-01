// Ce que PlayStation.swift utilise du cœur et de l'app, en faux.
import Combine
import Foundation

/// La console simulée : ce qu'on lui a demandé, et ce qu'elle répond.
final class FakeConsole: @unchecked Sendable {
    static let it = FakeConsole()
    private let lock = NSLock()
    private var _state: String?, _searches = 0, _wakes: [String] = []
    /// Le temps d'une recherche.
    nonisolated(unsafe) var pause = 0.02
    /// `ready`, `standby`, ou rien : elle n'est pas sur ce réseau.
    var state: String? { get { lock.withLock { _state } } set { lock.withLock { _state = newValue } } }
    var searches: Int { lock.withLock { _searches } }
    var wakes: [String] { lock.withLock { _wakes } }
    func search(_ address: String) -> [PlayStation.Found] {
        lock.withLock { _searches += 1 }
        Thread.sleep(forTimeInterval: pause)
        return state.map { [PlayStation.Found(address: address, hostID: "ABC", name: "PS5", model: "PS5", state: $0, target: "ps5_1", runningApp: nil)] } ?? []
    }
    func wake(_ a: String) { lock.withLock { _wakes.append(a) } }
}

enum PlayStation {
    struct Found: Equatable, Sendable {
        var address: String, hostID: String, name: String, model: String, state: String, target: String, runningApp: String?
        var ready: Bool { state == "ready" }
    }
    struct StationConsole: Sendable, Equatable { var hostID: String }
    enum RemoteError: Error { case notSeen, console(ConsoleError) }
    final class Remote: @unchecked Sendable {
        let address = "127.0.0.1:9999", state = "ready"
        func followDirect(of computer: UUID, _ on: Bool) {}
    }
    enum RegistError: Error { case wrongCode, noAnswer, account, network, other }
    static func search(direct: [String], wait: UInt32) -> [Found] { FakeConsole.it.search("192.168.1.20") }
    static func search(at address: String, wait: UInt32) -> [Found] { FakeConsole.it.search(address) }
    static func wake(address: String, registered: String) -> Bool { FakeConsole.it.wake(address); return true }
    /// La console répond quand l'essai le dit.
    nonisolated(unsafe) static var answer: Result<String, RegistError>?
    static func regist(address: String, target: String, account: String, pin: UInt32) -> Result<String, RegistError> { while answer == nil { Thread.sleep(forTimeInterval: 0.005) }; return answer! }
    static func account(redirect: URL) -> Result<(id: String, onlineID: String?), Unread> { .failure(Unread()) }
    struct Unread: Error { let detail = "" }
    static func hostID(ofRegistered r: String) -> String? { nil }
    static let defaultSettings = "{}", defaultLayout = "{}"
    static func settingsCustom(_ s: String) -> Bool { false }
}

enum ConsoleError: LocalizedError { case relay(String), other; var relayFailure: Failure? { nil }; struct Failure { func text(name: String) -> String { name } } }
enum PlayStationPlay {
    enum End: Equatable { case stopped, inUse, notPaired, unreachable, remote }
    struct Stats { var width = 0, height = 0, hevc = true, hdr = false, targetKbps = 0, fps = 0.0, mbps = 0.0 }
}
struct UpscaleSettings: Equatable { var sharpness: Float, profile = "", chosen = false }
/// La vraie règle est dans le cœur, avec ses essais.
enum UpscaleRule {
    struct Held { let help: String }
    static func forget(_ profile: String) {}
    static func on(choice: Bool?, profile: String?, base: String?) -> Bool { choice ?? true }
    static func held(choice: Bool?, profile: String?, base: String?) -> Held? { nil }
}

/// Le Trousseau, en mémoire.
enum Keychain {
    nonisolated(unsafe) static var kept: [String: String] = [:]
    static func get(account: String) -> String? { kept[account] }
    static func set(_ v: String, account: String) { kept[account] = v }
    static func delete(account: String) { kept[account] = nil }
}

struct Log { enum Privacy { case `public` }; struct Text: ExpressibleByStringInterpolation, ExpressibleByStringLiteral {
    struct StringInterpolation: StringInterpolationProtocol { init(literalCapacity: Int, interpolationCount: Int) {}; mutating func appendLiteral(_ s: String) {}; mutating func appendInterpolation<T>(_ v: T, privacy: Privacy = .public) {} }
    init(stringLiteral: String) {}; init(stringInterpolation: StringInterpolation) {} }
    func notice(_ t: Text) {}; func error(_ t: Text) {} }
enum KyberLog { static let app = Log() }
/// Les jaquettes et les listes : ce que les parties ont demandé.
enum Titles { nonisolated(unsafe) static var asked: [Bool] = []; static func pause(_ on: Bool) { asked.append(on) } }
enum RealNetwork { static let allowed = true }
enum AppSpace { static let demoSuite = "essai.consoles" }
enum LanguageChoice { static let effective = "fr" }
enum LinkText { static func status(_ on: Bool?, away: Bool = false) -> String { "" } }
enum Keymap { static func character(hid: UInt16) -> String? { nil } }
enum Fingerprint { static func same(_ a: String?, _ b: String?) -> Bool { a != nil && a == b } }
enum Relay { enum Mode { case off, auto }; static var mode = Mode.auto }

struct Host: Identifiable {
    struct Settings { var direct = false }
    var id = UUID(), name = "PC", address = "", consoleFingerprint: String?, relayRoute: String? = "relais", settings = Settings()
}
struct HostStatus { var away = false }
final class StationClient { func reachConsole(hostID: String) async throws -> PlayStation.Remote { PlayStation.Remote() } }
@MainActor final class HostStore: ObservableObject {
    enum Route { case relay }
    @Published var status: [UUID: HostStatus] = [:]
    var hosts: [Host] = []
    var onConsoles: ((UUID, [PlayStation.StationConsole]) -> Void)?
    func host(_ id: UUID) -> Host? { hosts.first { $0.id == id } }
    func console(for h: Host, route: Route) -> StationClient? { StationClient() }
}
struct ConsoleEnd { let console: UUID, rests: Bool }
@MainActor final class AppModel {
    enum Page { case home, consoleEnded(ConsoleEnd) }
    lazy var playstation = PlayStationStore(demo: false)
    var selectedID: UUID?, homePage = Page.home, shown: [String] = []
    func show(_ t: String, warning: Bool = false) { shown.append(t) }
}

/// La fenêtre d'une partie : l'attente du réveil s'arrête avec elle, comme dans PlayStationSession.swift.
@MainActor final class PlayStationSession {
    static var screenIsHDR = false
    static var opened: [PlayStationSession] = []
    let console: PlayStationConsole, remote: PlayStation.Remote?
    private(set) var address: String?
    var revealed = false, resting = false, isKey = false, again: (() -> Void)?
    private let first: String, asleep: (() async -> String?)?, onEnd: (PlayStationSession, PlayStationPlay.End?) -> Void
    private let waking = ConsoleWake()
    var problem = false
    init(console: PlayStationConsole, address: String, remote: PlayStation.Remote?, registered: String, settings: String, layout: String, fullScreen: Bool, account: String?, asleep: (() async -> String?)?,
         onFullScreen: @escaping (Bool) -> Void, onEnd: @escaping (PlayStationSession, PlayStationPlay.End?) -> Void) {
        (self.console, first, self.remote, self.asleep, self.onEnd) = (console, address, remote, asleep, onEnd)
    }
    func open() {
        Self.opened.append(self)
        guard let asleep else { address = first; return }
        waking.start(asleep) { found in self.address = found; self.problem = found == nil }
    }
    func close() { waking.stop(); onEnd(self, nil) }
    func bringToFront() {}
    func setUpscale(_ u: UpscaleSettings?) {}
    func setIntensities(rumble: Int, triggers: Int) {}
    func setLayout(_ l: String) {}
}

/// L'envoi entre appareils, pas essayé ici.
@MainActor final class PSHandoffModel: ObservableObject {
    struct Result { let ok: Bool, text: String }
    @Published var received: String?
    @Published var code: String?
    var chosen: String?, sending = false, sendResult: Result?
    func startDiscovery() {}; func startReceiving(store: PlayStationStore) {}; func stopReceiving() {}; func stop() {}; func send(code: String, store: PlayStationStore) {}
}
func gm(_ key: String, _ v: [String: String] = [:]) -> String { key }
