// Ce que le peintre demande à KyberKit, sans le cœur : l'essai tourne sans aucune bibliothèque de Kyber.
import CoreGraphics
import Metal
import os

public enum SessionEngine { public static var overlaysWork: Bool { true } }

enum KyberLog { static let video = Logger(subsystem: "essai", category: "essai") }
struct DrawWatch { mutating func drew(at now: Double) -> (tell: Bool, log: Bool) { (false, false) }; mutating func seen() {}; mutating func rearm() {} }
/// Le tracé lui-même est essayé avec la vraie interface (tests/peinture).
enum VideoRenderer { static func compose(_ below: MTLTexture, _ pieces: [OverlayPiece], scale: Float, now: Double, into target: MTLTexture, _ commands: MTLCommandBuffer) {} }

public struct MotionFront: Equatable, Sendable {
    public let size: CGSize, duration: Double, fromEnd: Bool, opening: Bool
    public static func open(_ size: CGSize, chamfer: CGFloat = 0, command: CGRect? = nil, resuming: (MotionFront, Double)? = nil) -> MotionFront { .init(size: size, duration: 120, fromEnd: false, opening: true) }
    public static func close(_ size: CGSize, chamfer: CGFloat = 0, command: CGRect? = nil, resuming: (MotionFront, Double)? = nil) -> MotionFront { .init(size: size, duration: 80, fromEnd: false, opening: false) }
    public func distance(at ms: Double) -> Double { (size.width + size.height) * min(1, ms / duration) }
    public func fade(at ms: Double) -> Double { 1 - min(1, ms / duration) }
}
