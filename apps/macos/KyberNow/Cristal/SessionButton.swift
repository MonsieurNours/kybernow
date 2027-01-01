// « Menu de session » en bouton flottant (docs/link-ui.md) : la pastille posée
// sur l'image, et la colonne qu'elle ouvre à côté d'elle.

import AppKit
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

/// La place de la colonne, à côté ou au-dessous de la pastille, dans l'image.
struct SessionColumnPlace: Layout {
    let button: CGRect
    /// Où est la pastille entre les bords, de 0 à 1.
    let spot: CGPoint

    static func at(button b: CGRect, spot: CGPoint, column: CGSize, area: CGSize) -> CGPoint {
        func clamp(_ v: CGFloat, _ lo: CGFloat, _ hi: CGFloat) -> CGFloat { min(max(v, lo), max(lo, hi)) }
        let panel: CGFloat = 28 * 15 + 8 + 12
        let side = spot.x < 0.02 ? 1 : spot.x > 0.98 ? -1 : 0, below = spot.y < 0.5
        var x: CGFloat, y: CGFloat
        if side == 0, column.height <= (below ? area.height - b.maxY - 8 : b.minY - 8) - 12 {
            x = b.midX - column.width / 2
            x = b.midX < area.width / 2 ? min(x, area.width - column.width - panel) : max(x, panel)
            y = below ? b.maxY + 8 : b.minY - column.height - 8
        } else {
            x = side == 1 || side == 0 && b.minX < area.width / 2 ? b.maxX + 8 : b.minX - column.width - 8
            y = spot.y > 0.5 ? b.maxY - column.height : b.minY
        }
        return CGPoint(x: clamp(x, 12, area.width - column.width - 12), y: clamp(y, 12, area.height - column.height - 12))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let v = subviews.first else { return }
        // Plus haute que l'image, elle défile.
        let whole = v.sizeThatFits(.unspecified), most = b.height - 24
        let size = whole.height <= most ? whole : v.sizeThatFits(ProposedViewSize(width: nil, height: most)), at = Self.at(button: button, spot: spot, column: size, area: b.size)
        v.place(at: CGPoint(x: b.minX + at.x, y: b.minY + at.y), proposal: ProposedViewSize(size))
    }
}

/// La pastille dessinée : le verre coupé, le bloc ; claire et son coin allumé quand la barre est ouverte.
struct SessionButtonFace: View {
    var hover = false
    var open = false
    var held = false
    /// On ne l'approche plus : elle s'efface à demi.
    var asleep = false
    @Environment(\.kn) private var kn
    static let side: CGFloat = 48
    private static let shape = KNCutShape(radius: 9, chamfer: 13)

    var body: some View {
        let lit = open || held
        ZStack {
            ZStack {
                if lit { Self.shape.fill(KN.color(0x202932, 0.96)) } else if hover { Self.shape.fill(KN.color(0x182028, 0.92)) } else { SessionGlass(shape: Self.shape, density: 0.9) }
                Self.shape.strokeBorder(KN.color(KN.Fixed.sessionLine, 0.3), lineWidth: 1)
                Canvas { ctx, size in
                    var p = Path()
                    p.move(to: CGPoint(x: size.width, y: size.height - 13))
                    p.addLine(to: CGPoint(x: size.width - 13, y: size.height))
                    if lit { ctx.drawLayer { l in l.addFilter(.blur(radius: 4)); l.stroke(p, with: .color(kn.accent), lineWidth: 4) } }
                    ctx.stroke(p, with: .color(lit ? KN.color(0xF4F1FF) : KN.color(KN.Fixed.sessionLine, 0.45)), lineWidth: 2)
                }
            }
            .clipShape(Self.shape)
            .opacity(asleep && !lit && !hover ? 0.42 : 1)
            KNMark(product: .link, side: 27)
                .scaleEffect(held ? 0.9 : 1)
                .opacity(asleep && !lit && !hover ? 0.6 : 1)
        }
        .frame(width: Self.side, height: Self.side)
        .animation(.easeOut(duration: 0.2), value: lit)
        .animation(.easeOut(duration: 0.5), value: asleep)
    }
}

