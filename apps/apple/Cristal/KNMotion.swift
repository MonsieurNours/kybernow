// Les six gestes de la 0.90 dans SwiftUI (docs/mouvement.md). Le plan vient du
// cœur, une fois par geste (KyberKit, Motion.swift) ; ici, une horloge qui ne
// tourne que pendant le geste, la découpe à 45° et le trait de lumière.
//
//     KNSurface(shown: menu, from: frame) { Lignes() }      ouvrir et fermer
//     ligne.knItem()                                          arrive au passage du front
//     KNPage(id: page) { … }                                 passer
//     KNExpand(open: détail) { … }                           déplier
//     knMarker(…)                                            repère : KNChoice
//     élément.knListItem(i, since: date)                     cascade

import KyberKit
import SwiftUI

/// Le geste d'une surface : son plan, et le moment où il a commencé.
struct KNGesture: Equatable {
    var front: MotionFront
    var start: Date
    /// Ouverture neuve : les éléments arrivent aussi. Une reprise ne les rejoue pas.
    var arrivals: Bool

    func ms(_ now: Date) -> Double { now.timeIntervalSince(start) * 1000 }
    /// Le front fini, les derniers éléments peuvent encore arriver.
    var length: Double {
        arrivals ? max(front.duration, front.duration * KN.Motion.itemsDelayShare + KN.Motion.itemsDuration) : front.duration
    }
}

/// Ce que lit un élément pour arriver au passage du front.
struct KNFrontMoment: Equatable {
    var front: MotionFront
    var ms: Double
    static let space = "kn.front"
}

private struct KNFrontMomentKey: EnvironmentKey { static let defaultValue: KNFrontMoment? = nil }
extension EnvironmentValues {
    var knFront: KNFrontMoment? {
        get { self[KNFrontMomentKey.self] }
        set { self[KNFrontMomentKey.self] = newValue }
    }
}

private struct KNItem: ViewModifier {
    @Environment(\.knFront) private var moment
    func body(content: Content) -> some View {
        let m = moment
        content.visualEffect { c, geo in
            let a = m.map { $0.front.item(geo.frame(in: .named(KNFrontMoment.space)), at: $0.ms) }
            return c.opacity(a?.opacity ?? 1).offset(a?.offset ?? .zero)
        }
    }
}

extension View {
    /// Un élément d'une surface : il paraît quand le front passe.
    func knItem() -> some View { modifier(KNItem()) }
}

/// La découpe d'une surface pour une distance du front.
struct KNFrontClip: Shape {
    let front: MotionFront
    let distance: Double

    func path(in r: CGRect) -> Path {
        let w = r.width, h = r.height, d = distance, c = front.chamfer
        var p = Path()
        // Large : l'ombre portée d'une surface vit hors d'elle.
        if front.fromEnd {
            p.addLines([CGPoint(x: w, y: h - c), CGPoint(x: w, y: h - d), CGPoint(x: w - d, y: h), CGPoint(x: w - c, y: h)])
        } else {
            p.addLines([.zero, CGPoint(x: d, y: 0), CGPoint(x: 0, y: d)])
        }
        p.closeSubpath()
        return p
    }
}

/// Le trait de lumière qui mène le front : deux points d'épaisseur, deux lueurs.
struct KNFrontBeam: View {
    let front: MotionFront
    let distance: Double
    let opacity: Double
    @Environment(\.kn) private var kn

