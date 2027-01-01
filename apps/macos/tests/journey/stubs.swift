// Ce que le parcours utilise de l'app et du cœur, en faux.
import Combine
import Foundation

enum ConsoleError: Error { case http(Int, String), certificateChanged, network(String) }

/// Un ordinateur simulé : ce qu'il répond à chaque demande.
final class Fake {
    static var at: [String: Fake] = [:]
    static var asked: [String] = []
    var print: String? = "AA"
    var request: Error?
    /// Une Station d'avant la 0.90.
    var old = false
    var status: [ConsoleClient.PairState] = [.pending]
    var statusError: Error?
    var delay = Duration.zero
}

struct ConsoleClient {
    enum PairState: Equatable { case pending, refused, expired, accepted(username: String, password: String) }
    struct Info { let hostname: String }
    enum PairAsk: Equatable { case ready(id: String, code: String, fingerprint: String), old(fingerprint: String) }
    let host: String, pinned: String?
    init(host: String, port: UInt16, username: String, password: String, fingerprint: String?) { (self.host, pinned) = (host, fingerprint) }
    private var fake: Fake? { Fake.at[host] }
    var fingerprint: String? { fake?.print }
    func probeFingerprint() async -> String? { try? await Task.sleep(for: fake?.delay ?? .zero); return fake?.print }
    func info() async throws -> Info { Info(hostname: "PC-" + host) }
    func pairAsk(compared: Bool) async throws -> PairAsk {
        Fake.asked.append(host)
        guard let fake else { throw ConsoleError.network("") }
        try? await Task.sleep(for: fake.delay)
        if let e = fake.request { throw e }
        let print = fake.print ?? ""
        if fake.old, !(compared && pinned == print) { return .old(fingerprint: print) }
        return .ready(id: host, code: "482913", fingerprint: print)
    }
    func pairStatus(_ id: String) async throws -> PairState {
        guard let fake else { throw ConsoleError.network("") }
        if let e = fake.statusError { throw e }
        return fake.status.count > 1 ? fake.status.removeFirst() : fake.status[0]
    }
}

struct Candidate: Equatable { var name: String, address: String, port: UInt16, expected: String? }
enum Fingerprint { static func same(_ a: String?, _ b: String?) -> Bool { a != nil && a == b } }
struct Host { static let adminPort: UInt16 = 9443
    let id = UUID(); var name: String, address: String, consolePort: UInt16, username: String
    var consoleFingerprint: String?, pairedByCode = false
    init(name: String, address: String, consolePort: UInt16, username: String) { (self.name, self.address, self.consolePort, self.username) = (name, address, consolePort, username) }
}

@MainActor final class Store {
    let demo = false
    var hosts: [Host] = []
    var passwords: [UUID: String] = [:]
    func add(_ h: Host, password: String) { hosts.append(h); passwords[h.id] = password }
    func same(_ f: String?) -> Host? { hosts.first { Fingerprint.same($0.consoleFingerprint, f) } }
    func renew(_ h: Host, address: String, port: UInt16, username: String, password: String, byCode: Bool) -> Host {
        let i = hosts.firstIndex { $0.id == h.id }!
        (hosts[i].address, hosts[i].consolePort, hosts[i].username, hosts[i].pairedByCode, passwords[h.id]) = (address, port, username, byCode, password)
        return hosts[i]
    }
    func host(_ id: UUID) -> Host? { hosts.first { $0.id == id } }
}

@MainActor final class AccountsFake {
    var onSignIn: ((Bool) -> Void)?
    let turn = SignInTurn()
    var signInBusy: Bool { turn.busy }
    var signInRelay = ""
    func signIn(relay: String) { _ = turn.begin() }
    func cancelSignIn() { if turn.cancel() { onSignIn?(false) } }
}
enum Accounts { static let defaultRelay = "share.kybernow.app" }

@MainActor final class PlayStationFake {
    var pairing: PairTarget?
    func remember(address: String, found: PlayStation.Found) {}
    func console(hostID: String) -> String? { nil }
}
enum PlayStation {
    struct Found { let address: String, hostID: String }
    static func search(direct: [String], wait: UInt32) -> [Found] { [] }
}
struct PairTarget { init(found: PlayStation.Found) {}; init(console: String, live: PlayStation.Found) {} }

@MainActor final class AppModel {
    static let demo = false
    struct Sessions { var isFull = false }
    let store = Store(), accounts = AccountsFake(), playstation = PlayStationFake()
    var sessions = Sessions(), selectedID: UUID?, notices: [String] = []
    func show(_ t: String, warning: Bool = false) { notices.append(t) }
    func paired(_ h: Host) {}
    func connect(_ h: Host) {}
    func openGuestSession(_ f: String) {}
    func openBorrowSession(_ s: String) {}
}

struct ShareJoinLink {}
@MainActor final class ShareJoinModel: ObservableObject {
    enum State { case idle, waiting, failed(String) }
    enum Failure { case refused, expired, noShare(String), full(String) }
    @Published var state = State.idle
    var failure: Failure?, canJoin = true, trimmedName = "", stopped = false
    var onJoined: ((String) -> Void)?, onLend: ((String) -> Void)?, onInvite: ((InviteCodeFound) -> Void)?
    init(link: ShareJoinLink?, screen: () -> ShareScreen) {}
    func cancel() {}
    func stop() { stopped = true }
    func start() {}
    func refuse(_ t: String) {}
    func join(hosts: [Host]) { state = .waiting }
}
enum Share { static func leave(_ s: String) {} }
struct InviteCodeFound { var demoComputer = "" }
final class InviteAddModel { var onAdded: ((Host) -> Void)?; init(found: InviteCodeFound) {}; func look(in store: Store) {}; func cancel() {} }
struct LendInvite: Equatable {}
struct BorrowedComputer { let id = UUID() }
struct ShareScreen {}
enum DisplayInfo { static func shareScreen(_ s: Any?) -> ShareScreen { ShareScreen() } }
enum LinkText { static let computersLimit = "" }
enum LendText { static let badInvite = "" }
enum ShareText { static func sentence(_ s: String) -> String { s } }
enum CoreAddress { static func parse(_ s: String, defaultPort: Int) -> (String, Int)? { s.isEmpty ? nil : (s, defaultPort) } }
enum LinkKind { case computer(Candidate), join(ShareJoinLink), borrow(LendInvite), badInvite
    static var next: Candidate?
    static func parse(_ t: String) -> LinkKind? { next.map(LinkKind.computer) }
}
struct RelayProbe: Equatable { let relay: String }
struct AccessRequest { enum Status { case pending, accepted, denied }; let status: Status }
@MainActor final class AccountRelayModel: ObservableObject {
    enum Check { case idle, reached(RelayProbe) }
    @Published var access: AccessRequest?
    var check = Check.idle, text = "", probe: RelayProbe?
    func reset() {}
    func stopAccess() {}
    func requestAccess() {}
}
/// Le texte est sa clé.
enum Ecran { static func link(_ k: String, _ v: [String: String] = [:]) -> String { k } }

/// Les sons : ce qui a été demandé, sans rien jouer.
@MainActor final class UISounds { static let shared = UISounds(); var played: [UISound] = []; func play(_ s: UISound, id: String? = nil, but me: AnyObject? = nil) { played.append(s) } }
