// La fenêtre du panneau, sous l'icône : elle prend le clavier sans faire passer
// l'app devant, et se ferme au premier clic ailleurs. Rien n'est gardé fermé :
// ni vue, ni horloge.

import AppKit
import KyberKit
import SwiftUI

private final class KeyPanel: NSPanel {
    var onKey: ((NSEvent) -> Bool)?
    override var canBecomeKey: Bool { true }
    override func cancelOperation(_ sender: Any?) { _ = onKey?(NSApp.currentEvent ?? NSEvent()) }
    override func sendEvent(_ event: NSEvent) {
        if event.type == .keyDown, onKey?(event) == true { return }
        super.sendEvent(event)
    }
}

@MainActor
final class ClockWindow: NSObject, ObservableObject, NSWindowDelegate {
    @Published var page = ClockPage.root
    private let app: AppModel
    private var window: KeyPanel?
    private var outside: Any?
    private var anchor = NSRect.zero
    private var hiddenAt = Date.distantPast
    /// L'icône reste enfoncée tant que le panneau est ouvert.
    var onVisible: ((Bool) -> Void)?

    init(app: AppModel) { self.app = app }

    var isVisible: Bool { window != nil }

    func toggle(under button: NSStatusBarButton) {
        if isVisible { return close() }
        // Fermé à l'instant par le clic même qui voudrait le rouvrir.
        guard Date().timeIntervalSince(hiddenAt) > 0.3, let bar = button.window else { return }
        anchor = bar.convertToScreen(button.convert(button.bounds, to: nil))
        open()
    }

    private func open() {
        page = .root
        let w = KeyPanel(contentRect: NSRect(x: 0, y: 0, width: ClockPanel.width, height: 320), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        w.title = "KyberNow Link"
        (w.isOpaque, w.backgroundColor, w.hasShadow) = (false, .clear, true)
        w.level = .popUpMenu
        w.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        w.isReleasedWhenClosed = false
        w.delegate = self
        // Le thème choisi dans l'app, pas celui de la barre.
        w.appearance = app.appearance == .system ? nil : NSAppearance(named: app.appearance == .dark ? .darkAqua : .aqua)
        w.onKey = { [weak self] in self?.key($0) ?? false }
        let host = NSHostingView(rootView: ClockPanelHost(app: app, window: self))
        w.contentView = host
        window = w
        fit(host.fittingSize)
        w.makeKeyAndOrderFront(nil)
        // Les ordinateurs, relus tout de suite.
        if RealNetwork.allowed { Task { await app.store.refreshAll() } }
        outside = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] _ in MainActor.assumeIsolated { self?.close() } }
        onVisible?(true)
    }

    func close() {
        guard let w = window else { return }
        window = nil
        hiddenAt = Date()
        outside.map(NSEvent.removeMonitor)
        outside = nil
        w.delegate = nil
        w.orderOut(nil)
        w.contentView = nil
        onVisible?(false)
    }

    /// À la taille de son contenu, centré sous l'icône, dans l'écran.
    func fit(_ size: CGSize) {
        guard let w = window, size.width > 0 else { return }
        let area = (NSScreen.screens.first { $0.frame.intersects(anchor) } ?? NSScreen.main)?.visibleFrame ?? .zero
        w.setFrame(Self.frame(size: size, anchor: anchor, area: area), display: true)
        w.invalidateShadow()
    }

    nonisolated static func frame(size: CGSize, anchor: CGRect, area: CGRect) -> CGRect {
        let height = min(size.height, area.height - 12), x = min(max(anchor.midX - size.width / 2, area.minX + 8), area.maxX - size.width - 8)
        return CGRect(x: x.rounded(), y: (anchor.minY - 6 - height).rounded(), width: size.width, height: height)
    }

    func windowDidResignKey(_ notification: Notification) { close() }

    private func key(_ e: NSEvent) -> Bool {
        switch e.keyCode {
        case 53: if page == .root { close() } else { page = .root }; return true
        case 123 where page != .root && !(window?.firstResponder is NSTextView): page = .root; return true
        default: return false
        }
    }

    // MARK: Agir

    func act(_ action: MenuAction) {
        // Un réglage se voit changer ici ; le reste mène ailleurs.
        switch action {
        case .mouse, .profile, .hdr, .keepSound, .wake, .retry, .later, .takeBack: app.perform(action)
        default: close(); app.perform(action)
        }
    }

    func play(_ title: ClockTitle) { act(.connect(title.host)) }
}