/// Un signe accolé à la pastille : enregistrement, réseau faible, micro, caméra.
struct SessionSign: Identifiable, Equatable {
    enum Tone { case plain, live, warn }
    let id: String
    let icon: KN.Icon
    var tone = Tone.plain
    let label: String
}

struct SessionSigns: View {
    let signs: [SessionSign]
    @Environment(\.kn) private var kn
    var body: some View {
        HStack(spacing: 1) {
            ForEach(signs) { s in
                KNIcon(s.icon, side: 17.4, color: s.tone == .live ? KN.color(0xFF7A7A) : s.tone == .warn ? kn.warn : kn.text, filled: s.icon == .rond)
                    .frame(width: 28, height: 30)
                    .background(KN.color(KN.Fixed.sessionGlass, 0.88))
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 6))
        .fixedSize()
    }
}

/// La pastille sur l'image de l'écran principal. Un clic (appui et relâchement
/// sans déplacement) ouvre la barre à côté d'elle, un autre la referme ; un
/// appui suivi d'un déplacement la déplace, et elle rejoint le bord le plus
/// proche, un coin s'il est près. Rien de tout cela ne part à l'ordinateur.
/// Une vue AppKit à part, hors de la couche SwiftUI de la session (qui sort de
/// la composition quand elle n'a rien à montrer). Sa place est gardée pour cet
/// ordinateur sur ce Mac (pas synchronisée : les écrans diffèrent).
final class FloatingMenuButton: NSView {
    static let size = SessionButtonFace.side
    static let margin: CGFloat = 12
    /// Au-delà de ce déplacement (points), un appui déplace la pastille.
    static let dragThreshold: CGFloat = 4
    /// À moins de cela d'un coin, elle y va.
    static let corner: CGFloat = 84

    /// Le clic : la session ouvre sa barre, ou la referme quand elle est ouverte.
    var onClick: (() -> Void)?
    /// La barre est ouverte.
    var active = false { didSet { if active != oldValue { wake(); refresh() } } }
    /// Le clavier est dessus (Tab) : les flèches la déplacent.
    var chosen = false { didSet { if chosen != oldValue { wake(); refresh() } } }
    var signs: [SessionSign] = [] { didSet { if signs != oldValue { refresh() } } }

    private let placeKey: String, formerKey: String
    private let face: NSHostingView<AnyView>
    private let badge: NSHostingView<AnyView>
    private let cover: PaintVeil
    private var tracking: NSTrackingArea?
    /// L'appui en cours : où il a commencé (fenêtre) et l'origine de la pastille.
    private var press: (start: NSPoint, origin: NSPoint)?
    private var trail: [(at: TimeInterval, point: NSPoint)] = []
    private var dragging = false
    private var hovered = false { didSet { if hovered != oldValue { wake(); refresh() } } }
    private var asleep = false { didSet { if asleep != oldValue { refresh() } } }
    private var sleep: DispatchWorkItem?
    /// Plein écran, sortie, taille : la place est refaite une fois la fenêtre posée.
    private var windowObservers: [NSObjectProtocol] = []
    private let tint: KN.Tint

    /// Dessiné dans l'image : la vue ne montre rien, et garde la souris et VoiceOver.
    var isPainted = false {
        didSet {
            guard isPainted != oldValue else { return }
            cover.isClear = isPainted
            refresh()
        }
    }
    /// Le dessin a changé, ou la pastille a bougé.
    var onRedraw: (() -> Void)?
    /// La pastille et ses signes, pour la passe de la vidéo.
    var painted: [SurfacePainter.Wanted] {
        let r = rectFromTop, on = !isHidden && superview != nil && isPainted
        let b = CGRect(x: r.minX + badge.frame.minX, y: r.minY + (r.height - badge.frame.maxY), width: badge.frame.width, height: badge.frame.height)
        return [.init(id: "pastille", frame: r, shown: on, view: face, home: true), .init(id: "signes", frame: b, shown: on && !badge.isHidden, view: badge, home: true)]
    }
    override func setFrameOrigin(_ p: NSPoint) {
        super.setFrameOrigin(p)
        cover.settle()
        onRedraw?()
    }

