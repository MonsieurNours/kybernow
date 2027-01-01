// La manette dessinée : la même silhouette pour les touches et pour les
// intensités (docs/refonte-0.90/cristal/jeux.js, `manetteH`). Une touche choisie s'allume.

import SwiftUI

/// Les tracés communs (jeux.js, `manetteH`).
enum PadShape {
    static let body = KN.path("M250 128C330 112 405 116 500 116C595 116 670 112 750 128C846 142 884 196 908 292C938 412 954 522 906 572C868 608 818 590 780 530C748 480 718 464 658 464L342 464C282 464 252 480 220 530C182 590 132 608 94 572C46 522 62 412 92 292C116 196 154 142 250 128Z")
    static let l2 = KN.path("M176 100C184 44 214 26 256 26C300 26 322 50 326 98Z")
    static let r2 = KN.path("M824 100C816 44 786 26 744 26C700 26 678 50 674 98Z")
    static let l1 = KN.path("M156 142C190 108 270 98 346 104L342 124C272 118 204 124 164 156Z")
    static let r1 = KN.path("M844 142C810 108 730 98 654 104L658 124C728 118 796 124 836 156Z")
    static let touchpad = KN.path("M398 142L602 142L590 268Q588 282 574 282L426 282Q412 282 410 268Z")
    static let arrow = KN.path("M-20 -66Q-20 -74 -12 -74L12 -74Q20 -74 20 -66L20 -34L0 -14L-20 -34Z")
}

#if !os(tvOS)
struct ConsolePad: View {
    /// L'action éclairée (« cross », « left_stick_up »…).
    var aimed: String?
    /// Une touche cliquée sur le dessin.
    var pick: ((String) -> Void)?
    @Environment(\.kn) private var kn

    private static let buttons: [(id: String, x: CGFloat, y: CGFloat)] = [("cross", 765, 306), ("circle", 831, 240), ("square", 699, 240), ("triangle", 765, 174)]
    private static let arrows: [(id: String, turn: CGFloat)] = [("dpad_up", 0), ("dpad_right", 90), ("dpad_down", 180), ("dpad_left", 270)]
    /// Où cliquer, en unités du dessin.
    private static let spots: [(id: String, x: CGFloat, y: CGFloat, r: CGFloat)] = [
        ("cross", 765, 306, 34), ("circle", 831, 240, 34), ("square", 699, 240, 34), ("triangle", 765, 174, 34),
        ("dpad_up", 235, 192, 28), ("dpad_down", 235, 288, 28), ("dpad_left", 187, 240, 28), ("dpad_right", 283, 240, 28),
        ("l3", 372, 384, 62), ("r3", 628, 384, 62), ("ps", 500, 384, 24), ("create", 358, 173, 24), ("options", 642, 173, 24),
        ("l1", 250, 122, 40), ("r1", 750, 122, 40), ("l2", 250, 62, 40), ("r2", 750, 62, 40), ("touchpad", 500, 210, 90),
    ]

    var body: some View {
        GeometryReader { g in
            let k = g.size.width / 1000
            Canvas { c, _ in c.scaleBy(x: k, y: k); draw(&c) }
                .contentShape(Rectangle())
                .onTapGesture { p in
                    guard let pick else { return }
                    if let s = Self.spots.first(where: { hypot($0.x - p.x / k, $0.y - p.y / k) <= $0.r }) { pick(s.id) }
                }
        }
        .aspectRatio(1000 / 620, contentMode: .fit)
        .accessibilityHidden(true)
    }

    private func on(_ id: String) -> Bool {
        switch id {
        case "ls": aimed?.hasPrefix("left_stick") == true || aimed == "l3"
        case "rs": aimed?.hasPrefix("right_stick") == true || aimed == "r3"
        default: aimed == id
        }
    }

    private func draw(_ c: inout GraphicsContext) {
        let line = kn.muted, lit = kn.accent
        func paint(_ p: Path, _ id: String, _ fill: Color, _ width: CGFloat) {
            c.fill(p, with: .color(fill))
            if on(id) { c.fill(p, with: .color(lit.opacity(0.28))) }
            c.stroke(p, with: .color(on(id) ? lit : line), style: StrokeStyle(lineWidth: on(id) ? 4.5 : width, lineJoin: .round))
        }
        func words(_ s: String, _ x: CGFloat, _ y: CGFloat, _ size: CGFloat) {
            c.draw(Text(verbatim: s).font(Font(KNStyle.custom(size, weight: 640).font())).foregroundStyle(kn.textSecond), at: CGPoint(x: x, y: y - size * 0.36))
        }
        func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) -> Path { Path(ellipseIn: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r)) }

        paint(PadShape.l2, "l2", kn.surface, 2.5); words("L2", 250, 68, 23)
        paint(PadShape.r2, "r2", kn.surface, 2.5); words("R2", 750, 68, 23)
        paint(PadShape.l1, "l1", kn.relief, 2.5); paint(PadShape.r1, "r1", kn.relief, 2.5)
        paint(PadShape.body, "", kn.surface, 2.5)
        paint(PadShape.touchpad, "touchpad", kn.relief, 2)
        for (id, x) in [("create", 348.0), ("options", 632.0)] { paint(Path(roundedRect: CGRect(x: x, y: 150, width: 20, height: 46), cornerRadius: 10, style: .circular), id, kn.relief, 2) }
        paint(circle(500, 384, 21), "ps", kn.relief, 2)
        for a in Self.arrows { paint(PadShape.arrow.applying(CGAffineTransform(translationX: 235, y: 240).rotated(by: a.turn * .pi / 180)), a.id, kn.relief, 2) }
        for b in Self.buttons {
            paint(circle(b.x, b.y, 32), b.id, kn.relief, 2)
            var sign = Path()
            switch b.id {
            case "cross": sign.move(to: CGPoint(x: b.x - 13, y: b.y - 13)); sign.addLine(to: CGPoint(x: b.x + 13, y: b.y + 13)); sign.move(to: CGPoint(x: b.x + 13, y: b.y - 13)); sign.addLine(to: CGPoint(x: b.x - 13, y: b.y + 13))
            case "circle": sign = circle(b.x, b.y, 15)
            case "square": sign = Path(CGRect(x: b.x - 13, y: b.y - 13, width: 26, height: 26))
            default: sign.addLines([CGPoint(x: b.x, y: b.y - 16), CGPoint(x: b.x + 16, y: b.y + 11), CGPoint(x: b.x - 16, y: b.y + 11)]); sign.closeSubpath()
            }
            c.stroke(sign, with: .color(kn.textSecond), lineWidth: 3.4)
        }
        for (id, x) in [("ls", 372.0), ("rs", 628.0)] {
            c.fill(circle(x, 384, 62), with: .color(kn.band)); c.stroke(circle(x, 384, 62), with: .color(line), lineWidth: 2)
            paint(circle(x, 384, 42), id, kn.relief, 2.5)
            c.stroke(circle(x, 384, 27), with: .color(line), lineWidth: 1.5)
        }
    }
}
#endif
