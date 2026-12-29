// La barre et ses panneaux tracés dans l'image (docs/surimpressions-mac.md).
// Les vues SwiftUI restent dans la fenêtre, transparentes : clics, clavier et
// VoiceOver s'y adressent. Leur dessin est peint dans une texture quand il
// change, et la passe de la vidéo la pose. macOS ne voit qu'une couche.
//
// Le fil principal envoie aussi la souris et le clavier : il ne peint que ce qui
// a changé, par tranches, et rend la main entre deux.

import AppKit
import KyberKit
import SwiftUI

/// Ce que montrent les couches de la vue, pour savoir ce qui a changé sans rien dessiner. SwiftUI
/// ne modifie pas le contenu d'une couche, il le remplace : un autre objet, un autre dessin.
@MainActor
struct LayerScan {
    private struct Mark {
        /// Retenus : une adresse rendue puis reprise passerait pour la même.
        let layer: CALayer, contents: AnyObject?
        let frame: CGRect, cut: CGRect, origin: CGPoint, opacity: Float, hidden: Bool, radius: CGFloat
        let ground: CGColor?, fill: CGColor?, stroke: CGColor?, path: CGPath?, dash: Double
        let parent: ObjectIdentifier?, index: Int
        /// Tout ce qu'elle porte, en points de la vue.
        var area: CGRect

        func same(_ o: Mark) -> Bool {
            contents === o.contents && cut == o.cut && frame == o.frame && origin == o.origin && opacity == o.opacity && hidden == o.hidden && radius == o.radius
                && parent == o.parent && index == o.index && dash == o.dash
                && (ground === o.ground || ground == o.ground) && (fill === o.fill || fill == o.fill) && (stroke === o.stroke || stroke == o.stroke)
                && (path === o.path || path == o.path)
        }
    }
    private var marks: [ObjectIdentifier: Mark] = [:]

    /// Les zones qui ont changé depuis le dernier relevé, en points de la vue. `live` : celles des
    /// files d'images (un dessin animé), dont le contenu change sans le dire.
    mutating func changes(of root: CALayer) -> (zones: [CGRect], live: [CGRect]) {
        var now: [ObjectIdentifier: Mark] = [:]
        now.reserveCapacity(marks.count + 16)
        var zones: [CGRect] = [], live: [CGRect] = []
        @discardableResult func visit(_ l: CALayer, _ at: CGPoint, _ around: CGRect, _ parent: ObjectIdentifier?, _ index: Int) -> CGRect {
            // Un dessin en attente se fait ici : sinon la couche montrerait encore l'ancien.
            if l.needsDisplay() { l.displayIfNeeded() }
            let id = ObjectIdentifier(l), f = l.frame, b = l.bounds.origin
            let place = parent == nil ? f.offsetBy(dx: -f.minX, dy: -f.minY) : f.offsetBy(dx: at.x, dy: at.y)
            let inner = CGPoint(x: place.minX - b.x, y: place.minY - b.y)
            // SwiftUI pose ses textes dans des couches sans taille, découpées dans une planche : la zone est celle du parent.
            var area = l.contents != nil && (place.width < 1 || place.height < 1) ? around : place
            for (i, c) in (l.sublayers ?? []).enumerated() where !l.isHidden { area = area.union(visit(c, inner, place, id, i)) }
            if let m = l.mask { visit(m, inner, place, id, -1) }
            let shape = l as? CAShapeLayer
            let mark = Mark(layer: l, contents: l.contents.map { $0 as AnyObject }, frame: f, cut: l.contentsRect, origin: b, opacity: l.opacity, hidden: l.isHidden, radius: l.cornerRadius,
                            ground: l.backgroundColor, fill: shape?.fillColor, stroke: shape?.strokeColor, path: shape?.path, dash: Double(shape?.lineDashPhase ?? 0) + Double(shape?.strokeEnd ?? 0),
                            parent: parent, index: index, area: area)
            now[id] = mark
            if let old = marks[id] {
                if !old.same(mark) { zones.append(old.area); zones.append(area) } else if mark.contents.map({ "\(type(of: $0))".contains("ImageQueue") }) == true { live.append(area) }
            } else { zones.append(area) }
            return area
        }
        root.layoutIfNeeded()
        visit(root, .zero, .zero, nil, 0)
        for (id, old) in marks where now[id] == nil { zones.append(old.area) }
        marks = now
        return (zones, live)
    }

