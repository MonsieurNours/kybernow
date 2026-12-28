// La vue du bloc, et ses images fixes pour les listes. Décoratif : l'état de
// l'ordinateur est toujours écrit à côté, la vue est cachée au lecteur d'écran.

import QuartzCore
import SwiftUI

#if canImport(AppKit)
import AppKit
typealias CrystalBlockPlatformView = NSView
#else
import UIKit
typealias CrystalBlockPlatformView = UIView
#endif

/// Le bloc, plein cadre. À poser derrière l'accueil, et devant la vidéo pendant une session.
final class CrystalBlockView: CrystalBlockPlatformView {
    /// Changer de bloc : l'ancien quitte la vue, le nouveau prend sa place et son horloge.
    var block: CrystalBlock {
        didSet {
            guard block !== oldValue else { return }
            oldValue.attach(nil)
            oldValue.layer.removeFromSuperlayer()
            #if canImport(AppKit)
            layer?.addSublayer(block.layer)
            #else
            layer.addSublayer(block.layer)
            #endif
            calm()
            clock()
            fit(density)
        }
    }

    init(_ block: CrystalBlock) {
        self.block = block
        super.init(frame: .zero)
        #if canImport(AppKit)
        wantsLayer = true
        layer?.addSublayer(block.layer)
        setAccessibilityElement(false)
        block.setReduced(NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(calm), name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
        #else
        isUserInteractionEnabled = false
        layer.addSublayer(block.layer)
        accessibilityElementsHidden = true
        block.setReduced(UIAccessibility.isReduceMotionEnabled)
        NotificationCenter.default.addObserver(self, selector: #selector(calm), name: UIAccessibility.reduceMotionStatusDidChangeNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(shown), name: UIApplication.didBecomeActiveNotification, object: nil)
        #endif
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    #if canImport(AppKit)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    @objc private func calm() { block.setReduced(NSWorkspace.shared.accessibilityDisplayShouldReduceMotion) }

    private var density: CGFloat { window?.backingScaleFactor ?? 2 }

    override func layout() {
        super.layout()
        fit(density)
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        fit(density)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        clock()
    }

    /// L'horloge de la vue suit son écran, et s'arrête quand la fenêtre est cachée.
    private func clock() {
        block.attach(window == nil ? nil : { self.displayLink(target: $0, selector: $1) })
        NotificationCenter.default.removeObserver(self, name: NSWindow.didChangeOcclusionStateNotification, object: nil)
        if let window { NotificationCenter.default.addObserver(self, selector: #selector(shown), name: NSWindow.didChangeOcclusionStateNotification, object: window) }
    }

    /// Une image demandée pendant que la fenêtre était cachée n'est jamais arrivée : on la redemande.
    @objc private func shown() { if window?.occlusionState.contains(.visible) == true { block.refresh() } }

    /// Le bloc suit le pointeur sur cette vue.
    var followsPointer = false { didSet { updateTrackingAreas() } }
    private var tracking: NSTrackingArea?

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        tracking = nil
        guard followsPointer else { return block.pointer(nil) }
        let t = NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self)
        addTrackingArea(t)
        tracking = t
    }

    override func mouseMoved(with event: NSEvent) { block.pointer(convert(event.locationInWindow, from: nil)) }
    override func mouseExited(with event: NSEvent) { block.pointer(nil) }
    #else
    @objc private func calm() { block.setReduced(UIAccessibility.isReduceMotionEnabled) }
    /// L'app revient au premier plan : ce qui n'a pu être dessiné l'est.
    @objc private func shown() { block.refresh() }

    private var density: CGFloat { traitCollection.displayScale }

    override func layoutSubviews() {
        super.layoutSubviews()
        fit(density)
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        clock()
    }

    private func clock() {
        block.attach(window == nil ? nil : { target, tick in
            let link = CADisplayLink(target: target, selector: tick)
            // 120 images par seconde sur les écrans qui les ont (CADisableMinimumFrameDurationOnPhone sur iPhone).
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
            return link
        })
    }

    var followsPointer = false
    #endif

    private func fit(_ scale: CGFloat) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        block.layer.frame = bounds
        CATransaction.commit()
        block.resize(bounds.size, scale: scale)
    }
}

/// La même, pour SwiftUI. `pointer` : le bloc suit la souris (Mac).
struct CrystalBlockSurface {
    let block: CrystalBlock
    var pointer = false

    init(_ block: CrystalBlock, pointer: Bool = false) {
        self.block = block
        self.pointer = pointer
    }
}

#if canImport(AppKit)
extension CrystalBlockSurface: NSViewRepresentable {
    func makeNSView(context: Context) -> CrystalBlockView { CrystalBlockView(block) }
    func updateNSView(_ v: CrystalBlockView, context: Context) {
        v.block = block
        if v.followsPointer != pointer { v.followsPointer = pointer }
    }
}
#else
extension CrystalBlockSurface: UIViewRepresentable {
    func makeUIView(context: Context) -> CrystalBlockView { CrystalBlockView(block) }
    func updateUIView(_ v: CrystalBlockView, context: Context) { v.block = block }
}
#endif

/// Le bloc ou la stèle en petit : listes, cartes, barre de session, jusqu'à 96 points (250 de haut pour la stèle).
struct CrystalBlockImage: View {
    var shape = CrystalBlock.Shape.block
    var tint = CrystalBlock.Tint.spectre
    var alive = true
    /// Côté, ou hauteur de la stèle.
    let side: CGFloat
    @Environment(\.colorScheme) private var scheme

    private var name: String {
        let theme = scheme == .dark ? "nuit" : "jour"
        if shape == .stele { return "petite-\(alive ? "allumee" : "eteinte")-\(theme)" }
        return "p-\(!alive ? "eteint" : tint == .glacier ? "glacier" : "spectre")-\(theme)"
    }

    var body: some View {
        Group {
            if let url = Bundle.main.url(forResource: name, withExtension: "webp"), let source = CGImageSourceCreateWithURL(url as CFURL, nil), let image = CGImageSourceCreateImageAtIndex(source, 0, nil) {
                Image(decorative: image, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fit)
            }
        }
        .frame(width: shape == .stele ? side * 0.6 : side, height: side)
        .accessibilityHidden(true)
    }
}
