// Multi-écrans (docs/multi-ecrans.md, docs/link-ui.md « Plusieurs écrans ») :
// chaque écran de ce Mac pris par la session a sa surface, une vue de session
// (son image, son rendu Metal, son trait de repère) dans une fenêtre plein
// écran. La surface de l'écran de la fenêtre de la session est celle de la
// session à un écran ; les autres ont leur propre fenêtre, ouverte et fermée
// par la session. Le contrôleur (SessionController) tient la barre, unique,
// et la pose sur la surface où le geste a lieu.

import AppKit
import KyberKit
import SwiftUI

/// Ce qui se pose sur l'image pendant une session, au journal : chaque ouverture et chaque
/// fermeture, avec l'écran et sa fréquence, pour les rapprocher du journal du système.
/// Jamais le texte d'un avis : il peut nommer quelqu'un.
@MainActor
struct OverlayLog {
    private var shown: [String: Date] = [:]

    mutating func note(_ now: Set<String>, on window: NSWindow?) {
        guard now != Set(shown.keys) else { return }
        let place = Self.place(window)
        for name in now.subtracting(shown.keys).sorted() {
            shown[name] = Date()
            KyberLog.app.notice("sur l'image, ouvert : \(name, privacy: .public) (\(place, privacy: .public))")
        }
        for (name, since) in shown.sorted(by: { $0.key < $1.key }) where !now.contains(name) {
            shown[name] = nil
            KyberLog.app.notice("sur l'image, fermé : \(name, privacy: .public) après \(String(format: "%.1f", Date().timeIntervalSince(since)), privacy: .public) s (\(place, privacy: .public))")
        }
    }

    /// « écran 5, 48 à 160 Hz variable, 6016 × 3384 réduit à 3840 × 2160, plein écran ».
    static func place(_ window: NSWindow?) -> String {
        guard let window else { return "sans fenêtre" }
        guard let screen = window.screen else { return "hors écran" }
        let slow = screen.maximumRefreshInterval > 0 ? Int((1 / screen.maximumRefreshInterval).rounded()) : 0
        let rate = slow > 0 && slow < screen.maximumFramesPerSecond ? "\(slow) à \(screen.maximumFramesPerSecond) Hz variable" : "\(screen.maximumFramesPerSecond) Hz fixe"
        let native = DisplayInfo.nativePixels(screen), drawn = (Int(screen.frame.width * screen.backingScaleFactor), Int(screen.frame.height * screen.backingScaleFactor))
        let pixels = drawn.0 == native.width ? "\(native.width) × \(native.height) natif" : "\(drawn.0) × \(drawn.1) réduit à \(native.width) × \(native.height)"
        return "écran \(DisplayInfo.displayID(screen) ?? 0), \(rate), \(pixels), \(window.styleMask.contains(.fullScreen) ? "plein écran" : "fenêtre")"
    }
}

/// Les passages en plein écran, l'un après l'autre : une fenêtre n'entre ni ne sort tant que
/// la précédente n'a pas fini. Le 29/12/2026, un écran à 160 Hz s'est déréglé pendant trois
/// passages dans la même seconde, avant la première image ; le lien n'est pas prouvé.
@MainActor
final class FullScreenLine {
    static let shared = FullScreenLine()

    private struct Turn {
        let window: NSWindow
        let enters: Bool
        let before: (() -> Void)?
        let done: (() -> Void)?
    }
    private var waiting: [Turn] = []
    private var current: Turn?
    private var number = 0
    private var observers: [NSObjectProtocol] = []

    /// `before` : juste avant son tour (la fenêtre d'un écran de plus ne paraît qu'à ce moment-là).
    /// `done` : une fois entrée, ou 3 s après le début de son tour.
    func enter(_ window: NSWindow, before: (() -> Void)? = nil, done: (() -> Void)? = nil) {
        waiting.append(Turn(window: window, enters: true, before: before, done: done))
        next()
    }

