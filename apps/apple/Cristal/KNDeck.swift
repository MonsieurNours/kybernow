// La conduite à la manette : chaque commande visible s'inscrit avec son cadre,
// la croix va à la plus proche dans sa direction, A la choisit. La couche du
// dessus (un panneau, une fenêtre) prend la main tant qu'elle est là.

import SwiftUI

@MainActor
final class KNDeck: ObservableObject {
    struct Target {
        var frame: CGRect
        var layer: Int
        /// Une croix, un retour : jamais la première choisie.
        var aside: Bool
        var press: () -> Void
        /// Un curseur : gauche et droite le déplacent.
        var slide: ((Double) -> Void)?
    }
    private(set) var targets: [UUID: Target] = [:]
    @Published private(set) var current: UUID?
    /// La dernière choisie de chaque couche : on y revient quand celle du dessus s'en va.
    private var kept: [Int: UUID] = [:]

    private var top: Int { targets.values.map(\.layer).max() ?? 0 }

    func place(_ id: UUID, _ target: Target) {
        targets[id] = target
        settle()
    }

    func remove(_ id: UUID) {
        targets[id] = nil
        if current == id { current = nil }
        settle()
    }

    func clear() {
        targets = [:]
        kept = [:]
        away = false
        current = nil
    }

    /// Toujours une commande choisie, dans la couche du dessus.
    private func settle() {
        if away { return }
        let layer = top
        if let c = current, targets[c]?.layer == layer { return }
        let here = targets.filter { $0.value.layer == layer }
        let next = kept[layer].flatMap { here[$0] == nil ? nil : $0 }
            ?? here.min { a, b in (a.value.aside ? 1 : 0, a.value.frame.minY, a.value.frame.minX) < (b.value.aside ? 1 : 0, b.value.frame.minY, b.value.frame.minX) }?.key
        if next != current { current = next }
        if let next { kept[layer] = next }
    }

    func move(_ dx: Double, _ dy: Double) {
        guard let c = current, let from = targets[c] else { return settle() }
        if dy == 0, let slide = from.slide { return slide(dx) }
        let a = CGPoint(x: from.frame.midX, y: from.frame.midY)
        var best: (UUID, Double)?
        for (id, t) in targets where id != c && t.layer == from.layer {
            // D'un bord à l'autre dans la direction ; l'écart de travers compte double.
            let along = dx != 0 ? (dx > 0 ? t.frame.minX - from.frame.maxX : from.frame.minX - t.frame.maxX) : (dy > 0 ? t.frame.minY - from.frame.maxY : from.frame.minY - t.frame.maxY)
            guard along > -6 else { continue }
            let across = dx != 0 ? max(0, max(t.frame.minY - from.frame.maxY, from.frame.minY - t.frame.maxY)) : max(0, max(t.frame.minX - from.frame.maxX, from.frame.minX - t.frame.maxX))
            let off = dx != 0 ? abs(t.frame.midY - a.y) : abs(t.frame.minX - from.frame.minX)
            let cost = max(0, along) + 2 * across + 0.1 * off
            if best == nil || cost < best!.1 { best = (id, cost) }
        }
        guard let best else { return }
        current = best.0
        kept[from.layer] = best.0
    }

    /// Tab : la commande suivante (`by` 1) ou précédente (-1), dans l'ordre de
    /// lecture. Faux : on était au bout, et l'on ne fait pas le tour.
    func step(_ by: Int, wraps: Bool) -> Bool {
        let order = reading
        guard !order.isEmpty else { return false }
        guard let c = current, let i = order.firstIndex(of: c) else { enter(last: by < 0); return true }
        guard wraps || order.indices.contains(i + by) else { return false }
        choose(order[(i + by + order.count) % order.count])
        return true
    }

    /// La première commande de la couche du dessus, ou la dernière.
    func enter(last: Bool) { if let id = last ? reading.last : reading.first { choose(id) } }
    /// Plus rien de choisi : le choix est ailleurs, jusqu'à `enter`.
    func leave() { away = true; current = nil }
    private var away = false

    private func choose(_ id: UUID) {
        away = false
        current = id
        if let layer = targets[id]?.layer { kept[layer] = id }
    }

