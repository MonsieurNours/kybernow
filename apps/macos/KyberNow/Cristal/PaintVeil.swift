// À part du peintre : l'essai sur écran (tests/surimpression) prend cette enveloppe telle quelle.

import AppKit

/// Ce qui rend une vue transparente sans la toucher : la vue, dessous, reste entière pour qui la
/// peint. Transparente elle-même, elle ne montrerait plus rien au relevé, et rien ne serait tracé.
final class PaintVeil: NSView {
    let inside: NSView

    init(_ view: NSView) {
        inside = view
        super.init(frame: view.frame)
        wantsLayer = true
        autoresizingMask = view.autoresizingMask
        view.frame = bounds
        view.autoresizingMask = [.width, .height]
        addSubview(view)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Dessinée dans l'image : la vue ne montre rien, et garde clics, clavier et VoiceOver.
    ///
    /// À l'opacité 0, ses couches resteraient dans ce que macOS compose au-dessus de la vidéo, et une vue
    /// SwiftUI qui change là, en plein écran sur un écran à cadence variable, est ce qui a bloqué le pilote
    /// d'écran (docs/surimpressions-mac.md). Elles sont donc détachées : macOS ne les reçoit plus.
    var isClear = false {
        didSet {
            guard isClear != oldValue else { return }
            alphaValue = isClear ? 0 : 1
            settle()
        }
    }

    /// macOS ne reçoit plus rien de cette vue.
    var isDetached: Bool { isClear && inside.layer?.superlayer == nil }

    /// AppKit peut rattacher les couches (vue ajoutée, fenêtre changée) : redit à chaque passage.
    func settle() {
        guard let layer, let shown = inside.layer else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        if isClear { shown.removeFromSuperlayer() } else if shown.superlayer !== layer { layer.addSublayer(shown) }
        CATransaction.commit()
    }

    override func layout() {
        super.layout()
        settle()
    }
    override func updateLayer() {
        super.updateLayer()
        settle()
    }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        settle()
    }

    /// Jamais la cible elle-même : ce qui n'est pas à la vue va dessous.
    override func hitTest(_ point: NSPoint) -> NSView? {
        let hit = super.hitTest(point)
        return hit === self ? nil : hit
    }
}