    /// `done` : une fois sortie, ou 3 s après le début de son tour (une sortie refusée).
    /// Une entrée qui attendait encore est oubliée.
    func leave(_ window: NSWindow, done: (() -> Void)? = nil) {
        waiting.removeAll { $0.window === window && $0.enters }
        waiting.append(Turn(window: window, enters: false, before: nil, done: done))
        next()
    }

    /// Une transition de cette fenêtre est en cours ou attend son tour.
    func holds(_ window: NSWindow) -> Bool { current?.window === window || waiting.contains { $0.window === window } }

    private func next() {
        guard current == nil, !waiting.isEmpty else { return }
        let turn = waiting.removeFirst()
        current = turn
        number += 1
        let mine = number
        turn.before?()
        guard turn.window.styleMask.contains(.fullScreen) != turn.enters else { return finish(mine) }
        let center = NotificationCenter.default
        observers = [turn.enters ? NSWindow.didEnterFullScreenNotification : NSWindow.didExitFullScreenNotification, NSWindow.willCloseNotification].map { name in
            center.addObserver(forName: name, object: turn.window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.finish(mine) }
            }
        }
        KyberLog.app.notice("plein écran : \(turn.enters ? "entrée" : "sortie", privacy: .public) (\(OverlayLog.place(turn.window), privacy: .public)), \(self.waiting.count) en attente")
        turn.window.toggleFullScreen(nil)
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in
            guard let self, self.number == mine, self.current != nil else { return }
            KyberLog.app.error("plein écran : pas fini en 3 s (\(OverlayLog.place(turn.window), privacy: .public)), la suivante passe")
            self.finish(mine)
        }
    }

    private func finish(_ mine: Int) {
        guard number == mine, let turn = current else { return }
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
        KyberLog.app.notice("plein écran : \(turn.enters ? "entrée" : "sortie", privacy: .public) finie (\(OverlayLog.place(turn.window), privacy: .public))")
        // La suivante au tour de boucle d'après : AppKit finit d'abord celle-ci.
        DispatchQueue.main.async { [self] in
            guard number == mine, current != nil else { return }
            current = nil
            turn.done?()
            next()
        }
    }
}

/// Le repli, quand les textes ne sont pas tracés dans l'image (`surfacesPeintes` à `NO`). Sur un écran à
/// cadence variable, le plein écran n'est alors que pour la vidéo et la plongée. Pendant la
/// connexion et à la fin, des textes SwiftUI changent au-dessus du bloc, une couche Metal : la situation du
/// 29/12/2026 (docs/surimpressions-mac.md). Dans une fenêtre, l'écran garde sa cadence fixe.
@MainActor
enum FullScreenForPicture {
    /// `traced` : les textes sont dans l'image du bloc, rien n'oblige à quitter le plein écran.
    static func waits(_ window: NSWindow, traced: Bool) -> Bool { !traced && window.screen.map(DisplayInfo.variableRefresh) == true }

    /// Sort du plein écran avant ce qui suit, la dernière image tenue, immobile, à la place de la vidéo.
    /// Faux : rien à attendre, la suite est déjà faite. Tracés (`traced`), on reste en plein écran : l'image
    /// tenue couvre seulement l'instant où la vidéo s'en va et où le bloc dessine sa première image.
    @discardableResult
    static func leave(_ window: NSWindow?, holding image: CGImage?, under scene: NSView, traced: Bool, then: @escaping () -> Void) -> Bool {
        guard let window, let box = scene.superview else { then(); return false }
        let leaves = waits(window, traced: traced) && (window.styleMask.contains(.fullScreen) || FullScreenLine.shared.holds(window))
        guard leaves || traced && image != nil else { then(); return false }
        let still = NSView(frame: box.bounds)
        still.wantsLayer = true
        still.layer?.backgroundColor = CGColor(gray: 0, alpha: 1)
        still.layer?.contents = image
        still.layer?.contentsGravity = .resizeAspect
        still.autoresizingMask = [.width, .height]
        box.addSubview(still, positioned: .below, relativeTo: scene)
        let follow = {
            then()
            // Le bloc dessine sa première image par-dessus, à la même place.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { still.removeFromSuperview() }
        }
        guard leaves else { follow(); return false }
        FullScreenLine.shared.leave(window, done: follow)
        return true
    }
}

