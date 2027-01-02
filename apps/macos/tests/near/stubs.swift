// Une fausse Station, à la place du cœur : elle répond aux appels et dit les nouvelles.
import CKyberNow
import Foundation

enum RealNetwork { static let allowed = true, trial: String? = nil }
enum Core {
    static func take(_ p: UnsafeMutablePointer<CChar>?) -> String? { p.map { q in defer { free(q) }; return String(cString: q) } }
}
public struct DecoderCapabilities { static let current = DecoderCapabilities() }
public enum SessionEngine {
    public struct Mode: Equatable, Sendable { public var width: Int, height: Int, refresh: Int }
    static func capabilitiesJSON(_ caps: DecoderCapabilities) -> [String: Any] { ["hevc": true] }
}

public final class ConsoleClient: @unchecked Sendable {
    static let thisDevice: [String: Any] = ["id": "tele", "name": "Télé"]
    /// Un appel à la fois, comme dans KyberKit.
    private let queue = DispatchQueue(label: "essai.console")
    func withRaw<T>(_ body: (OpaquePointer) -> T) -> T { body(OpaquePointer(bitPattern: 16)!) }
    /// Sur le fil principal de bout en bout : les réponses y reviennent dans l'ordre des appels.
    @MainActor func call<T: Sendable>(_ body: @escaping @Sendable (OpaquePointer) throws -> T) async throws -> T {
        try await withCheckedThrowingContinuation { c in queue.async { c.resume(with: Result { try body(OpaquePointer(bitPattern: 16)!) }) } }
    }
}

final class Station: @unchecked Sendable {
    static let shared = Station()
    private let lock = NSCondition()
    private var calls: [String] = [], answers: [String: Any] = [:], held: Set<String> = []
    fileprivate var said: (KnNearCb?, UnsafeMutableRawPointer?) = (nil, nil), watch = 32

    func reset() { lock.withLock { (calls, answers, held) = ([], [:], []); lock.broadcast() } }
    /// La réponse à un appel ; `NSNull` par défaut. Une `String` : l'appel échoue avec ce texte.
    func replies(_ call: String, _ value: Any) { lock.withLock { answers[call] = value } }
    /// La réponse à cet appel attend.
    func hold(_ call: String, _ on: Bool) { lock.withLock { if on { held.insert(call) } else { held.remove(call) }; lock.broadcast() } }
    /// Une réponse est retenue.
    var holds: Bool { lock.withLock { !held.isEmpty } }
    /// « ask », « stop q1 », « open t1 »…
    var heard: [String] { lock.withLock { calls } }

    fileprivate func answer(_ call: String, _ o: [String: Any]) -> [String: Any] {
        lock.withLock {
            calls.append([call, o["ticket"] as? String ?? o["ask"] as? String].compactMap { $0 }.joined(separator: " "))
            while held.contains(call) { lock.wait() }
            let value = answers[call] ?? NSNull()
            return value is String ? ["code": 1, "error": value] : ["code": 0, "value": value]
        }
    }
    /// Les nouvelles de l'ordinateur ; nul : il ne répond plus.
    func says(_ id: String, _ news: [String: Any]?) {
        guard let cb = said.0 else { return }
        cb(said.1, id, news.map { String(decoding: try! JSONSerialization.data(withJSONObject: $0), as: UTF8.self) })
    }
}

@_cdecl("kn_near") func fakeNear(_ c: OpaquePointer?, _ json: UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>? {
    let o = try! JSONSerialization.jsonObject(with: Data(String(cString: json!).utf8)) as! [String: Any]
    let call = o["call"] as! String
    // Les accords de l'app : ici, les empreintes et l'appareil, sans plus.
    var kept = ((try? JSONSerialization.jsonObject(with: Data((o["consents"] as? String ?? "").utf8))) as? [String: Any])?["given"] as? [[String: Any]] ?? []
    let print = o["computer"] as? String
    func text() -> [String: Any] { ["code": 0, "value": String(decoding: try! JSONSerialization.data(withJSONObject: ["given": kept]), as: UTF8.self)] }
    let reply: [String: Any]
    switch call {
    case "words": reply = ["code": 0, "value": ["titre", "texte", "origine"]]
    case "word": reply = ["code": 0, "value": o["key"] as! String + " {device}"]
    case "end":
        let mine = o["mine"] as! [String: Any]
        reply = ["code": 0, "value": ["cancelled", "format"].contains(mine["end"] as? String) ? NSNull() : "\(mine["end"]!) \(mine["to_name"]!)"]
    case "reads": reply = ["code": 0, "value": ((o["mine"] as! [String: Any])["image"] as! [String: Any])["codec"] as? String == "hevc"]
    case "give": kept.append(["computer": print!, "computer_name": o["computer_name"] ?? "", "from": ["id": "k", "name": "iPad"], "use": "display"]); reply = text()
    case "covers": reply = ["code": 0, "value": kept.contains { $0["computer"] as? String == print }]
    case "forget", "revoke": kept.removeAll { $0["computer"] as? String == print }; reply = text()
    default: reply = Station.shared.answer(call, o)
    }
    return strdup(String(decoding: try! JSONSerialization.data(withJSONObject: reply), as: UTF8.self))
}
@_cdecl("kn_near_watch_start") func fakeStart(_ ids: UnsafeRawPointer?, _ consoles: UnsafeRawPointer?, _ n: UInt, _ hello: UnsafePointer<CChar>?, _ cb: KnNearCb?, _ data: UnsafeMutableRawPointer?, _ release: (@convention(c) (UnsafeMutableRawPointer?) -> Void)?) -> OpaquePointer? {
    Station.shared.said = (cb, data)
    Station.shared.watch += 16
    return OpaquePointer(bitPattern: Station.shared.watch)
}
@_cdecl("kn_near_watch_free") func fakeFree(_ w: OpaquePointer?) { if w == OpaquePointer(bitPattern: Station.shared.watch) { Station.shared.said = (nil, nil) } }
@_cdecl("kn_near_watch_present") func fakePresent(_ w: OpaquePointer?, _ hello: UnsafePointer<CChar>?) {}
@_cdecl("kn_near_watch_shows_watchers") func fakeEye(_ w: OpaquePointer?) {}
@_cdecl("kn_near_watch_look") func fakeLook(_ w: OpaquePointer?, _ on: Bool) {}
@_cdecl("kn_near_watch_computers") func fakeComputers(_ w: OpaquePointer?, _ ids: UnsafeRawPointer?, _ consoles: UnsafeRawPointer?, _ n: UInt) {}