    /// Colonne par colonne, puis de haut en bas et de gauche à droite.
    private var reading: [UUID] {
        let layer = top
        return Self.columns(targets.filter { $0.value.layer == layer }.map { ($0.key, $0.value.frame) }).flatMap(Self.lines)
    }

    /// Une même ligne à dix points près.
    private static func lines(_ l: [(id: UUID, frame: CGRect)]) -> [UUID] {
        l.sorted { a, b in abs(a.frame.midY - b.frame.midY) > 10 ? a.frame.midY < b.frame.midY : a.frame.minX < b.frame.minX }.map(\.id)
    }

    /// Deux colonnes : un vide de haut en bas, et plusieurs lignes de chaque côté (une rangée n'en est pas une).
    private static func columns(_ l: [(id: UUID, frame: CGRect)]) -> [[(id: UUID, frame: CGRect)]] {
        let order = l.sorted { $0.frame.minX < $1.frame.minX }
        func tall(_ part: ArraySlice<(id: UUID, frame: CGRect)>) -> Bool {
            let y = part.map(\.frame.midY)
            return (y.max() ?? 0) - (y.min() ?? 0) > 40
        }
        var edge = -CGFloat.infinity
        for (i, t) in order.enumerated() {
            if i > 0, t.frame.minX - edge > 16, tall(order[..<i]), tall(order[i...]) { return [Array(order[..<i])] + columns(Array(order[i...])) }
            edge = max(edge, t.frame.maxX)
        }
        return [order]
    }

    func press() { if let c = current { targets[c]?.press() } }
}

extension EnvironmentValues {
    /// La manette conduit ; nil : la souris et le clavier.
    @Entry var knDeck: KNDeck?
    @Entry var knDeckLayer = 0
    @Entry var knDeckAside = false
}

/// Inscrit une commande et montre l'anneau quand elle est choisie.
private struct KNDeckTarget: ViewModifier {
    let radius: CGFloat
    let gap: CGFloat
    let press: () -> Void
    let slide: ((Double) -> Void)?
    @Environment(\.knDeck) private var deck
    func body(content: Content) -> some View {
        if let deck { content.modifier(Placed(deck: deck, radius: radius, gap: gap, press: press, slide: slide)) } else { content }
    }

    private struct Placed: ViewModifier {
        @ObservedObject var deck: KNDeck
        let radius: CGFloat
        let gap: CGFloat
        let press: () -> Void
        let slide: ((Double) -> Void)?
        @State private var id = UUID()
        @State private var frame = CGRect.zero
        @Environment(\.knDeckLayer) private var layer
        @Environment(\.knDeckAside) private var aside
        @Environment(\.isEnabled) private var enabled

        func body(content: Content) -> some View {
            // L'action se relit à chaque dessin : elle suit l'état de la commande.
            let target = KNDeck.Target(frame: frame, layer: layer, aside: aside, press: press, slide: slide)
            content
                .knFocusRing(deck.current == id, radius: radius, gap: gap)
                .id(id)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { r in
                    frame = r
                    if enabled { var t = target; t.frame = r; deck.place(id, t) }
                }
                .onChange(of: deck.current == id) { _, on in if on, enabled { deck.place(id, target) } }
                .onChange(of: enabled) { _, on in if on { deck.place(id, target) } else { deck.remove(id) } }
                .onDisappear { deck.remove(id) }
                .background(KNDeckFresh { if deck.targets[id] != nil { deck.refresh(id, press: press, slide: slide) } })
        }
    }
}

/// Exécute son geste à chaque mise à jour, sans rien dessiner.
private struct KNDeckFresh: View {
    init(_ run: @escaping @MainActor () -> Void) { MainActor.assumeIsolated { run() } }
    var body: some View { Color.clear }
}

extension KNDeck {
    fileprivate func refresh(_ id: UUID, press: @escaping () -> Void, slide: ((Double) -> Void)?) {
        targets[id]?.press = press
        targets[id]?.slide = slide
    }
}

extension View {
    func knDeckTarget(radius: CGFloat = KN.Radius.control, gap: CGFloat = KN.Size.focusGap, slide: ((Double) -> Void)? = nil, press: @escaping () -> Void) -> some View {
        modifier(KNDeckTarget(radius: radius, gap: gap, press: press, slide: slide))
    }
}