extension LinkText {
    /// La même panne pendant la connexion, qui continue dans une fenêtre.
    static var leftFullScreen: String { String(localized: "Cet écran n'affichait plus rien. La connexion continue dans cette fenêtre.") }
}

extension DiveScene {
    /// Le bloc n'affiche plus rien depuis 2 s (connexion, échec, fin) : la règle de la vidéo. En plein écran, la
    /// fenêtre en sort, puis le bloc reprend dans la fenêtre ; la connexion, elle, n'a pas cessé.
    /// `left` : la fenêtre en sort.
    func leaveStuckScreen(_ window: NSWindow?, left: () -> Void) {
        let verdict = window.map { ScreenState.now($0).verdict }
        guard !isHidden, let window, verdict == .stop else { return again(rearm: verdict == .wait) }
        KyberLog.app.error("bloc : rien d'affiché en 2 s (\(OverlayLog.place(window), privacy: .public)), sortie du plein écran")
        left()
        FullScreenLine.shared.leave(window) { [weak self] in self?.again(rearm: true) }
    }
}

/// Un écran de ce Mac dans la session.
@MainActor
final class ScreenSurface {
    let streamView: StreamView
    /// Ce qui porte la vue de session, le fond de la connexion et, quand
    /// elle est ici, la couche SwiftUI de la barre.
    let container: NSView
    private(set) weak var window: NSWindow?
    /// Fond de la connexion, sans texte, ou avec la ligne d'un écran que
    /// l'ordinateur n'a pas pu créer ; retiré dès la première image de l'écran.
    let backdrop: ScreenBackdrop
    /// Fenêtre d'un autre écran que celui de la fenêtre de la session :
    /// fermée à la fin.
    let owned: Bool
    /// Écran de cette surface (fenêtre ouverte par la session).
    let screenID: CGDirectDisplayID?
    private let delegate: SessionWindowDelegate?
    private var observers: [NSObjectProtocol] = []

    /// La surface de la fenêtre de la session.
    init(main view: StreamView, container: NSView, window: NSWindow?) {
        streamView = view
        self.container = container
        self.window = window
        backdrop = ScreenBackdrop(frame: container.bounds)
        owned = false
        screenID = nil
        delegate = nil
    }

    /// Une fenêtre de plus, plein écran sur `screen`, au même titre que celle de la session.
    init(screen: NSScreen, title: String, onClose: @escaping () -> Void) {
        streamView = StreamView(frame: .zero)
        owned = true
        screenID = DisplayInfo.displayID(screen)
        let separateSpaces = NSScreen.screensHaveSeparateSpaces
        // Écrans à espaces séparés (réglage par défaut de macOS) : plein écran
        // natif sur chaque écran, barre des menus et Dock masqués. Sinon, une
        // fenêtre sans bordure à la taille de l'écran.
        let style: NSWindow.StyleMask = separateSpaces ? [.titled, .closable, .resizable, .fullSizeContentView] : [.borderless]
        let frame = separateSpaces ? screen.visibleFrame.insetBy(dx: screen.visibleFrame.width * 0.1, dy: screen.visibleFrame.height * 0.1) : screen.frame
        let window = NSWindow(contentRect: frame, styleMask: style, backing: .buffered, defer: false, screen: screen)
        window.setFrame(frame, display: false)
        window.title = title
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.backgroundColor = .black
        window.collectionBehavior = [.fullScreenPrimary, .managed]
        window.acceptsMouseMovedEvents = true
        let container = NSView(frame: NSRect(origin: .zero, size: frame.size))
        container.autoresizingMask = [.width, .height]
        streamView.frame = container.bounds
        streamView.autoresizingMask = [.width, .height]
        container.addSubview(streamView)
        backdrop = ScreenBackdrop(frame: container.bounds)
        container.addSubview(backdrop)
        window.contentView = container
        self.container = container
        let delegate = SessionWindowDelegate()
        delegate.onClose = onClose
        window.delegate = delegate
        self.delegate = delegate
        self.window = window
        // Plein écran à son tour, et rien à l'écran d'ici là.
        if separateSpaces { FullScreenLine.shared.enter(window) { window.orderFront(nil) } } else { window.orderFront(nil) }
    }