    init(hostID: UUID, tint: KN.Tint) {
        placeKey = "menuButtonPlace." + hostID.uuidString
        formerKey = "menuButtonSpot." + hostID.uuidString
        self.tint = tint
        face = NSHostingView(rootView: AnyView(EmptyView()))
        badge = NSHostingView(rootView: AnyView(EmptyView()))
        let both = NSView(frame: NSRect(x: 0, y: 0, width: Self.size, height: Self.size))
        both.wantsLayer = true
        both.clipsToBounds = false
        cover = PaintVeil(both)
        super.init(frame: NSRect(x: 0, y: 0, width: Self.size, height: Self.size))
        wantsLayer = true
        clipsToBounds = false
        face.frame = bounds
        // Une enveloppe, pas les vues : transparentes elles-mêmes, elles ne se peindraient pas.
        cover.clipsToBounds = false
        both.addSubview(face)
        both.addSubview(badge)
        addSubview(cover)
        setAccessibilityElement(true)
        setAccessibilityRole(.button)
        setAccessibilityCustomActions([(0, 0, "topLeft"), (1, 0, "topRight"), (0, 1, "bottomLeft"), (1, 1, "bottomRight")].map { x, y, name in
            NSAccessibilityCustomAction(name: t("position." + name)) { [weak self] in self?.go(CGPoint(x: x, y: y)); return true }
        })
        refresh()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) n'est pas pris en charge") }

    private func refresh() {
        let kn = KNPalette(dark: true, tint: tint)
        face.rootView = AnyView(SessionButtonFace(hover: hovered, open: active, held: dragging, asleep: asleep).knFocusRing(chosen, radius: 9, gap: 2).environment(\.kn, kn).environment(\.colorScheme, .dark))
        badge.isHidden = signs.isEmpty || active
        if !signs.isEmpty { badge.rootView = AnyView(SessionSigns(signs: signs).environment(\.kn, kn)) }
        placeBadge()
        let label = active ? t("common.closeTheSessionBar") : String(localized: "Menu de la session (glisser pour déplacer)")
        toolTip = isPainted ? nil : label
        onRedraw?()
        setAccessibilityLabel(([label] + signs.map(\.label)).joined(separator: ". "))
    }

    private func placeBadge() {
        let s = badge.fittingSize
        badge.frame = NSRect(x: spot.x > 0.5 ? -5 - s.width : Self.size + 5, y: (Self.size - s.height) / 2, width: s.width, height: s.height)
    }