    var body: some View {
        Canvas { ctx, size in
            let e = distance - 2 * KN.Motion.frontInset
            var line = Path()
            // Les bouts débordent : les bords de la surface les arrêtent.
            let far = 60.0
            if front.fromEnd {
                line.move(to: CGPoint(x: size.width + far, y: size.height - e - far))
                line.addLine(to: CGPoint(x: size.width - e - far, y: size.height + far))
            } else {
                line.move(to: CGPoint(x: e + far, y: -far))
                line.addLine(to: CGPoint(x: -far, y: e + far))
            }
            func glow(_ spread: Double, _ blur: Double, _ alpha: Double) {
                ctx.drawLayer { l in
                    l.addFilter(.blur(radius: blur / 2))
                    l.stroke(line, with: .color(kn.sheath.opacity(alpha)), lineWidth: KN.Motion.frontThickness + 2 * spread)
                }
            }
            glow(4, 34, 0.45)
            glow(1, 10, 1)
            ctx.stroke(line, with: .color(kn.beam), lineWidth: KN.Motion.frontThickness)
        }
        .opacity(opacity)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Une surface qui naît de sa commande : menu, dialogue, panneau, avis.
/// Montée tant qu'elle se voit, retirée après sa fermeture ; rouverte pendant
/// qu'elle se ferme, elle repart d'où elle est.
struct KNSurface<Content: View>: View {
    let shown: Bool
    /// Le cadre de la commande, dans le repère nommé `space`.
    var from: CGRect?
    var space: String = KNStage.space
    var radius: CGFloat = KN.Radius.card
    var chamfer: CGFloat = 0
    /// On y tape dès l'ouverture : le champ ne doit pas être recréé à la fin du geste. Toujours vrai à la télé.
    var steady = false
    /// Prévenu quand la surface est retirée.
    var gone: () -> Void = {}
    @ViewBuilder let content: () -> Content

    @State private var mounted = false
    @State private var gesture: KNGesture?
    @State private var size: CGSize = .zero
    @State private var frame: CGRect = .zero
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.knCalm) private var calm
    @Environment(\.knPainted) private var painted
    private var reduce: Bool { reduceMotion || calm }
    @Environment(\.knFrozen) private var frozen
    @Environment(\.knUnit) private var u

    var body: some View {
        Group {
            if mounted || shown {
                TimelineView(.animation(paused: gesture == nil || frozen != nil)) { time in
                    drawn(at: frozen ?? gesture?.ms(time.date))
                }
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(space)) } action: { r in
                    // Figée (vitrine), elle garde la taille de son contenu : un texte arrivé après l'agrandit.
                    let first = size == .zero || frozen != nil && size != r.size
                    size = r.size
                    frame = r
                    if first, shown { open() }
                }
                .allowsHitTesting(shown)
                .accessibilityHidden(!shown)
                #if os(iOS)
                // Pendant qu'elle se ferme, Entrée n'est plus à elle.
                .transformEnvironment(\.knDefaultKeys) { if !shown { $0 = false } }
                #endif
                .onAppear { mounted = true }
            }
        }
        .onChange(of: shown) { _, on in if on { if size != .zero { open() } } else { close() } }
    }

    @ViewBuilder private func drawn(at ms: Double?) -> some View {
        #if os(tvOS)
        steadied(at: ms)
        #else
        if steady { steadied(at: ms) } else { swapped(at: ms) }
        #endif
    }

    /// Une seule vue, du début à la fin du geste.
    @ViewBuilder private func steadied(at ms: Double?) -> some View {
        let g = gesture
        let shape = KNCutShape(radius: radius * u, chamfer: chamfer * u)
        // Toujours les mêmes vues, avant, pendant et après le geste : recréées, elles perdraient le focus.
        let now: (g: KNGesture, ms: Double)? = if let g, let ms, !reduce { (g, ms) } else { nil }
        let d = now.map { $0.g.front.distance(at: $0.ms) } ?? 0
        content()
            .environment(\.knFront, now.flatMap { $0.g.front.opening && $0.g.arrivals ? KNFrontMoment(front: $0.g.front, ms: $0.ms) : nil })
            .coordinateSpace(.named(KNFrontMoment.space))
            .overlay { if let now, now.g.front.opening { KNFrontBeam(front: now.g.front, distance: d, opacity: now.g.front.fade(at: now.ms)).clipShape(shape) } }
            .clipShape(KNStillClip(clip: now.map { KNFrontClip(front: $0.g.front, distance: d) }))
            .opacity(now.map { $0.g.front.opening ? 1 : $0.g.front.fade(at: $0.ms) } ?? (size == .zero && !reduce && frozen == nil ? 0 : reduce && !shown ? 0 : 1))
            .animation(now == nil ? .linear(duration: (shown ? KN.Motion.reducedOpen : KN.Motion.reducedClose) / 1000) : nil, value: shown)
    }

    #if !os(tvOS)
    @ViewBuilder private func swapped(at ms: Double?) -> some View {
        let g = gesture
        let shape = KNCutShape(radius: radius * u, chamfer: chamfer * u)
        if let g, let ms, !reduce {
            let d = g.front.distance(at: ms)
            content()
                .environment(\.knFront, g.front.opening && g.arrivals ? KNFrontMoment(front: g.front, ms: ms) : nil)
                .coordinateSpace(.named(KNFrontMoment.space))
                .overlay {
                    if g.front.opening {
                        KNFrontBeam(front: g.front, distance: d, opacity: g.front.fade(at: ms)).clipShape(shape)
                    }
                }
                .clipShape(KNFrontClip(front: g.front, distance: d))
                .opacity(g.front.opening ? 1 : g.front.fade(at: ms))
        } else {
            content()
                .environment(\.knFront, nil)
                .coordinateSpace(.named(KNFrontMoment.space))
                // Pas encore mesurée : rien à montrer avant le début du geste.
                .opacity(size == .zero && !reduce && frozen == nil ? 0 : (reduce && !shown ? 0 : 1))
                .animation(painted ? nil : .linear(duration: (shown ? KN.Motion.reducedOpen : KN.Motion.reducedClose) / 1000), value: shown)
        }
    }
    #endif

    private var command: CGRect? { from.map { $0.offsetBy(dx: -frame.minX, dy: -frame.minY) } }

    private func open() {
        mounted = true
        if reduce { return }
        let resuming = gesture.map { ($0.front, $0.ms(.now)) }
        let front = MotionFront.open(size, chamfer: chamfer * u, command: command, resuming: resuming)
        run(KNGesture(front: front, start: .now, arrivals: resuming == nil))
    }

    private func close() {
        guard mounted else { return }
        if reduce {
            after(KN.Motion.reducedClose) { if !shown { retire() } }
            return
        }
        // Figée (vitrine), elle part toujours d'une surface entière.
        let resuming = frozen != nil ? nil : gesture.map { ($0.front, $0.ms(.now)) }
        run(KNGesture(front: .close(size, chamfer: chamfer * u, command: command, resuming: resuming), start: .now, arrivals: false))
    }

    private func run(_ g: KNGesture) {
        gesture = g
        guard frozen == nil else { return }
        after(g.length) {
            guard gesture?.start == g.start else { return }
            if g.front.opening { gesture = nil } else { retire() }
        }
    }

    private func retire() {
        mounted = false
        gesture = nil
        size = .zero
        gone()
    }

    private func after(_ ms: Double, _ body: @escaping () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + ms / 1000, execute: body)
    }
}

