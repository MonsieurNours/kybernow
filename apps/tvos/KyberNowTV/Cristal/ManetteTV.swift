// La manette dessinée, à la télé (docs/refonte-0.90/cristal/jeux.js,
// `manetteH`) : la silhouette commune, aux signes du modèle. Les touches tenues
// s'allument, les gâchettes se remplissent, les sticks suivent, et ce qui a déjà
// été essayé garde un trait vert.

import KyberKit
import SwiftUI

/// Ce que fait la manette, à un instant.
struct TVPadLive: Equatable {
    /// Les touches tenues (`PadButton.name`, « touchpad »).
    var held: Set<String> = []
    var left = CGPoint.zero
    var right = CGPoint.zero
    var l2 = 0.0
    var r2 = 0.0
    var tilt: CGPoint?
}

extension TVPadLive {
    init(_ l: GamepadBridge.Live) {
        self.init(held: l.pressed, left: l.leftStick, right: l.rightStick, l2: Double(l.leftTrigger), r2: Double(l.rightTrigger), tilt: l.tilt)
    }
}

/// Ce qui bouge trente fois par seconde, à part : seuls le dessin et les chiffres le lisent, la page ne se refait pas.
@MainActor @Observable final class TVPadsMotion {
    var live: [UInt32: TVPadLive] = [:]
    /// La fin du chemin de chaque stick, de -1 à 1.
    var trails: [[CGPoint]] = [[], []]
    /// De 0 à 1 : Rond tenu.
    var leaving = 0.0
    init(_ live: [UInt32: TVPadLive] = [:]) { self.live = live }
}

struct TVPadDrawing: View {
    var live = TVPadLive()
    let xbox: Bool
    /// Ce stick bouge tout seul.
    var drifts: PadSticks.Side?
    /// Déjà essayées.
    var seen: Set<String> = []
    /// La fin du chemin de chaque stick, de -1 à 1.
    var trails: [[CGPoint]] = [[], []]
    @Environment(\.kn) private var kn

    var body: some View {
        GeometryReader { g in
            Canvas { c, _ in
                c.scaleBy(x: g.size.width / 1000, y: g.size.width / 1000)
                draw(&c)
            }
        }
        .aspectRatio(1000 / 620, contentMode: .fit)
        .accessibilityHidden(true)
    }

