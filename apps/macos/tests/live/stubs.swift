// Ce que LiveLook.swift appelle de l'app et de KyberKit, sans rien derrière.
import CoreGraphics
import Foundation

enum NearWhat { case live }
struct NearSession { var id: String? = "mac"; var live = false; var sees = true }
struct NearOpened { let id: String; let computerID: String; var mode = SessionEngine.Mode() }

@MainActor final class NearCenter {
    var sessions: [String: NearSession] = [:]
    var asked: [Bool] = []
    var ended: [String] = []
    func ask(_ computer: String, to device: String, _ what: NearWhat, quiet: Bool = false) { asked.append(quiet) }
    func end(_ computer: String, _ ask: String) { ended.append(ask) }
}

struct Host { let id: UUID; var name = "Atelier", address = "192.0.2.1", consolePort: UInt16 = 9443, username = "u"; var consoleFingerprint: String? = "AA"; var account: String?; var sessionRelay: String? = "relais" }
struct HostStatus { var online = true, away = false }
@MainActor final class HostStore {
    var all: [UUID: Host] = [:], status: [UUID: HostStatus] = [:]
    func host(_ id: UUID) -> Host? { all[id] }
    func password(for h: Host) -> String? { "p" }
    func sessionAccount(for h: Host) -> String? { nil }
}

final class StreamView { init(frame: CGRect) {} }
final class SessionEngine: @unchecked Sendable {
    struct Mode { var width = 1920, height = 1080 }
    enum Codec { case hevc }
    struct Settings { var profile: String?; var codec: Codec; var yuv444: Bool; var mbps: Int; var reliable: Bool }
    struct Params {
        var host: String, consolePort: UInt16, username: String, password: String, consoleFingerprint: String?, mode: Mode, audioChannels: Int, virtualDisplay: Bool, settings: Settings
        var relay: String?, account: String?, near: NearOpened?, computerName: String?, offscreen = false
    }
    enum Phase { case streaming, ended }
    nonisolated(unsafe) static var last: SessionEngine?
    var onPhase: ((Phase) -> Void)?
    var params: Params?
    var stopped = false
    init(view: StreamView) { Self.last = self }
    func start(_ p: Params) throws { params = p }
    func stop() { stopped = true }
    func snapshot(maxWidth: Int) -> CGImage? {
        // Sans fenêtre, le rendu ne garde une image que si on le lui dit.
        guard params?.offscreen == true else { return nil }
        return CGContext(data: nil, width: 2, height: 2, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)?.makeImage()
    }
}