    /// Le fond s'insère sous ce qui est déjà posé par-dessus la vue (passage, barre).
    func installBackdrop() {
        guard backdrop.superview == nil else { return }
        backdrop.frame = container.bounds
        container.addSubview(backdrop, positioned: .above, relativeTo: streamView)
    }

    /// Fenêtre occultée ou visible (autre espace, recouverte, réduite,
    /// passage en plein écran), et passage en plein écran fini.
    func observe(occlusion: @escaping (ScreenSurface) -> Void, fullScreen: @escaping (ScreenSurface) -> Void) {
        guard let window, observers.isEmpty else { return }
        let center = NotificationCenter.default
        observers = [
            center.addObserver(forName: NSWindow.didChangeOcclusionStateNotification, object: window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { if let self { occlusion(self) } }
            },
            center.addObserver(forName: NSWindow.didEnterFullScreenNotification, object: window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { if let self { fullScreen(self) } }
            },
        ]
    }

    var occluded: Bool {
        guard let window else { return true }
        return !window.occlusionState.contains(.visible)
    }

    /// Fin de session : la fenêtre ouverte par la session se ferme.
    func close() {
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
        backdrop.removeFromSuperview()
        guard owned, let window else { return }
        delegate?.onClose = nil
        // En plein écran (espaces séparés) : sortie d'abord, puis fermeture,
        // à son tour, 3 s au plus (une sortie refusée pendant une transition) ;
        // retirée en plein écran, la fenêtre laissait un espace noir ou figé.
        guard window.styleMask.contains(.fullScreen) || FullScreenLine.shared.holds(window) else { return drop(window) }
        FullScreenLine.shared.leave(window) { self.drop(window) }
    }

    /// Une fois : fenêtre fermée.
    private func drop(_ window: NSWindow) {
        guard window.isVisible || window.delegate != nil else { return }
        delegate?.onExitFullScreen = nil
        window.delegate = nil
        window.orderOut(nil)
        window.close()
    }
}

/// Le fond de la connexion sur un écran de plus : rien à lire, sauf pour un
/// écran que l'ordinateur n'a pas pu créer (une seule ligne).
@MainActor
final class ScreenBackdrop: NSView {
    /// Sans SwiftUI : ce fond est au-dessus de la couche Metal de l'écran (docs/surimpressions-mac.md).
    private let line = NSTextField(wrappingLabelWithString: "")

    override init(frame: NSRect) {
        super.init(frame: frame)
        autoresizingMask = [.width, .height]
        wantsLayer = true
        // Le fond du passage, sans l'accueil photographié.
        layer?.backgroundColor = CGColor(srgbRed: 0x05 / 255, green: 0x07 / 255, blue: 0x0A / 255, alpha: 1)
        line.font = Theme.variable("Archivo", 15, weight: 400, width: 100)
        line.textColor = NSColor(Theme.muted)
        line.alignment = .center
        line.isSelectable = false
        line.appearance = NSAppearance(named: .darkAqua)
        line.isHidden = true
        addSubview(line)
    }

    override func layout() {
        super.layout()
        let size = line.sizeThatFits(NSSize(width: max(0, bounds.width - 64), height: .greatestFiniteMagnitude))
        line.frame = NSRect(x: (bounds.width - size.width) / 2, y: (bounds.height - size.height) / 2, width: size.width, height: size.height).integral
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Ne capte jamais la souris : elle va à la vue de session.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    /// La ligne affichée (nil : le fond seul).
    var message: String? {
        get { line.isHidden ? nil : line.stringValue }
        set {
            line.stringValue = newValue ?? ""
            line.isHidden = newValue == nil
            needsLayout = true
        }
    }
}
