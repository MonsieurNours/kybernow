// Ce que le prêt utilise du cœur et de l'app, en faux.
import Combine
import Foundation

// MARK: Une Station simulée

@MainActor final class Station {
    static var at: [String: Station] = [:]
    var print = "AA"
    var login = "sam", password = "bon"
    /// Ce qui est arrivé jusqu'à elle.
    var passwords: [String] = []
    var probes = 0
    var state = LendStatus(state: .free, host: "Camille", computer: "PC")
}

enum LendError: LocalizedError, Equatable {
    case badCredentials(String), noCode(String), lent(String), locked(String), off(String), tooMany(String), refused(String), expired(String), unsupported(String), certificateChanged, other(String)
    var errorDescription: String? { "\(self)" }
    var unreachable: Bool { if case .other = self { true } else { false } }
}

enum Lend {
    @MainActor static func status(_ t: LendTarget, login: String, password: String) async throws -> LendStatus {
        guard let s = Station.at[t.host] else { throw LendError.other("muette") }
        // Le certificat se vérifie avant d'envoyer quoi que ce soit.
        if let f = t.fingerprint, f != s.print { throw LendError.certificateChanged }
        s.passwords.append(password)
        guard login == s.login, password == s.password else { throw LendError.badCredentials("refusé") }
        return s.state
    }
    static func borrow(_ r: BorrowRequest) async throws -> LendBorrowing { throw LendError.other("") }
    static func wait(_ p: LendPending) async throws -> LendLoan? { nil }
    static func cancel(_ p: LendPending) {}
    static func leave(_ l: LendLoan) {}
}
enum LendBorrowing { case ready(LendLoan), pending(LendPending) }
struct HomeTitles: Equatable { let ids: [String] }
struct LendTarget: Equatable {
    let host: String, port: UInt16, fingerprint: String?
    /// Chaque demande porte un mot de passe : la Station les compte.
    nonisolated(unsafe) static var titlesAsked = 0
    func titles(login: String, password: String) async throws -> HomeTitles { Self.titlesAsked += 1; return HomeTitles(ids: ["app-1"]) }
}
enum LendCredentials: Equatable { case code(String), account(login: String, password: String) }
struct LendScreen: Equatable {}
struct BorrowRequest: Equatable { let target: LendTarget, credentials: LendCredentials, name: String, screen: LendScreen, title: String? }
struct LendLoan { let host: String }
struct LendPending { let host: String }

struct LendInvite: Equatable, Codable {
    let host: String, port: UInt16, fingerprint: String?, login: String, name: String?, json: String
    init?(json text: String) {
        guard let j = try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any], let host = j["host"] as? String, let login = j["login"] as? String, let port = (j["port"] as? NSNumber)?.uint16Value else { return nil }
        (self.host, self.port, self.login, fingerprint, name, json) = (host, port, login, j["fingerprint"] as? String, j["name"] as? String, text)
    }
    init(host: String, port: UInt16, fingerprint: String?, login: String) {
        var j: [String: Any] = ["host": host, "port": Int(port), "login": login]
        j["fingerprint"] = fingerprint
        self.init(json: String(data: try! JSONSerialization.data(withJSONObject: j), encoding: .utf8)!)!
    }
    func same(as o: LendInvite) -> Bool { host == o.host && port == o.port && login == o.login }
    var target: LendTarget? { LendTarget(host: host, port: port, fingerprint: fingerprint) }
}
enum LendAvailability: String { case free, busy, lent, locked, off; var label: String { rawValue } }
struct LendPeriod: Equatable { let start: Date, end: Date }
struct LendSlot: Equatable { let now: Bool, next: LendPeriod? }
struct LendStatus: Equatable { var state: LendAvailability, host: String, computer: String, slot: LendSlot? = nil, mine = false }
struct LendNotice: Equatable { enum Reason: String { case takenBack, timeUp, slotEnd, slotStart }; let reason: Reason, at: Date }
enum LendSteam: Int { case friend, host }
struct LendBorrower: Equatable { let name: String; var connected = true; var until: Date? }
struct LendRequest: Equatable { let id: String; var name = "Sam", steam = LendSteam.friend, slot = false }
struct LendCodeView: Equatable { let code: String, link: String, web: String; var relay: ShareState.Relay? }
enum LendHostState { case free, preparing, lent, ending }
struct LendView: Equatable {
    var enabled = true, state = LendHostState.free, borrower: LendBorrower?, notice: LendNotice?, requests: [LendRequest] = [], code: LendCodeView?, proposed: Int?
    var isLent: Bool { borrower != nil && state != .free }
}

// MARK: L'app

enum ShareState { enum Relay { case connecting, joined, unreachable } }
@MainActor final class RelayLinkWait { func phase(code: String?, relay: ShareState.Relay?, recheck: @escaping @MainActor () -> Void) -> ShareState.Relay? { relay } }
final class ConsoleClient: @unchecked Sendable {
    init() {}
    init(host: String, port: UInt16, username: String, password: String, fingerprint: String?) {}
    func probeFingerprint() async -> String? { nil }
    var view = LendView(), refuses = false, slow = Duration.zero, answered: [Bool] = []
    func lendState() async throws -> LendView { view }
    func lendCode(duration: Int?, steam: LendSteam) async throws -> LendView { try? await Task.sleep(for: slow); return view }
    func lendCancelCode() async throws -> LendView { view }
    func lendTakeBack(now: Bool) async throws -> LendView { view }
    func lendAnswer(_ id: String, accept: Bool, steam: LendSteam) async throws -> LendView {
        if refuses { throw LendError.other("pas de réponse") }
        answered.append(accept)
        return view
    }
}
struct HostInfo { struct L { let available: Bool, enabled: Bool }; let lend: L? }
struct Host { let id = UUID() }
struct Rights { let lend: Bool, text: String }
@MainActor final class HostStore {
    struct S { let info: HostInfo? }
    var status: [UUID: S] = [:], lends: [UUID: LendView] = [:]
    func host(_ id: UUID) -> Host? { nil }
    func rights(_ h: Host) -> Rights? { nil }
    func console(for h: Host) -> ConsoleClient? { nil }
    func setLend(_ v: LendView?, for id: UUID) { lends[id] = v }
}
enum Fingerprint { static func same(_ a: String?, _ b: String?) -> Bool { a != nil && a == b } }
enum Keychain {
    static var kept: [UUID: String] = [:]
    static func set(_ p: String, for id: UUID) { kept[id] = p }
    static func get(_ id: UUID) -> String? { kept[id] }
    static func delete(_ id: UUID) { kept[id] = nil }
}
enum AppSpace { static let demoSuite = "essai" }
enum LinkText { static func status(_ on: Bool?) -> String { "" } }
enum ShareText { static func sentence(_ s: String) -> String { s } }
enum LendText {
    static let notPossible = "impossible", tooOld = "", offInAdmin = ""
    static func computerOf(_ h: String) -> String { h }
    static func lentBy(_ h: String) -> String { h }
    static func lentTo(_ a: String, until: Date? = nil) -> String { a }
    static func takingBackIn(_ t: TimeInterval) -> String { "" }
    static func timeLeft(_ t: TimeInterval) -> String { "" }
    static func untilTakesBack(_ h: String) -> String { h }
}
enum ConsoleError: Error { case http(Int, String), certificateChanged }
struct IdleNotice: Equatable { let id: UInt64, endsIn: Int?, visible: Bool }