/// Le front pendant le geste ; après, rien n'est coupé.
private struct KNStillClip: Shape {
    let clip: KNFrontClip?
    func path(in rect: CGRect) -> Path { clip?.path(in: rect) ?? Path(rect.insetBy(dx: -600, dy: -600)) }
}

/// Le repère commun d'une fenêtre : une commande y donne son cadre, une surface en naît.
enum KNStage { static let space = "kn.stage" }

/// Les cadres des commandes qui ouvrent une surface, par nom.
@Observable final class KNCommands {
    @ObservationIgnored var frames: [String: CGRect] = [:]
}

private struct KNCommandsKey: EnvironmentKey { static let defaultValue = KNCommands() }
extension EnvironmentValues {
    var knCommands: KNCommands {
        get { self[KNCommandsKey.self] }
        set { self[KNCommandsKey.self] = newValue }
    }
}

private struct KNCommand: ViewModifier {
    let name: String
    @Environment(\.knCommands) private var commands
    func body(content: Content) -> some View {
        content.onGeometryChange(for: CGRect.self) { $0.frame(in: .named(KNStage.space)) } action: { commands.frames[name] = $0 }
    }
}

extension View {
    /// La commande d'une surface : `commands.frames[name]` dit d'où elle naît.
    func knCommand(_ name: String) -> some View { modifier(KNCommand(name: name)) }
}

// MARK: - Passer, déplier, cascade

/// Une page qui en remplace une autre : l'ancienne part, la surface prend sa
/// taille, la nouvelle arrive du côté où l'on va.
struct KNPage<ID: Hashable, Content: View>: View {
    let id: ID
    var back = false
    @ViewBuilder let content: (ID) -> Content
    @State private var leaving: ID?
    @State private var shownID: ID?
    @State private var start: Date?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.knCalm) private var calm
    private var reduce: Bool { reduceMotion || calm }
    @Environment(\.knFrozen) private var frozen

    var body: some View {
        TimelineView(.animation(paused: start == nil || frozen != nil)) { time in
            let ms = start.map { frozen ?? time.date.timeIntervalSince($0) * 1000 }
            // L'ancienne page se retire par-dessus, sans retenir la taille de la surface.
            content(id)
                .id(id)
                .environment(\.knPageMoment, ms.map { KNPageMoment(ms: $0, back: back) })
                .overlay(alignment: .topLeading) { if let leaving, let ms, ms < KN.Motion.swapLeaveDuration {
                    let a = MotionArrival.leaving(back: back, at: ms)
                    content(leaving)
                        .fixedSize(horizontal: false, vertical: true)
                        .opacity(a.opacity)
                        .offset(a.offset)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                        #if os(tvOS)
                        .disabled(true)
                        #endif
                } }
        }
        .animation(reduce ? nil : KN.Motion.swapCurve.animation(KN.Motion.swapDuration), value: id)
        .onAppear { shownID = id }
        .onChange(of: id) { old, _ in
            guard !reduce else { return }
            leaving = old
            let now = Date.now
            start = now
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                if start == now { start = nil; leaving = nil }
            }
        }
    }
}

