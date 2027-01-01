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
    var isClear: Bool {
        get { alphaValue == 0 }
        set { if newValue != isClear { alphaValue = newValue ? 0 : 1 } }
    }

    /// Jamais la cible elle-même : ce qui n'est pas à la vue va dessous.
    override func hitTest(_ point: NSPoint) -> NSView? {
        let hit = super.hitTest(point)
        return hit === self ? nil : hit
    }
}