    mutating func forget() { marks = [:] }
}

@MainActor
final class SurfacePainter {
    /// Une surface à peindre : sa place dans la vue, montrée ou non, et la commande d'où elle naît.
    struct Wanted { let id: String; let frame: CGRect; let shown: Bool; var command: CGRect? }

    private final class Surface {
        let canvas = OverlayCanvas()
        var piece: OverlayPiece?
        var front: MotionFront?
        var shown = false
        /// La feuille en cours, ses pixels par point et ce qu'il y reste à peindre (pixels, origine en haut).
        var sheet: (context: CGContext, texture: MTLTexture)?
        var last: CGContext?
        var at = CGRect.zero, scale: CGFloat = 1
        var todo: [CGRect] = []
    }

    /// Éteinte d'office tant que l'essai sur écran n'a pas eu lieu : `-surfacesPeintes YES`.
    static var on: Bool { UserDefaults.standard.bool(forKey: "surfacesPeintes") && SessionEngine.overlaysWork }
    /// Le temps de fil principal d'une tranche, en ms : au-delà, la suite attend le tour de boucle d'après.
    static let slice = 1.2
    /// Une bande : tant de pixels en tout, large ou haute selon la zone.
    private static let band: CGFloat = 12_000
    /// À l'ouverture, la personne attend : des tranches plus longues, et moins nombreuses.
    private static let firstSlice = 4.0, firstBand: CGFloat = 60_000

    private weak var host: NSView?
    private var surfaces: [String: Surface] = [:]
    private var order: [String] = []
    private var scan = LayerScan()
    private var clock: Timer?
    private var until = 0.0
    private var resumed = false
    /// Relevés de suite sans rien de neuf, depuis la dernière demande.
    private var same = 0
    private var events: Any?
    /// Ce qui est demandé en ce moment, et où va le résultat.
    var wanted: () -> [Wanted] = { [] }
    var push: ([OverlayPiece]) -> Void = { _ in }
    /// Pixels par point de l'image, relus à chaque peinture.
    var scale: () -> CGFloat = { 1 }
    var beam: (core: SIMD3<Float>, glow: SIMD3<Float>) = (.one, .one)
    /// Le temps de fil principal de chaque tour, en ms, s'il est mesuré (essais).
    var measure: ((Double) -> Void)?

    /// Une surface est encore sur l'image.
    var showing: Bool { !surfaces.isEmpty }

    /// Plus rien à peindre.
    var idle: Bool { surfaces.values.allSatisfy { $0.todo.isEmpty } }

    init(_ host: NSView) { self.host = host }

