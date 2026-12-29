// Ce que le peintre demande à KyberKit, sans le cœur : l'essai tourne sans aucune bibliothèque de Kyber.
import CoreGraphics

public enum SessionEngine { public static var overlaysWork: Bool { true } }

public struct MotionFront: Equatable, Sendable {
    public let size: CGSize, duration: Double, fromEnd: Bool, opening: Bool
    public static func open(_ size: CGSize, chamfer: CGFloat = 0, command: CGRect? = nil, resuming: (MotionFront, Double)? = nil) -> MotionFront { .init(size: size, duration: 120, fromEnd: false, opening: true) }
    public static func close(_ size: CGSize, chamfer: CGFloat = 0, command: CGRect? = nil, resuming: (MotionFront, Double)? = nil) -> MotionFront { .init(size: size, duration: 80, fromEnd: false, opening: false) }
    public func distance(at ms: Double) -> Double { (size.width + size.height) * min(1, ms / duration) }
    public func fade(at ms: Double) -> Double { 1 - min(1, ms / duration) }
}
