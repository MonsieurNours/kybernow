// « Statistiques » : la latence en grand, le trajet d'une image, deux courbes
// et les nombres (docs/refonte-0.90/SESSION.md). Le plâtre pour l'ordinateur,
// le trait pour le réseau, le cristal pour cet appareil.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct FigureFacts {
    enum Place: CaseIterable { case computer, network, here }
    struct Step { let place: Place; let name: String; let ms: Double?; var help = "" }
    struct Curve {
        let name: String
        /// Les trente dernières secondes, la plus récente à la fin ; nil : rien de mesuré.
        var values: [Double?]
        /// Le trait pointillé : une image, ou le débit visé.
        var guide: Double
        let guideName: String
        let say: (Double) -> String
    }
    var latency: Double?
    var frame: Double
    var steps: [Step]
    var curves: [Curve]
    var rows: [(name: String, value: String)]
    var pinned: Bool
    /// « Connexion directe » hors de chez soi.
    var direct: PictureFacts.Toggle?
}

enum FigureAction { case pin(Bool), direct(Bool) }

struct FiguresPanel: View {
    let facts: FigureFacts
    var narrow = false
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (FigureAction) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.sessionTouch) private var touch

    @Environment(\.sessionSizes) private var sizes
    static func number(_ v: Double) -> String { String(format: "%.1f", v).replacingOccurrences(of: ".", with: Ecran.comma) }
    @Environment(\.knUnit) private var u

    var body: some View {
        SessionPanel(title: t("statistics.statistics"), width: narrow ? 465 : 855, maxHeight: maxHeight, close: close) {
            if narrow || touch != nil { VStack(alignment: .leading, spacing: 18 * u) { path.knPiece(); numbers.knPiece() } } else {
                HStack(alignment: .top, spacing: 30 * u) { path.frame(width: sizes.tele ? 435 * u : 392.25).knPiece(); numbers.knPiece() }
            }
        }
    }

    // MARK: Le trajet

    private var path: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 5.25 * u) {
                KNText(facts.latency.map(Self.number) ?? "–", .custom(49.5, weight: 620, width: 118, leading: 1, tracking: -0.035).looseDigits(), maxLines: 1).fixedSize()
                KNText("ms", .custom(19.5, weight: 560, leading: 1.35), maxLines: 1).fixedSize()
                KNText(t("statistics.fromCaptureToYourScreen"), .panelText, color: SessionInk.quiet, maxLines: touch == nil ? 1 : 2).padding(.leading, 6 * u)
            }
            .frame(height: touch == nil ? 49.5 * u : nil, alignment: .top)
            .accessibilityElement(children: .combine)
            cascade.padding(.top, 22.5 * u)
            VStack(spacing: 0) {
                if let d = facts.direct {
                    PanelRow(name: Ecran.settings("setting.directe.label"), help: d.help, ruled: false) { PanelSwitch(label: Ecran.settings("setting.directe.label"), on: d.on, enabled: d.enabled) { act(.direct($0)) } }
                    PanelHair(ink: SessionInk.line).padding(.top, 18 * u)
                }
                PanelRow(name: t("statistics.keepOnScreen"), ruled: false) { PanelSwitch(label: t("statistics.keepOnScreen"), on: facts.pinned) { act(.pin($0)) } }
            }
            .padding(.top, 1)
            .overlay(alignment: .top) { PanelHair(ink: SessionInk.line) }
            .padding(.top, 18 * u)
        }
    }

    private var cascade: some View {
        let total = facts.steps.reduce(0) { $0 + ($1.ms ?? 0) }, span = max(total * 1.08, facts.frame * 1.12)
        return VStack(alignment: .leading, spacing: 11.25 * u) {
            ForEach(FigureFacts.Place.allCases, id: \.self) { place in
                let steps = facts.steps.filter { $0.place == place }
                VStack(alignment: .leading, spacing: 0) {
                    if steps.count > 1 {
                        HStack {
                            KNText(t(place == .computer ? "statistics.onTheComputer" : "statistics.onThisDevice"), .custom(13.8, weight: 600, leading: 1.35), maxLines: 1)
                            Spacer(minLength: 0)
                            KNText(steps.allSatisfy { $0.ms == nil } ? "–" : Self.number(steps.reduce(0) { $0 + ($1.ms ?? 0) }), .custom(11.592, leading: 1.35, tracking: -0.035, mono: true), color: SessionInk.quiet, maxLines: 1).fixedSize()
                        }
                    }
                    ForEach(steps, id: \.name) { step in
                        let from = facts.steps.prefix { $0.name != step.name }.reduce(0) { $0 + ($1.ms ?? 0) }
                        HStack(spacing: 0) {
                            KNText(step.name, .custom(13.8, weight: place == .network ? 600 : 400, leading: 1.35), color: place == .network ? kn.text : SessionInk.quiet, maxLines: 1)
                                .frame(width: 85.56 * u, alignment: .leading)
                            GeometryReader { g in
                                RoundedRectangle(cornerRadius: 2).fill(place == .computer ? kn.plaster : place == .network ? .white : kn.accent)
                                    .frame(width: max(3, (step.ms ?? 0) / span * g.size.width), height: sizes.bar)
                                    .offset(x: from / span * g.size.width, y: 24.15 * u / 2 - sizes.bar / 2)
                                    .opacity(step.ms == nil ? 0 : 1)
                            }
                            KNText(step.ms.map(Self.number) ?? "–", .custom(11.592, leading: 1.35, tracking: -0.035, mono: true), maxLines: 1).fixedSize()
                                .frame(width: 40.02 * u, alignment: .trailing)
                        }
                        .frame(height: 24.15 * u)
                        .knHelp(step.help)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(Text(verbatim: "\(step.name), \(step.ms.map(Self.number) ?? "–") ms"))
                    }
                }
            }
        }
        .padding(.top, 19.5 * u)
        .background(alignment: .topLeading) {
            // Le temps d'une image, d'un trait pointillé.
            GeometryReader { g in
                let x = 85.56 * u + (g.size.width - (85.56 + 40.02) * u) * facts.frame / span
                Path { p in p.move(to: CGPoint(x: x, y: 19 * u)); p.addLine(to: CGPoint(x: x, y: g.size.height)) }
                    .stroke(KN.color(KN.Fixed.sessionLine, 0.42), style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
                KNText(t("statistics.n1Frame"), .custom(12.6, leading: 1.35), color: SessionInk.quiet, maxLines: 1).fixedSize().position(x: x, y: 8.5 * u)
            }
            .accessibilityHidden(true)
        }
    }

    // MARK: Les courbes et les nombres

    private var numbers: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(facts.curves.enumerated()), id: \.offset) { i, c in FigureCurve(curve: c).padding(.top, i > 0 ? 15 * (sizes.tele ? u : 1) : 0) }
            Grid(alignment: .leading, horizontalSpacing: 16.56 * u, verticalSpacing: 0) {
                ForEach(facts.rows, id: \.name) { row in
                    GridRow {
                        KNText(row.name, .custom(13.8, leading: 1.35), color: SessionInk.quiet, maxLines: 1).fixedSize()
                        KNText(row.value, .custom(13.8, leading: 1.35), align: .trailing).frame(maxWidth: .infinity, alignment: .trailing)
                    }
                    .padding(.vertical, 2.76 * u)
                    .accessibilityElement(children: .combine)
                }
            }
            .padding(.top, 13.8 * u).padding(.bottom, 4.14 * u)
        }
    }
}