    /// Quelque chose a pu changer : on regarde jusqu'à deux relevés de suite sans différence.
    func poke() {
        until = CACurrentMediaTime() + 0.35
        same = 0
        guard clock == nil else { return }
        let t = Timer(timeInterval: 1.0 / 60, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.tick() } }
        RunLoop.main.add(t, forMode: .common)
        clock = t
        if events == nil {
            // Survol, glissière, défilement : SwiftUI change seul, sans le dire à la session.
            events = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown, .leftMouseDragged, .leftMouseUp, .scrollWheel, .keyDown, .keyUp, .flagsChanged]) { [weak self] e in
                MainActor.assumeIsolated { if let self, !self.surfaces.isEmpty { self.poke() } }
                return e
            }
        }
    }

    /// Plus rien sur l'image, tout de suite.
    func clear() {
        clock?.invalidate()
        clock = nil
        if let events { NSEvent.removeMonitor(events) }
        events = nil
        scan.forget()
        guard !surfaces.isEmpty else { return }
        surfaces = [:]
        order = []
        push([])
    }

    /// Un tour : ce qui a changé, une tranche de peinture, puis ce qui s'ouvre ou se ferme. Vrai si l'image a changé.
    @discardableResult func tick(at now: Double = CACurrentMediaTime()) -> Bool {
        guard let host, let root = host.layer else { clear(); return false }
        let began = Self.busy()
        defer { measure?((Self.busy() - began) * 1000) }
        let list = wanted(), k = scale()
        // Un dessin animé se repeint à chaque relevé, sans compter pour un changement : sinon on n'arrêterait pas.
        let (fresh, live) = scan.changes(of: root), zones = fresh + (resumed ? [] : live)
        var changed = false, busy = false, moved = false
        for w in list {
            let s = surfaces[w.id]
            if w.shown, w.frame.width > 1, w.frame.height > 1 {
                let surface = s ?? { let n = Surface(); surfaces[w.id] = n; order.append(w.id); return n }()
                prepare(surface, w.frame, k, zones)
                if paint(surface, host, since: began) {
                    changed = true
                } else if !surface.todo.isEmpty { busy = true }
                // Elle ne paraît qu'entière.
                if !surface.shown, surface.piece != nil, surface.todo.isEmpty {
                    surface.shown = true
                    move(surface, w, opening: true, at: max(now, CACurrentMediaTime()))
                    changed = true
                    moved = true
                }
            } else if let s, s.shown {
                // La dernière peinture reste, et le front la referme.
                s.shown = false
                s.todo = []
                s.sheet = nil
                move(s, w, opening: false, at: now)
                changed = true
                moved = true
            }
        }
        // Parties pour de bon.
        for (id, s) in surfaces where !s.shown && s.todo.isEmpty {
            guard let g = s.piece?.gesture, (now - g.start) * 1000 < g.duration else {
                surfaces[id] = nil
                order.removeAll { $0 == id }
                changed = true
                continue
            }
        }
        if changed {
            push(order.compactMap { id in surfaces[id].flatMap { $0.shown || $0.piece?.gesture != nil ? $0.piece : nil } })
            until = max(until, now + 0.1)
        }
        if busy { resume() }
        // Une surface qui part ne se repeint plus : seule la fin de son geste reste à attendre.
        let leaving = surfaces.values.contains { !$0.shown }
        same = moved || busy || !fresh.isEmpty ? 0 : same + 1
        if !leaving, same >= 2 || now > until, !busy {
            clock?.invalidate()
            clock = nil
            if surfaces.isEmpty { clear() }
        }
        return changed
    }

    /// La tranche suivante au tour de boucle d'après : la souris et le clavier passent entre deux.
    private func resume() {
        guard !resumed, clock != nil else { return }
        resumed = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            resumed = false
            if clock != nil { tick() }
        }
    }

    private func move(_ s: Surface, _ w: Wanted, opening: Bool, at now: Double) {
        guard var piece = s.piece else { return }
        guard !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else {
            let ms = opening ? KN.Motion.reducedOpen : KN.Motion.reducedClose
            // Mouvement réduit : un fondu ; la surface entière est en deçà du front.
            piece.gesture = .init(start: now, duration: ms, fromEnd: false, opening: false) { t in (1e5, opening ? min(1, t / ms) : max(0, 1 - t / ms)) }
            s.piece = piece
            if opening { settle(s, after: ms) }
            return
        }
        let command = w.command.map { $0.offsetBy(dx: -piece.frame.minX, dy: -piece.frame.minY) }
        // Reprise en plein geste : le front repart d'où il est.
        let resuming = s.front.flatMap { f in piece.gesture.flatMap { g in (now - g.start) * 1000 < g.duration ? (f, (now - g.start) * 1000) : nil } }
        let front = opening
            ? MotionFront.open(piece.frame.size, chamfer: KN.Chamfer.session, command: command, resuming: resuming)
            : MotionFront.close(piece.frame.size, chamfer: KN.Chamfer.session, command: command, resuming: resuming)
        s.front = front
        piece.gesture = .init(start: now, duration: front.duration, fromEnd: front.fromEnd, opening: opening) { (front.distance(at: $0), front.fade(at: $0)) }
        s.piece = piece
    }

    /// Un fondu d'ouverture fini n'est plus une fermeture : la surface est entière.
    private func settle(_ s: Surface, after ms: Double) {
        let start = s.piece?.gesture?.start
        DispatchQueue.main.asyncAfter(deadline: .now() + ms / 1000 - 0.01) { [weak self, weak s] in
            guard let self, let s, s.shown, s.piece?.gesture?.start == start else { return }
            s.piece?.gesture = nil
            self.push(self.order.compactMap { self.surfaces[$0]?.piece })
        }
    }

    /// Ce qu'il faut repeindre de cette surface, ajouté à ce qui l'attend déjà.
    private func prepare(_ s: Surface, _ frame: CGRect, _ k: CGFloat, _ zones: [CGRect]) {
        // Au pixel près, comme la passe la posera.
        let at = CGRect(x: (frame.minX * k).rounded(), y: (frame.minY * k).rounded(), width: 0, height: 0)
            .union(CGRect(x: (frame.maxX * k).rounded(), y: (frame.maxY * k).rounded(), width: 0, height: 0))
        let whole = CGRect(origin: .zero, size: at.size)
        if at.size != s.at.size || k != s.scale || s.piece == nil && s.sheet == nil {
            // Une autre taille : tout est à refaire, sur une feuille neuve.
            s.sheet = nil
            s.last = nil
            s.todo = [whole]
        } else if at.origin != s.at.origin, !zones.isEmpty || s.piece != nil {
            // Déplacée : le même dessin, ailleurs ; les zones de l'ancienne place n'en sont pas.
            s.todo = [whole]
        } else {
            for z in zones {
                let r = CGRect(x: z.minX * k - at.minX, y: z.minY * k - at.minY, width: z.width * k, height: z.height * k).insetBy(dx: -1, dy: -1).integral.intersection(whole)
                if r.width > 0, r.height > 0 { add(r, to: s) }
            }
        }
        s.at = at
        s.scale = k
    }

    /// Des zones qui se touchent n'en font qu'une, si cela ne fait pas repeindre beaucoup plus.
    private func add(_ r: CGRect, to s: Surface) {
        var r = r, i = 0
        while i < s.todo.count {
            let t = s.todo[i], u = t.union(r)
            if t.intersects(r) || u.width * u.height <= 1.3 * (t.width * t.height + r.width * r.height) { r = u; s.todo.remove(at: i); i = 0 } else { i += 1 }
        }
        s.todo.append(r)
    }

    /// Une tranche ; vrai quand la surface est à jour et vient de changer.
    private func paint(_ s: Surface, _ host: NSView, since began: Double) -> Bool {
        guard !s.todo.isEmpty else { return false }
        let w = Int(s.at.width), h = Int(s.at.height)
        if s.sheet == nil {
            guard let sheet = s.canvas.sheet(w, h) else { s.todo = []; return false }
            // Repart de la peinture à l'écran ; seul le reste est à faire.
            if let old = s.last?.data, let new = sheet.context.data { memcpy(new, old, sheet.context.bytesPerRow * h) }
            s.sheet = sheet
        }
        guard let sheet = s.sheet else { return false }
        let c = sheet.context, k = s.scale
        var first = true
        let slice = s.shown ? Self.slice : Self.firstSlice, band = s.shown ? Self.band : Self.firstBand
        while var r = s.todo.last, first || (Self.busy() - began) * 1000 < slice {
            first = false
            s.todo.removeLast()
            let rows = max(8, (band / r.width).rounded(.down))
            if r.height > rows {
                s.todo.append(CGRect(x: r.minX, y: r.minY + rows, width: r.width, height: r.height - rows))
                r.size.height = rows
            }
            c.saveGState()
            c.clip(to: CGRect(x: r.minX, y: CGFloat(h) - r.maxY, width: r.width, height: r.height))
            c.clear(CGRect(x: 0, y: 0, width: w, height: h))
            c.translateBy(x: 0, y: CGFloat(h))
            c.scaleBy(x: k, y: -k)
            c.translateBy(x: -s.at.minX / k, y: -s.at.minY / k)
            Self.draw(host, in: c)
            c.restoreGState()
        }
        guard s.todo.isEmpty else { return false }
        s.last = c
        s.sheet = nil
        s.piece = OverlayPiece(texture: sheet.texture, frame: CGRect(x: s.at.minX / k, y: s.at.minY / k, width: s.at.width / k, height: s.at.height / k), gesture: s.piece?.gesture,
                               beam: (beam.core, beam.glow, Float(KN.Motion.frontInset), Float(KN.Motion.frontThickness)))
        return true
    }

    /// Le temps de processeur de ce fil, en secondes : juste même sur un Mac chargé.
    static func busy() -> Double {
        var t = timespec()
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t)
        return Double(t.tv_sec) + Double(t.tv_nsec) / 1e9
    }

    /// Le dessin de la vue, repère en haut à gauche, y vers le bas.
    static func draw(_ host: NSView, in c: CGContext) { host.layer?.render(in: c) }
}
