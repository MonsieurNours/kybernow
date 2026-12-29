// La barre et ses panneaux tracés dans l'image (docs/surimpressions-mac.md).
// Les vues SwiftUI restent dans la fenêtre, transparentes : clics, clavier et
// VoiceOver s'y adressent. Leur dessin est peint dans une texture quand il
// change, et la passe de la vidéo la pose. macOS ne voit qu'une couche.

import AppKit
import KyberKit
import SwiftUI

@MainActor
final class SurfacePainter {
    /// Une surface à peindre : sa place dans la vue, montrée ou non, et la commande d'où elle naît.
    struct Wanted { let id: String; let frame: CGRect; let shown: Bool; var command: CGRect? }

    private final class Surface {
        let canvas = OverlayCanvas()
        var piece: OverlayPiece?
        var front: MotionFront?
        var shown = false
        var last: Data?
    }

    /// Éteinte d'office tant que l'essai sur écran n'a pas eu lieu : `-surfacesPeintes YES`.
    static var on: Bool { UserDefaults.standard.bool(forKey: "surfacesPeintes") && SessionEngine.overlaysWork }

    private weak var host: NSView?
    private var surfaces: [String: Surface] = [:]
    private var order: [String] = []
    private var clock: Timer?
    private var until = 0.0
    /// Peintures de suite sans rien de neuf, depuis la dernière demande.
    private var same = 0
    private var events: Any?
    /// Ce qui est demandé en ce moment, et où va le résultat.
    var wanted: () -> [Wanted] = { [] }
    var push: ([OverlayPiece]) -> Void = { _ in }
    /// Pixels par point de l'image, relus à chaque peinture.
    var scale: () -> CGFloat = { 1 }
    var beam: (core: SIMD3<Float>, glow: SIMD3<Float>) = (.one, .one)
    /// Le temps de la dernière peinture, en ms (mesures).
    private(set) var cost = 0.0

    /// Une surface est encore sur l'image.
    var showing: Bool { !surfaces.isEmpty }

    init(_ host: NSView) { self.host = host }

    /// Quelque chose a pu changer : on repeint jusqu'à ce que deux peintures se suivent sans différence.
    func poke() {
        until = CACurrentMediaTime() + 0.35
        same = 0
        guard clock == nil else { return }
        let t = Timer(timeInterval: 1.0 / 30, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.tick() } }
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
        guard !surfaces.isEmpty else { return }
        surfaces = [:]
        order = []
        push([])
    }

    /// Un pas : ouvre, repeint ou ferme ; vrai si l'image a changé.
    @discardableResult func tick(at now: Double = CACurrentMediaTime()) -> Bool {
        guard let host else { clear(); return false }
        var changed = false
        for w in wanted() {
            let s = surfaces[w.id]
            if w.shown, w.frame.width > 1, w.frame.height > 1 {
                let surface = s ?? { let n = Surface(); surfaces[w.id] = n; order.append(w.id); return n }()
                if paint(surface, w.frame, host) { changed = true }
                if !surface.shown {
                    surface.shown = true
                    move(surface, w, opening: true, at: now)
                    changed = true
                }
            } else if let s, s.shown {
                // La dernière peinture reste, et le front la referme.
                s.shown = false
                move(s, w, opening: false, at: now)
                changed = true
            }
        }
        // Parties pour de bon.
        for (id, s) in surfaces where !s.shown {
            guard let g = s.piece?.gesture, (now - g.start) * 1000 < g.duration else {
                surfaces[id] = nil
                order.removeAll { $0 == id }
                changed = true
                continue
            }
        }
        if changed {
            push(order.compactMap { surfaces[$0]?.piece })
            until = max(until, now + 0.1)
        }
        // Une surface qui part ne se repeint plus : seule la fin de son geste reste à attendre.
        let leaving = surfaces.values.contains { !$0.shown }
        same = changed ? 0 : same + 1
        if !leaving, same >= 2 || now > until {
            clock?.invalidate()
            clock = nil
            if surfaces.isEmpty { clear() }
        }
        return changed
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

    /// Peint la zone ; vrai si l'image diffère de la précédente.
    private func paint(_ s: Surface, _ frame: CGRect, _ host: NSView) -> Bool {
        let k = scale(), began = Self.busy()
        // Au pixel près, comme la passe la posera.
        let x = (frame.minX * k).rounded(), y = (frame.minY * k).rounded()
        let w = Int((frame.maxX * k).rounded() - x), h = Int((frame.maxY * k).rounded() - y)
        guard let sheet = s.canvas.sheet(w, h) else { return false }
        let c = sheet.context
        c.saveGState()
        c.translateBy(x: 0, y: CGFloat(h))
        c.scaleBy(x: k, y: -k)
        c.translateBy(x: -x / k, y: -y / k)
        Self.draw(host, in: c)
        c.restoreGState()
        cost = (Self.busy() - began) * 1000
        guard let bytes = c.data else { return false }
        let now = Data(bytes: bytes, count: c.bytesPerRow * h)
        let place = CGRect(x: x / k, y: y / k, width: frame.width, height: frame.height)
        guard now != s.last || s.piece?.frame != place else { return false }
        s.last = now
        s.piece = OverlayPiece(texture: sheet.texture, frame: place, gesture: s.piece?.gesture,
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
