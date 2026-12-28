// La marque d'une étape de connexion (docs/plongee.md, « Les étapes ») : les
// deux moitiés du symbole et leur coupe, à l'état que donne `CrystalSteps`.
// Couleurs et tracés : `KNPalette` (apps/apple/Cristal) et KyberNowTokens.swift.

import SwiftUI

struct KNStepMark: View {
    let row: CrystalSteps.Row
    /// Côté de la marque : `KN.StepMark.size` fois la taille du texte.
    let side: CGFloat
    @Environment(\.kn) private var kn

    init(_ row: CrystalSteps.Row, side: CGFloat) {
        self.row = row
        self.side = side
    }

    /// La couleur du texte de la ligne, à lui donner aussi.
    static func ink(_ row: CrystalSteps.Row, _ kn: KNPalette) -> Color {
        mix([(todo(kn), 1 - row.now - row.done), (KN.Colors.text.hex(dark: kn.dark), row.now), (done(kn), row.done)])
    }

    private static func todo(_ kn: KNPalette) -> UInt32 { kn.dark ? KN.StepMark.todoDark : KN.StepMark.todoLight }
    private static func done(_ kn: KNPalette) -> UInt32 { kn.dark ? KN.StepMark.doneDark : KN.StepMark.doneLight }
    private static func mix(_ parts: [(UInt32, Double)]) -> Color {
        func c(_ s: UInt32) -> Double { parts.reduce(0) { $0 + Double($1.0 >> s & 0xFF) / 255 * $1.1 } }
        return Color(.sRGB, red: c(16), green: c(8), blue: c(0), opacity: 1)
    }

    var body: some View {
        // Les halos débordent de la marque : la toile est plus grande qu'elle.
        // Un nombre entier de points : la toile tombe sur les pixels, la marque reste à sa place exacte.
        let spill = side.rounded(.up)
        Canvas { ctx, _ in
            ctx.translateBy(x: spill, y: spill)
            let m = KN.StepMark.margin, k = side / (48 + 2 * m)
            ctx.scaleBy(x: k, y: k)
            ctx.translateBy(x: m, y: m)
            let accent = kn.tint.accent.hex(dark: kn.dark)
            func half(_ d: String, _ v: (accent: Double, fill: Double)) {
                let p = KN.path(d), rest = 1 - v.accent
                let color = Self.mix([(Self.todo(kn), (1 - row.now - row.done) * rest), (KN.Colors.text.hex(dark: kn.dark), row.now * rest), (Self.done(kn), row.done * rest), (accent, v.accent)])
                ctx.fill(p, with: .color(color.opacity(v.fill)))
                ctx.stroke(p, with: .color(color), lineWidth: KN.StepMark.outline)
            }
            half(KN.Mark.topLeft, row.plaster)
            half(KN.Mark.bottomRight, row.crystal)
            let c = KN.StepMark.cut
            func cut(_ a: Double, _ b: Double) -> Path {
                func at(_ p: Double) -> CGPoint { CGPoint(x: c[0] + (c[2] - c[0]) * p, y: c[1] + (c[3] - c[1]) * p) }
                return Path { $0.move(to: at(a)); $0.addLine(to: at(b)) }
            }
            if row.line > 0 { ctx.stroke(cut(0, 1), with: .color(KN.color(accent, row.line)), style: StrokeStyle(lineWidth: KN.StepMark.line, lineCap: .round)) }
            let l = row.light
            guard l.alpha > 0, l.to > l.from else { return }
            ctx.opacity = l.alpha
            // `drop-shadow` compte en points : ramené à la grille.
            for r in KN.StepMark.glow { ctx.addFilter(.shadow(color: kn.sheath, radius: r / k)) }
            ctx.stroke(cut(l.from, l.to), with: .color(kn.beam), style: StrokeStyle(lineWidth: KN.StepMark.light, lineCap: .round))
        }
        .frame(width: side + 2 * spill, height: side + 2 * spill)
        .padding(-spill)
        .accessibilityHidden(true)
    }
}
