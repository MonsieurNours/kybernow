// Le démarrage de l'app (docs/refonte-0.90/DEMARRAGE.md) : la fenêtre se montre
// avec sa première image, le bloc s'allume, puis l'accueil arrive, en 640 ms. Les
// temps viennent du cœur ; rien n'attend le réseau.

import AppKit
import SwiftUI

@MainActor
final class HomeStartup: ObservableObject {
    static let shared = HomeStartup()

    /// Le temps de l'animation, en ms ; `end` : tout est en place.
    @Published private(set) var ms = 0.0
    private(set) var first = false
    private(set) var reduced = false
    static let end = 640.0

    private enum State { case ready, waiting, done }
    private var state = State.ready
    private weak var window: NSWindow?
    private weak var block: CrystalBlock?
    #if DEBUG
    /// Vitrine : l'image à cet instant.
    static var frozen: Double?
    #endif

    /// La fenêtre existe : cachée jusqu'à sa première image, jamais plus d'une seconde.
    func hold(_ w: NSWindow) {
        guard state != .done, window == nil else { return }
        #if DEBUG
        if Vitrine.on { return }
        #endif
        window = w
        w.alphaValue = 0
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.go() }
    }

    /// Ouverte sans fenêtre, à l'ouverture de session : l'accueil sera là, sans animation.
    func skip() {
        state = .done
        ms = Self.end
        window = nil
    }

    /// Avant la première image. `wakes` : l'ordinateur choisi est en ligne ; `nil` :
    /// la page pose elle-même son bloc.
    func begin(_ block: CrystalBlock, wakes: Bool?, at place: CrystalBlock.Place, reduced: Bool) {
        #if DEBUG
        if let at = Self.frozen {
            first = wakes == false
            ms = at
            block.startup(first ? .first : .normal, from: place, to: place)
            block.hold(at: at)
            return
        }
        if Vitrine.on { return skip() }
        #endif
        guard state == .ready else { return }
        (state, first, self.reduced, self.block) = (.waiting, wakes != true, reduced, block)
        if let wakes { block.startup(wakes ? .normal : .first, from: place, to: place) }
        block.onFrame = { [weak self] _ in DispatchQueue.main.async { self?.go() } }
    }

    private func go() {
        guard state != .done else { return }
        state = .done
        block?.onFrame = nil
        window?.alphaValue = 1
        window = nil
        withAnimation(.linear(duration: reduced ? 0.2 : Self.end / 1000)) { ms = Self.end }
    }
}

/// L'accueil qui arrive : son opacité et sa descente viennent du cœur.
struct HomeArrival: ViewModifier, Animatable {
    var ms: Double
    let first: Bool
    let reduced: Bool

    nonisolated var animatableData: Double {
        get { ms }
        set { ms = newValue }
    }

    func body(content: Content) -> some View {
        let at = reduced ? (opacity: 0.3 + 0.7 * ms / HomeStartup.end, shift: 0) : CrystalBlock.home(first: first, at: ms)
        content.opacity(at.opacity).offset(y: at.shift)
    }
}

extension View {
    @MainActor func arrives(_ s: HomeStartup) -> some View { modifier(HomeArrival(ms: s.ms, first: s.first, reduced: s.reduced)) }
}