    private func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) -> Path { Path(ellipseIn: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r)) }

    private func draw(_ c: inout GraphicsContext) {
        func on(_ id: String) -> Bool { live.held.contains(id) }
        func word(_ s: String, _ x: CGFloat, _ base: CGFloat, _ size: CGFloat, _ color: Color) {
            c.draw(Text(verbatim: s).font(Font(KNStyle.custom(size, weight: 640).font())).foregroundStyle(color), at: CGPoint(x: x, y: base - size * 0.36))
        }
        /// Une touche : pleine quand elle est tenue, un trait vert quand elle a été essayée.
        func key(_ p: Path, _ id: String, _ rest: Color, _ width: CGFloat) {
            c.fill(p, with: .color(on(id) ? kn.fill : rest))
            c.stroke(p, with: .color(seen.contains(id) ? kn.ok : on(id) ? kn.fill : kn.muted), style: StrokeStyle(lineWidth: seen.contains(id) ? 4 : width, lineJoin: .round))
        }
        for (p, id, v, x) in [(PadShape.l2, "l2", live.l2, CGFloat(250)), (PadShape.r2, "r2", live.r2, 750)] {
            c.fill(p, with: .color(kn.surface))
            if v > 0 { c.drawLayer { l in l.clip(to: p); l.fill(Path(CGRect(x: x - 110, y: 102 - 82 * v, width: 220, height: 82)), with: .color(kn.fill)) } }
            c.stroke(p, with: .color(seen.contains(id) ? kn.ok : kn.muted), style: StrokeStyle(lineWidth: seen.contains(id) ? 4 : 2.5, lineJoin: .round))
            word(xbox ? (id == "l2" ? "LT" : "RT") : id.uppercased(), x, 68, 23, v > 0.02 ? .white : kn.textSecond)
        }
        key(PadShape.l1, "leftShoulder", kn.surface, 2.5)
        key(PadShape.r1, "rightShoulder", kn.surface, 2.5)
        c.fill(PadShape.body, with: .color(kn.surface))
        c.stroke(PadShape.body, with: .color(kn.muted), style: StrokeStyle(lineWidth: 2.5, lineJoin: .round))

        func bean(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ r: CGFloat) -> Path { Path(roundedRect: CGRect(x: x, y: y, width: w, height: h), cornerRadius: r, style: .circular) }
        if xbox {
            key(bean(474, 292, 52, 24, 12), "share", kn.relief, 2)
            key(circle(441, 249, 17), "back", kn.relief, 2)
            key(circle(559, 249, 17), "start", kn.relief, 2)
            key(circle(500, 184, 28), "guide", kn.relief, 2)
        } else {
            let pad = on("touchpad")
            c.fill(PadShape.touchpad, with: .color(kn.relief))
            c.stroke(PadShape.touchpad, with: .color(seen.contains("touchpad") ? kn.ok : pad ? kn.accent : kn.muted), style: StrokeStyle(lineWidth: pad || seen.contains("touchpad") ? 4 : 2, lineJoin: .round))
            if pad { c.fill(circle(500, 210, 17), with: .color(kn.accent)) }
            key(bean(348, 150, 20, 46, 10), "back", kn.relief, 2)
            key(bean(632, 150, 20, 46, 10), "start", kn.relief, 2)
            key(circle(500, 384, 21), "guide", kn.relief, 2)
        }
        let cross = xbox ? CGPoint(x: 372, y: 384) : CGPoint(x: 235, y: 240)
        for (id, turn) in [("dpadUp", 0.0), ("dpadRight", 90), ("dpadDown", 180), ("dpadLeft", 270)] {
            key(PadShape.arrow.applying(CGAffineTransform(translationX: cross.x, y: cross.y).rotated(by: turn * .pi / 180)), id, kn.relief, 2)
        }
        for (id, x, y) in [("a", CGFloat(765), CGFloat(306)), ("b", 831, 240), ("x", 699, 240), ("y", 765, 174)] {
            key(circle(x, y, 32), id, kn.relief, 2)
            let ink = on(id) ? Color.white : kn.textSecond
            if xbox { word(id.uppercased(), x, y + 10, 26, ink); continue }
            var sign = Path()
            switch id {
            case "a": sign.move(to: CGPoint(x: x - 13, y: y - 13)); sign.addLine(to: CGPoint(x: x + 13, y: y + 13)); sign.move(to: CGPoint(x: x + 13, y: y - 13)); sign.addLine(to: CGPoint(x: x - 13, y: y + 13))
            case "b": sign = circle(x, y, 15)
            case "x": sign = Path(CGRect(x: x - 13, y: y - 13, width: 26, height: 26))
            default: sign.addLines([CGPoint(x: x, y: y - 16), CGPoint(x: x + 16, y: y + 11), CGPoint(x: x - 16, y: y + 11)]); sign.closeSubpath()
            }
            c.stroke(sign, with: .color(ink), lineWidth: 3.4)
        }
        let left = xbox ? CGPoint(x: 235, y: 240) : CGPoint(x: 372, y: 384)
        stick(&c, left, live.left, "leftStick", trails[0], on, drifts == .left)
        stick(&c, CGPoint(x: 628, y: 384), live.right, "rightStick", trails[1], on, drifts == .right)
    }

    private func stick(_ c: inout GraphicsContext, _ o: CGPoint, _ v: CGPoint, _ id: String, _ trail: [CGPoint], _ on: (String) -> Bool, _ warns: Bool) {
        // Le haut d'un stick est positif pour la manette, négatif à l'écran.
        let x = v.x * 30, y = -v.y * 30, moves = hypot(x, y) > 2.4
        c.fill(circle(o.x, o.y, 62), with: .color(kn.band))
        c.stroke(circle(o.x, o.y, 62), with: .color(warns ? kn.warn : seen.contains(id) ? kn.ok : kn.muted), lineWidth: seen.contains(id) ? 4 : 2)
        if moves, !warns, trail.count > 1 {
            var p = Path()
            p.addLines(trail.map { CGPoint(x: o.x + $0.x * 58, y: o.y - $0.y * 58) })
            c.stroke(p, with: .color(kn.accent.opacity(0.75)), style: StrokeStyle(lineWidth: 3, lineJoin: .round))
        }
        let top = circle(o.x + x, o.y + y, 42)
        c.fill(top, with: .color(on(id) ? kn.fill : kn.relief))
        c.stroke(top, with: .color(warns ? kn.warn : on(id) ? kn.fill : moves ? kn.accent : kn.muted), lineWidth: moves ? 4 : 2.5)
        c.stroke(circle(o.x + x, o.y + y, 27), with: .color(kn.muted), lineWidth: 1.5)
    }
}
