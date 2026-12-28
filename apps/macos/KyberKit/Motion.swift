// Le mouvement de la 0.90 (docs/mouvement.md), calculé par le cœur : le plan
// d'un front à 45°, l'arrivée des éléments, la cascade. Les vues ne font que
// dessiner la valeur du moment (apps/apple/Cristal/KNMotion.swift).
// Mac, iPhone, iPad et Apple TV.

import CoreGraphics
@_implementationOnly import CKyberNow

/// Le plan d'un front : ouverture ou fermeture d'une surface.
public struct MotionFront: Equatable, Sendable {
    public let size: CGSize
    public let chamfer: CGFloat
    public let start, end: Double
    /// En millisecondes.
    public let duration: Double
    private let x1, y1, x2, y2: Double
    /// Part du coin bas droit, sinon du haut gauche.
    public let fromEnd: Bool
    public let opening: Bool

    private init(_ f: KnFront) {
        size = CGSize(width: f.width, height: f.height)
        chamfer = f.chamfer
        start = f.start
        end = f.end
        duration = f.duration
        (x1, y1, x2, y2) = (f.x1, f.y1, f.x2, f.y2)
        fromEnd = f.from_end
        opening = f.opening
    }

    private var raw: KnFront {
        KnFront(width: size.width, height: size.height, chamfer: chamfer, start: start, end: end, duration: duration,
                x1: x1, y1: y1, x2: x2, y2: y2, from_end: fromEnd, opening: opening)
    }

    /// `command` : la commande qui ouvre, dans le repère de la surface.
    /// `resuming` : le geste interrompu, et l'instant (ms) où il l'est.
    public static func open(_ size: CGSize, chamfer: CGFloat = 0, command: CGRect? = nil, resuming: (MotionFront, Double)? = nil) -> MotionFront {
        plan(size, chamfer, command, resuming, kn_front_open)
    }

    public static func close(_ size: CGSize, chamfer: CGFloat = 0, command: CGRect? = nil, resuming: (MotionFront, Double)? = nil) -> MotionFront {
        plan(size, chamfer, command, resuming, kn_front_close)
    }

    private static func plan(_ size: CGSize, _ chamfer: CGFloat, _ command: CGRect?, _ resuming: (MotionFront, Double)?,
                             _ call: (Double, Double, Double, UnsafePointer<KnArea>?, UnsafePointer<KnFront>?, Double) -> KnFront) -> MotionFront {
        var area = KnArea(command ?? .zero), front = resuming?.0.raw ?? KnFront()
        return withUnsafePointer(to: &area) { a in
            withUnsafePointer(to: &front) { f in
                MotionFront(call(size.width, size.height, chamfer, command == nil ? nil : a, resuming == nil ? nil : f, resuming?.1 ?? 0))
            }
        }
    }

    public func distance(at ms: Double) -> Double { kn_front_distance(raw, ms) }
    /// L'opacité du trait à l'ouverture, de la surface entière à la fermeture.
    public func fade(at ms: Double) -> Double { kn_front_fade(raw, ms) }
    public func item(_ area: CGRect, at ms: Double) -> MotionArrival { MotionArrival(kn_front_item(raw, KnArea(area), ms)) }
}

/// Où en est un élément qui arrive ou qui part.
public struct MotionArrival: Equatable, Sendable {
    public let opacity: Double
    public let offset: CGSize

    fileprivate init(_ a: KnArrival) {
        opacity = a.opacity
        offset = CGSize(width: a.dx, height: a.dy)
    }

    /// Le `index`-ième élément d'une liste qui arrive seule.
    public static func list(_ index: Int, at ms: Double) -> MotionArrival { MotionArrival(kn_cascade_item(UInt(max(0, index)), false, false, ms)) }
    /// Le contenu neuf d'une page ; `back` : un retour.
    public static func page(_ index: Int, back: Bool = false, at ms: Double) -> MotionArrival { MotionArrival(kn_cascade_item(UInt(max(0, index)), true, back, ms)) }
    /// Le contenu d'un détail qui se déplie.
    public static func detail(_ index: Int, at ms: Double) -> MotionArrival { MotionArrival(kn_expand_item(UInt(max(0, index)), ms)) }
    /// L'ancien contenu d'une page qui part.
    public static func leaving(back: Bool = false, at ms: Double) -> MotionArrival { MotionArrival(kn_swap_leaving(back, ms)) }
}

private extension KnArea {
    init(_ r: CGRect) { self.init(x: r.minX, y: r.minY, width: r.width, height: r.height) }
}