    /// On s'en approche ou elle change : pleine, puis à demi effacée.
    func wake() {
        sleep?.cancel()
        asleep = false
        guard !active, !hovered else { return }
        let work = DispatchWorkItem { [weak self] in if let self, !self.active, !self.hovered, !self.dragging { self.asleep = true } }
        sleep = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.8, execute: work)
    }

    override var isHidden: Bool {
        didSet {
            guard isHidden != oldValue else { return }
            if isHidden {
                hovered = false
                press = nil
                dragging = false
            } else { wake() }
        }
    }

    /// Sa place dans la vue de session, origine en haut à gauche (le repère de la barre).
    var rectFromTop: CGRect {
        let height = superview?.bounds.height ?? 0
        return CGRect(x: frame.minX, y: height - frame.maxY, width: frame.width, height: frame.height)
    }

    // MARK: Place

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        place()
    }

    /// Refaite quand la fenêtre a fini d'entrer en plein écran, d'en sortir ou
    /// de changer de taille : placée pendant le passage, la pastille restait à
    /// mi-hauteur (vu le 02/12/2026).
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        windowObservers.forEach(NotificationCenter.default.removeObserver)
        windowObservers = []
        if let window {
            let names: [Notification.Name] = [NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification,
                                              NSWindow.didResizeNotification, NSWindow.didChangeScreenNotification]
            windowObservers = names.map { name in
                NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.place() }
                }
            }
        }
        place()
    }

    override func resize(withOldSuperviewSize oldSize: NSSize) { place() }

    /// Où elle peut aller : à douze points des bords, sous la barre de titre d'une fenêtre.
    private var free: (left: CGFloat, top: CGFloat, width: CGFloat, height: CGFloat) {
        let area = superview?.bounds.size ?? .zero
        var top = Self.margin
        // La barre de titre seule, jamais plus : pendant un passage en plein écran, contentLayoutRect n'est pas à jour.
        if let window, !window.styleMask.contains(.fullScreen) { top += min(max(0, area.height - window.contentLayoutRect.maxY), 60) }
        return (Self.margin, top, max(1, area.width - Self.size - 2 * Self.margin), max(1, area.height - Self.size - top - Self.margin))
    }

    /// De 0 (bord gauche, haut) à 1 (bord droit, bas).
    private(set) var spot: CGPoint {
        get {
            let d = UserDefaults.standard
            if let f = d.array(forKey: placeKey) as? [Double], f.count == 2, f.allSatisfy(\.isFinite) { return CGPoint(x: min(1, max(0, f[0])), y: min(1, max(0, f[1]))) }
            // Avant la 0.90 : le centre, en fractions de l'image.
            if let f = d.array(forKey: formerKey) as? [Double], f.count == 2, f.allSatisfy(\.isFinite), let area = superview?.bounds.size, area.width > 0 {
                let r = free
                return Self.settled(CGPoint(x: f[0] * area.width - Self.size / 2 - r.left, y: f[1] * area.height - Self.size / 2 - r.top), in: CGSize(width: r.width, height: r.height))
            }
            return .zero
        }
        set { UserDefaults.standard.set([Double(newValue.x), Double(newValue.y)], forKey: placeKey) }
    }

    private func origin(_ s: CGPoint) -> NSPoint {
        let r = free, area = superview?.bounds.size ?? .zero
        return NSPoint(x: (r.left + s.x * r.width).rounded(), y: (area.height - Self.size - r.top - s.y * r.height).rounded())
    }

    func place() {
        guard let area = superview?.bounds, area.width > 0, area.height > 0, !dragging else { return }
        setFrameOrigin(origin(spot))
        placeBadge()
    }

    /// Le bord le plus proche ; un coin s'il est à moins de 84 points.
    static func settled(_ p: CGPoint, in size: CGSize) -> CGPoint {
        let x = min(max(p.x, 0), size.width), y = min(max(p.y, 0), size.height)
        var s = CGPoint(x: x / max(1, size.width), y: y / max(1, size.height))
        let near = min(x, size.width - x, y, size.height - y)
        func corner(_ v: CGFloat, _ n: CGFloat) -> CGFloat { v * n < Self.corner ? 0 : (1 - v) * n < Self.corner ? 1 : v }
        if near == x || near == size.width - x {
            s.x = near == x ? 0 : 1
            s.y = corner(s.y, size.height)
        } else {
            s.y = near == y ? 0 : 1
            s.x = corner(s.x, size.width)
        }
        return s
    }

    private static let names = [["topLeft", "top", "topRight"], ["left", "", "right"], ["bottomLeft", "bottom", "bottomRight"]]

    /// Une flèche : la place voisine le long des bords. Rend son nom, pour le lecteur d'écran.
    func step(_ dx: Int, _ dy: Int) -> String {
        let now = spot
        var x = Int((now.x * 2).rounded()), y = Int((now.y * 2).rounded())
        (x, y) = (min(2, max(0, x + dx)), min(2, max(0, y + dy)))
        // Le milieu de l'image n'est pas une place : on va au bord d'en face.
        if x == 1, y == 1 { (x, y) = (min(2, max(0, x + dx)), min(2, max(0, y + dy))) }
        go(CGPoint(x: Double(x) / 2, y: Double(y) / 2))
        return t("position." + Self.names[y][x])
    }

    /// Où elle va (sa place finale, pendant qu'elle glisse).
    var targetFromTop: CGRect {
        let o = origin(spot), height = superview?.bounds.height ?? 0
        return CGRect(x: o.x, y: height - o.y - Self.size, width: Self.size, height: Self.size)
    }

    private func go(_ s: CGPoint) {
        spot = s
        let to = origin(s)
        if NSWorkspace.shared.accessibilityDisplayShouldReduceMotion { setFrameOrigin(to) } else {
            NSAnimationContext.runAnimationGroup { c in
                c.duration = 0.42
                c.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 1.15, 0.35, 1)
                animator().setFrameOrigin(to)
            }
        }
        wake()
        refresh()
    }

    // MARK: Souris

    override func hitTest(_ point: NSPoint) -> NSView? { !isHidden && frame.contains(point) ? self : nil }
    /// Le premier clic dans une fenêtre de session qui n'a pas le clavier compte.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeInActiveApp, .cursorUpdate], owner: self)
        addTrackingArea(area)
        tracking = area
    }

    override func mouseEntered(with event: NSEvent) { hovered = true }
    override func mouseExited(with event: NSEvent) { if press == nil { hovered = false } }

    /// Le pointeur du Mac sur la pastille, pas la forme de celui de l'ordinateur.
    override func cursorUpdate(with event: NSEvent) { NSCursor.arrow.set() }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .arrow) }

    override func mouseDown(with event: NSEvent) {
        press = (event.locationInWindow, frame.origin)
        trail = [(event.timestamp, event.locationInWindow)]
        dragging = false
        hovered = true
    }

    override func mouseDragged(with event: NSEvent) {
        guard let press, let area = superview?.bounds else { return }
        let dx = event.locationInWindow.x - press.start.x, dy = event.locationInWindow.y - press.start.y
        if !dragging, hypot(dx, dy) <= Self.dragThreshold { return }
        // On la déplace : la barre ouverte se referme.
        if !dragging, active { onClick?() }
        if !dragging { dragging = true; refresh() }
        trail = trail.suffix(5) + [(event.timestamp, event.locationInWindow)]
        setFrameOrigin(NSPoint(x: min(max(press.origin.x + dx, 0), max(0, area.width - Self.size)), y: min(max(press.origin.y + dy, 0), max(0, area.height - Self.size))))
    }

    override func mouseUp(with event: NSEvent) {
        guard press != nil else { return }
        let moved = dragging
        press = nil
        dragging = false
        if moved, let area = superview?.bounds, let first = trail.first, let last = trail.last {
            // Lancée, elle continue un peu avant de rejoindre un bord.
            let dt = last.at - first.at, fresh = event.timestamp - last.at < 0.08 && dt > 0.01, r = free
            let v = fresh ? CGPoint(x: (last.point.x - first.point.x) / dt, y: (last.point.y - first.point.y) / dt) : .zero
            go(Self.settled(CGPoint(x: frame.minX - r.left + v.x * 0.14, y: area.height - frame.maxY - r.top - v.y * 0.14), in: CGSize(width: r.width, height: r.height)))
        } else if bounds.contains(convert(event.locationInWindow, from: nil)) {
            onClick?()
        }
        if !bounds.contains(convert(event.locationInWindow, from: nil)) { hovered = false }
    }

    // Les autres boutons et la molette sur la pastille ne vont pas à l'ordinateur.
    override func rightMouseDown(with event: NSEvent) {}
    override func rightMouseUp(with event: NSEvent) {}
    override func otherMouseDown(with event: NSEvent) {}
    override func otherMouseUp(with event: NSEvent) {}
    override func scrollWheel(with event: NSEvent) {}

    override func accessibilityPerformPress() -> Bool {
        onClick?()
        return true
    }
}