struct KNPageMoment: Equatable { var ms: Double, back: Bool }
private struct KNPageMomentKey: EnvironmentKey { static let defaultValue: KNPageMoment? = nil }
extension EnvironmentValues {
    var knPageMoment: KNPageMoment? {
        get { self[KNPageMomentKey.self] }
        set { self[KNPageMomentKey.self] = newValue }
    }
}

private struct KNPageItem: ViewModifier {
    let index: Int
    @Environment(\.knPageMoment) private var moment
    func body(content: Content) -> some View {
        let a = moment.map { MotionArrival.page(index, back: $0.back, at: $0.ms) }
        content.opacity(a?.opacity ?? 1).offset(a?.offset ?? .zero)
    }
}

/// Une liste ou des résultats qui arrivent seuls.
private struct KNListItem: ViewModifier {
    let index: Int
    let since: Date?
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var arrived = false

    func body(content: Content) -> some View {
        let there = arrived || reduce || since == nil || index >= Int(KN.Motion.cascadeMaxCount)
        content
            .opacity(there ? 1 : 0)
            .offset(x: there ? 0 : KN.Motion.cascadeShift)
            .onAppear {
                guard !there else { return }
                withAnimation(KN.Motion.cascadeCurve.animation(KN.Motion.cascadeDuration)
                    .delay(min(Double(index) * KN.Motion.cascadeStep, KN.Motion.cascadeMaxDelay) / 1000)) { arrived = true }
            }
    }
}

/// Un élément d'une surface qui change aussi de page : il paraît au passage du
/// front, puis, d'une page à l'autre, en cascade de haut en bas.
private struct KNPiece: ViewModifier {
    /// Une fois posé, plus rien autour : un dessin calé sur le pixel le reste.
    let settles: Bool
    @Environment(\.knFront) private var front
    @Environment(\.knPageMoment) private var page
    @Environment(\.displayScale) private var scale
    @ViewBuilder func body(content: Content) -> some View {
        #if os(tvOS)
        // La même vue tout du long : ce qui a le focus ne se recrée pas.
        moving(content)
        #else
        if settles, front == nil, page == nil { content } else { moving(content) }
        #endif
    }

    private func moving(_ content: Content) -> some View {
        let f = front, p = page, k = scale
        return content.visualEffect { c, geo in
            let r = geo.frame(in: .named(KNFrontMoment.space))
            guard let a = p.map({ MotionArrival.page(Int(max(0, r.minY / 48)), back: $0.back, at: $0.ms) }) ?? f.map({ $0.front.item(r, at: $0.ms) }) else {
                #if os(tvOS)
                // Posé : dessiné à part, il se recale lui-même sur les pixels, sinon ses filets pâlissent.
                let g = geo.frame(in: .global)
                return c.opacity(1).offset(CGSize(width: (g.minX * k).rounded() / k - g.minX, height: (g.minY * k).rounded() / k - g.minY))
                #else
                return c.opacity(1).offset(.zero)
                #endif
            }
            return c.opacity(a.opacity).offset(a.offset)
        }
    }
}

extension View {
    func knPiece(settles: Bool = false) -> some View { modifier(KNPiece(settles: settles)) }
    /// Le `index`-ième bloc d'une `KNPage`.
    func knPageItem(_ index: Int) -> some View { modifier(KNPageItem(index: index)) }
    /// Le `index`-ième élément d'une liste apparue à `since` (nil : déjà là).
    func knListItem(_ index: Int, since: Date?) -> some View { modifier(KNListItem(index: index, since: since)) }
}

/// Un détail qui se déplie en hauteur ; l'opacité suit la part découverte.
struct KNExpand<Content: View>: View {
    let open: Bool
    @ViewBuilder let content: () -> Content
    @State private var full: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        content()
            .fixedSize(horizontal: false, vertical: true)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { full = $0 }
            .modifier(KNExpandHeight(height: open ? full : 0, full: full))
            .animation(reduce ? nil : (open ? KN.Motion.expandOpenCurve.animation(KN.Motion.expandOpen) : KN.Motion.expandCloseCurve.animation(KN.Motion.expandClose)), value: open)
            .allowsHitTesting(open)
            .accessibilityHidden(!open)
    }
}

private struct KNExpandHeight: ViewModifier, Animatable {
    var height: CGFloat
    let full: CGFloat
    var animatableData: CGFloat { get { height } set { height = newValue } }
    func body(content: Content) -> some View {
        content
            .opacity(full > 0 ? height / full : 0)
            .frame(height: height, alignment: .top)
            .clipped()
    }
}