/// Une mesure par seconde, la dernière à droite ; survolée, elle dit sa valeur.
struct FigureCurve: View {
    let curve: FigureFacts.Curve
    @State private var at: Int?
    @Environment(\.kn) private var kn
    @Environment(\.sessionSizes) private var sizes
    @Environment(\.knUnit) private var u

    var body: some View {
        let known = curve.values.compactMap { $0 }, top = max(known.max() ?? 0, curve.guide, 0.001) * 1.18
        let mean = known.isEmpty ? 0 : known.reduce(0, +) / Double(known.count)
        // Le nom du repère passe dessous quand la courbe le touche.
        let below = curve.guideName == t("statistics.n1Frame") && abs(mean / max(0.001, curve.guide) - 1.05) < 0.3
        VStack(alignment: .leading, spacing: 5.25 * u) {
            HStack(alignment: .firstTextBaseline, spacing: 7.5 * u) {
                KNText(curve.name, .custom(15, weight: 600, leading: 1.35), maxLines: 1).fixedSize()
                KNText(t("statistics.last30Seconds"), .custom(13.05, leading: 1.35), color: SessionInk.quiet, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                KNText(curve.values.last.flatMap { $0 }.map(curve.say) ?? "–", .figure(12.6), maxLines: 1).fixedSize()
            }
            GeometryReader { g in
                let w = g.size.width, h = g.size.height - 1, n = max(1, curve.values.count - 1)
                let y = { (v: Double) in h - v / top * h }
                let points = curve.values.enumerated().compactMap { i, v in v.map { CGPoint(x: CGFloat(i) / CGFloat(n) * w, y: y($0)) } }
                Canvas { ctx, _ in
                    if let first = points.first, let last = points.last {
                        var area = Path(); area.move(to: CGPoint(x: first.x, y: h)); area.addLines([CGPoint(x: first.x, y: h)] + points + [CGPoint(x: last.x, y: h)]); area.closeSubpath()
                        ctx.fill(area, with: .color(kn.accent.opacity(0.13)))
                    }
                    var guide = Path(); guide.move(to: CGPoint(x: 0, y: y(curve.guide))); guide.addLine(to: CGPoint(x: w, y: y(curve.guide)))
                    ctx.stroke(guide, with: .color(SessionInk.quiet), style: StrokeStyle(lineWidth: 1.5, dash: [6, 4]))
                    var line = Path(); line.addLines(points)
                    ctx.stroke(line, with: .color(kn.accent), style: StrokeStyle(lineWidth: 2, lineJoin: .round))
                }
                KNText(curve.guideName, .custom(12, leading: 1.2), color: SessionInk.quiet, maxLines: 1).fixedSize()
                    .offset(y: y(curve.guide) + (below ? 1.73 : -14.98) * u)
                if let last = points.last, curve.values.last.flatMap({ $0 }) != nil {
                    Circle().fill(KN.color(0x0B0F14)).frame(width: 12, height: 12).overlay { Circle().fill(kn.accent).frame(width: 8, height: 8) }.position(x: w, y: last.y)
                }
                if let i = at, let v = curve.values[i] {
                    let x = CGFloat(i) / CGFloat(n) * w
                    Rectangle().fill(.white).frame(width: 1, height: h).position(x: x, y: h / 2)
                    KNText("\(curve.say(v)) · \(t("statistics.sAgo", ["n": "\(n - i)"]))", .custom(12.6, leading: 1.35), color: KN.color(0x05070A), maxLines: 1).fixedSize()
                        .padding(.vertical, 3.15 * u).padding(.horizontal, 6.93 * u)
                        .background(KN.color(0xE3EDF0), in: RoundedRectangle(cornerRadius: 5))
                        .fixedSize().frame(width: 0, alignment: i > n * 3 / 5 ? .trailing : .leading).offset(x: x + (i > n * 3 / 5 ? -6 : 6), y: -25)
                }
                #if !os(tvOS)
                Color.clear.contentShape(Rectangle()).onContinuousHover { p in
                    if case let .active(q) = p { at = min(n, max(0, Int((q.x / w * CGFloat(n)).rounded()))) } else { at = nil }
                }
                #endif
            }
            .frame(height: sizes.curve)
            .overlay(alignment: .bottom) { PanelHair(ink: SessionInk.line) }
            .padding(.trailing, 5.25 * u)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(curve.name), \(curve.values.last.flatMap { $0 }.map(curve.say) ?? "–")"))
    }
}

/// « Garder à l'écran » : trois nombres en bas à droite, sans flou (recalculé
/// à chaque image de la vidéo, il ferait tomber la cadence).
struct PinnedFigures: View {
    let items: [String]
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 16.5 * u) { ForEach(items, id: \.self) { KNText($0, .figure(12.6), maxLines: 1).fixedSize() } }
            .padding(.vertical, 6.75 * u).padding(.horizontal, 12 * u)
            .background(KN.color(KN.Fixed.sessionGlass, 0.88), in: RoundedRectangle(cornerRadius: 6))
            .accessibilityElement(children: .combine)
    }
}
