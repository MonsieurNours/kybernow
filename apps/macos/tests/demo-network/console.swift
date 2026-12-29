// Une vraie console (KyberKit et le cœur) face à un port de ce Mac : en
// démonstration, rien n'y arrive, par le réseau ni par un relais.
import Foundation
@testable import KyberKit

/// Un port local qui compte ceux qui frappent.
final class Door {
    private(set) var knocks = 0
    let port: UInt16
    private let fd: Int32
    init() {
        let s = socket(AF_INET, SOCK_STREAM, 0)
        fd = s
        var a = sockaddr_in()
        a.sin_family = sa_family_t(AF_INET)
        a.sin_addr.s_addr = inet_addr("127.0.0.1")
        var size = socklen_t(MemoryLayout<sockaddr_in>.size)
        let ok = withUnsafeMutablePointer(to: &a) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(s, $0, size) == 0 && listen(s, 16) == 0 && getsockname(s, $0, &size) == 0 } }
        guard ok else { fatalError("pas de port local") }
        port = UInt16(bigEndian: a.sin_port)
        _ = fcntl(fd, F_SETFL, O_NONBLOCK)
    }
    func count() -> Int {
        while case let c = accept(fd, nil, nil), c >= 0 { knocks += 1; close(c) }
        return knocks
    }
}

var failed = 0
func check(_ what: String, _ ok: Bool) { print(ok ? "ok     " : "ÉCHEC  ", what); if !ok { failed += 1 } }
func demo(_ on: Bool) { UserDefaults.standard.setVolatileDomain(["demo": on ? "YES" : "NO"], forName: UserDefaults.argumentDomain) }
func knock(_ d: Door, relay: RelayRoute? = nil) async -> Int {
    let c = ConsoleClient(host: "127.0.0.1", port: d.port, username: "essai", password: "essai", fingerprint: nil, relay: relay)
    _ = await c.probeFingerprint()
    _ = try? await c.pairRequest(code: "123456")
    _ = try? await c.info()
    return d.count()
}

Task {
    let door = Door()
    demo(true)
    check("en démonstration, une vraie console ne frappe pas au port", await knock(door) == 0)
    let relay = RelayRoute(server: "https://127.0.0.1:\(door.port)", station: "essai", adminFingerprint: String(repeating: "AB:", count: 31) + "AB")
    check("ni par un relais", await knock(door, relay: relay) == 0)
    demo(false)
    check("sans démonstration, elle frappe : l'essai sait le voir", await knock(door) > 0)
    exit(failed == 0 ? 0 : 1)
}
RunLoop.main.run()
