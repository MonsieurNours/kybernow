// Les formes de la 0.90 : rectangle au coin bas droit coupé à 45°, voyant.

import SwiftUI

/// Rectangle arrondi dont le coin bas droit peut être coupé à 45°.
struct KNCutShape: InsettableShape {
    var radius: CGFloat
    /// Côté du coin coupé ; 0 : arrondi comme les autres.
    var chamfer: CGFloat = 0
    var inset: CGFloat = 0

    func inset(by amount: CGFloat) -> KNCutShape {
        var s = self
        s.inset += amount
        return s
    }

    func path(in rect: CGRect) -> Path {
        let r0 = rect.insetBy(dx: inset, dy: inset)
        let r = max(0, min(radius - inset, min(r0.width, r0.height) / 2))
        guard chamfer > 0 else { return Path(roundedRect: r0, cornerRadius: r, style: .circular) }
        // Un trait posé en retrait suit la coupe à la même distance.
        let c = max(0, chamfer - inset * (2 - 2.squareRoot()))
        var p = Path()
        p.move(to: CGPoint(x: r0.minX + r, y: r0.minY))
        p.addLine(to: CGPoint(x: r0.maxX - r, y: r0.minY))
        p.addArc(center: CGPoint(x: r0.maxX - r, y: r0.minY + r), radius: r, startAngle: .degrees(-90), endAngle: .degrees(0), clockwise: false)
        p.addLine(to: CGPoint(x: r0.maxX, y: r0.maxY - c))
        p.addLine(to: CGPoint(x: r0.maxX - c, y: r0.maxY))
        p.addLine(to: CGPoint(x: r0.minX + r, y: r0.maxY))
        p.addArc(center: CGPoint(x: r0.minX + r, y: r0.maxY - r), radius: r, startAngle: .degrees(90), endAngle: .degrees(180), clockwise: false)
        p.addLine(to: CGPoint(x: r0.minX, y: r0.minY + r))
        p.addArc(center: CGPoint(x: r0.minX + r, y: r0.minY + r), radius: r, startAngle: .degrees(180), endAngle: .degrees(270), clockwise: false)
        p.closeSubpath()
        return p
    }
}

/// Un picto de la grille de 24, à la taille du texte qu'il accompagne.
struct KNIcon: View {
    let icon: KN.Icon
    /// Côté du picto, en points.
    let side: CGFloat
    var color: Color?
    var filled = false
    @Environment(\.kn) private var kn

    init(_ icon: KN.Icon, side: CGFloat, color: Color? = nil, filled: Bool = false) {
        self.icon = icon
        self.side = side
        self.color = color
        self.filled = filled
    }

    /// Le côté d'un picto posé dans un texte de cette taille (1,32 fois).
    static func side(for text: CGFloat) -> CGFloat { text * KN.Size.iconScale }

    var body: some View {
        KNIconShape(icon: icon)
            .fill(filled ? AnyShapeStyle(color ?? kn.text) : AnyShapeStyle(.clear))
            .overlay {
                if !filled {
                    KNIconShape(icon: icon).stroke(color ?? kn.text, style: StrokeStyle(lineWidth: KN.Size.iconStroke * side / 24, lineCap: .butt, lineJoin: .miter, miterLimit: 4))
                }
            }
            .frame(width: side, height: side)
            .accessibilityHidden(true)
    }
}

extension View {
    /// Pose un petit dessin sur des pixels entiers, où que tombe sa ligne :
    /// un trait d'un point y reste net, comme dans un navigateur.
    func knPixelSnap() -> some View {
        modifier(KNPixelSnap())
    }
}

private struct KNPixelSnap: ViewModifier {
    @Environment(\.displayScale) private var scale
    func body(content: Content) -> some View {
        let scale = scale
        content.visualEffect { c, geo in
            let o = geo.frame(in: .global).origin
            return c.offset(x: (o.x * scale).rounded() / scale - o.x, y: (o.y * scale).rounded() / scale - o.y)
        }
    }
}

private struct KNIconShape: Shape {
    let icon: KN.Icon
    func path(in rect: CGRect) -> Path {
        KNIconCache.path(icon).applying(CGAffineTransform(translationX: rect.minX, y: rect.minY).scaledBy(x: rect.width / 24, y: rect.height / 24))
    }
}

/// Un tracé lu une fois.
private enum KNIconCache {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var paths: [KN.Icon: Path] = [:]
    static func path(_ i: KN.Icon) -> Path {
        lock.withLock {
            if let p = paths[i] { return p }
            let p = i.path
            paths[i] = p
            return p
        }
    }
}

/// L'état d'un ordinateur : plein, en ligne ; à moitié, en attente ; vide,
/// éteint. Toujours à côté d'un mot, jamais seul.
struct KNDot: View {
    enum State { case on, waiting, off, warning }
    let state: State
    /// Taille du texte voisin.
    var text: CGFloat = 16
    @Environment(\.kn) private var kn
    @Environment(\.displayScale) private var scale

    var body: some View {
        let side = (text * KN.Size.dotScale * scale).rounded() / scale
        let color = switch state { case .on: kn.ok; case .waiting: kn.accent; case .off: kn.faint; case .warning: kn.warn }
        RoundedRectangle(cornerRadius: KN.Radius.dot, style: .circular)
            .strokeBorder(color, lineWidth: 1.5)
            .background {
                let inner = RoundedRectangle(cornerRadius: KN.Radius.dot, style: .circular)
                switch state {
                case .on, .warning: inner.fill(color)
                case .waiting: inner.fill(LinearGradient(stops: [.init(color: color, location: 0.5), .init(color: .clear, location: 0.5)], startPoint: .topLeading, endPoint: .bottomTrailing))
                case .off: EmptyView()
                }
            }
            .frame(width: side, height: side)
            .knPixelSnap()
            // L'ombre du mot voisin ne passe pas dessus.
            .zIndex(1)
            .accessibilityHidden(true)
    }
}

extension View {
    /// L'ombre portée d'une surface, comme `box-shadow` : rien sous la surface
    /// elle-même, donc rien ne fonce ses bords ni un fond translucide.
    /// `blur` : le flou des maquettes ; `y` : son décalage.
    func knShadow<S: Shape>(_ shape: S, _ color: Color, blur: CGFloat, y: CGFloat) -> some View {
        background {
            shape.fill(.black)
                .shadow(color: color, radius: blur / 2, y: y)
                .mask {
                    Rectangle().padding(-(blur + y))
                        .overlay { shape.fill(.black).blendMode(.destinationOut) }
                        .compositingGroup()
                }
                .allowsHitTesting(false)
        }
    }
}
