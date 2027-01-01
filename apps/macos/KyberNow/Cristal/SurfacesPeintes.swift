// La barre et ses panneaux tracés dans l'image (docs/surimpressions-mac.md).
// Avant et après la vidéo, les textes de la connexion, d'un échec et de la fin se posent de la même
// façon dans l'image du bloc de cristal. Les vues SwiftUI restent dans la fenêtre, transparentes : clics, clavier et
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
        let ground: CGColor?, edge: CGColor?, fill: CGColor?, stroke: CGColor?, path: CGPath?, dash: Double
        let parent: ObjectIdentifier?, index: Int
        /// Sa place, puis tout ce qu'elle porte, en points de la vue.
        let place: CGRect
        var area: CGRect

        func same(_ o: Mark) -> Bool {
            contents === o.contents && cut == o.cut && frame == o.frame && origin == o.origin && opacity == o.opacity && hidden == o.hidden && radius == o.radius
                && parent == o.parent && index == o.index && dash == o.dash
                && (ground === o.ground || ground == o.ground) && (edge === o.edge || edge == o.edge) && (fill === o.fill || fill == o.fill) && (stroke === o.stroke || stroke == o.stroke)
                && (path === o.path || path == o.path)
        }
    }
    private var marks: [ObjectIdentifier: Mark] = [:]
    /// Les zones où quelque chose se voit, au dernier relevé.
    private(set) var ink: [CGRect] = []

    /// Les zones qui ont changé depuis le dernier relevé, en points de la vue. `live` : celles des files d'images
    /// (un dessin animé), dont le contenu change sans le dire. Une fois la vue détachée, les textes ne le disent
    /// pas non plus : on compare leur empreinte. Ceux qui viennent de changer à chaque relevé, les autres un relevé
    /// sur huit (sur quatre pour une petite marque), chacun son tour ; `all` : tous.
    mutating func changes(of root: CALayer, all: Bool = true) -> (zones: [CGRect], live: [CGRect]) {
        var now: [ObjectIdentifier: Mark] = [:]
        now.reserveCapacity(marks.count + 16)
        turn += 1
        var texts = 0
        var zones: [CGRect] = [], live: [CGRect] = [], seen: [CGRect] = []
        @discardableResult func visit(_ l: CALayer, _ at: CGPoint, _ around: CGRect, _ clip: CGRect, _ alpha: Float, _ parent: ObjectIdentifier?, _ index: Int) -> CGRect {
            // Un dessin en attente se fait ici : sinon la couche montrerait encore l'ancien.
            if l.needsDisplay() { l.displayIfNeeded() }
            // Un texte ou un tracé que SwiftUI dessine à la demande : détachée, la couche se dessine bien
            // mais n'a jamais de contenu à comparer.
            let drawnHere = Self.draws(l)
            let id = ObjectIdentifier(l), f = l.frame, b = l.bounds.origin
            let place = parent == nil ? f.offsetBy(dx: -f.minX, dy: -f.minY) : f.offsetBy(dx: at.x, dy: at.y)
            let inner = CGPoint(x: place.minX - b.x, y: place.minY - b.y)
            // SwiftUI pose ses textes dans des couches sans taille, découpées dans une planche : la zone est celle du parent.
            let own = l.contents != nil && (place.width < 1 || place.height < 1) ? around : place
            let shape = l as? CAShapeLayer
            // Un tracé se dessine où il est, même dans une couche sans taille : c'est le cas des découpes.
            let traced = shape?.path.map { $0.boundingBoxOfPath }.flatMap { $0.isNull || $0.isInfinite ? nil : $0.offsetBy(dx: inner.x, dy: inner.y).insetBy(dx: -(shape?.lineWidth ?? 0) / 2, dy: -(shape?.lineWidth ?? 0) / 2) }
            let drawn = traced.map { own.width < 1 || own.height < 1 ? $0 : own.union($0) } ?? own
            var area = drawn, inside = l.masksToBounds ? clip.intersection(place) : clip
            // La vue relevée compte entière : c'est son enveloppe qui la rend transparente.
            let dim = l.isHidden ? 0 : parent == nil ? 1 : alpha * l.opacity
            if let m = l.mask {
                // Une découpe dont on ne sait pas la taille ne cache rien au relevé.
                let hole = visit(m, inner, place, .null, 0, id, -1)
                if hole.width >= 1, hole.height >= 1 { inside = inside.intersection(hole) }
            }
            for (i, c) in (l.sublayers ?? []).enumerated() where !l.isHidden { area = area.union(visit(c, inner, place, inside, dim, id, i)) }
            if dim > 0.02, drawnHere || l.contents != nil || (l.backgroundColor?.alpha ?? 0) > 0 || l.borderWidth > 0 && (l.borderColor?.alpha ?? 0) > 0 || shape?.path != nil && ((shape?.fillColor?.alpha ?? 0) > 0 || (shape?.strokeColor?.alpha ?? 0) > 0) {
                let r = drawn.intersection(inside)
                if r.width > 0.5, r.height > 0.5 { seen.append(r) }
            }
            let mark = Mark(layer: l, contents: l.contents.map { $0 as AnyObject }, frame: f, cut: l.contentsRect, origin: b, opacity: l.opacity, hidden: l.isHidden, radius: l.cornerRadius,
                            ground: l.backgroundColor, edge: l.borderWidth > 0 ? l.borderColor : nil, fill: shape?.fillColor, stroke: shape?.strokeColor, path: shape?.path, dash: Double(shape?.lineDashPhase ?? 0) + Double(shape?.strokeEnd ?? 0),
                            parent: parent, index: index, place: place, area: area)
            now[id] = mark
            if let old = marks[id] {
                if !old.same(mark) { zones.append(old.area); zones.append(area) } else if mark.contents.map({ "\(type(of: $0))".contains("ImageQueue") }) == true { live.append(area) }
            } else { zones.append(area) }
            if drawnHere, l.contents == nil {
                texts += 1
                let old = prints[id]
                if old == nil || all || turn - old!.moved < 12 || (turn + texts) % (max(place.width, place.height) <= 48 ? 4 : 8) == 0 {
                    let sum = Self.print(l)
                    if let old, old.sum != sum { zones.append(area) }
                    if old?.sum != sum { prints[id] = (sum, turn) }
                }
            }
            return area
        }
        root.layoutIfNeeded()
        visit(root, .zero, .zero, .infinite, 1, nil, 0)
        for (id, old) in marks where now[id] == nil { zones.append(old.area); prints[id] = nil }
        marks = now
        ink = seen
        return (zones, live)
    }

    /// Ce qui se voit hors de ces cadres, réuni par voisinage : chaque avis, chaque carte.
    func blobs(outside known: [CGRect]) -> [CGRect] {
        var out: [CGRect] = []
        for r in ink where !known.contains(where: { $0.insetBy(dx: -3, dy: -3).contains(CGPoint(x: r.midX, y: r.midY)) }) {
            var u = r, i = 0
            while i < out.count {
                if out[i].insetBy(dx: -8, dy: -8).intersects(u) { u = u.union(out[i]); out.remove(at: i); i = 0 } else { i += 1 }
            }
            out.append(u)
        }
        return out.map { $0.insetBy(dx: -1, dy: -1).integral }
    }

    /// La plus petite branche qui dessine tout ce que montre `r`, et sa place : le reste de la
    /// fenêtre n'est pas à parcourir. Une branche fondue ou découpée se prend entière, par son parent.
    func branch(of root: CALayer, showing r: CGRect) -> (layer: CALayer, at: CGPoint) {
        func plain(_ l: CALayer) -> Bool { l.opacity == 1 && l.mask == nil && !l.masksToBounds && l.cornerRadius == 0 && CATransform3DIsIdentity(l.transform) && l.filters?.isEmpty != false }
        var l = root, at = CGPoint.zero
        while l.contents == nil, (l.backgroundColor?.alpha ?? 0) == 0, !(l is CAShapeLayer) {
            let on = (l.sublayers ?? []).filter { !$0.isHidden && marks[ObjectIdentifier($0)]?.area.intersects(r) == true }
            guard on.count == 1, plain(on[0]), let m = marks[ObjectIdentifier(on[0])] else { break }
            l = on[0]
            at = CGPoint(x: m.place.minX - m.origin.x, y: m.place.minY - m.origin.y)
        }
        return (l, at)
    }

    private static var kinds: [ObjectIdentifier: Bool] = [:]
    private static func draws(_ l: CALayer) -> Bool {
        let kind = type(of: l), id = ObjectIdentifier(kind)
        if let known = kinds[id] { return known }
        let yes = "\(kind)".contains("DrawingLayer")
        kinds[id] = yes
        return yes
    }

    /// L'empreinte de ce qu'une couche dessine, à un pixel par point, et le relevé où elle a changé. Un demi-milliseconde par
    /// texte : SwiftUI le redessine en entier. D'où les relevés espacés.
    private var prints: [ObjectIdentifier: (sum: UInt64, moved: Int)] = [:]
    private var turn = 0
    private static let pad = CGContext(data: nil, width: 640, height: 128, bitsPerComponent: 8, bytesPerRow: 2560, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                       bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
    private static func print(_ l: CALayer) -> UInt64 {
        let size = l.bounds.size
        guard let pad, let data = pad.data, size.width >= 1, size.height >= 1 else { return 0 }
        // Plus grand que la feuille : en plus petit, tout entier.
        let k = min(1, 640 / size.width, 128 / size.height), w = min(640, Int((size.width * k).rounded(.up))), h = min(128, Int((size.height * k).rounded(.up)))
        for y in 128 - h ..< 128 { memset(data + y * 2560, 0, (w + 1) / 2 * 8) }
        pad.saveGState()
        pad.scaleBy(x: k, y: k)
        pad.translateBy(x: -l.bounds.minX, y: -l.bounds.minY)
        l.render(in: pad)
        pad.restoreGState()
        var sum: UInt64 = 14_695_981_039_346_656_037
        for y in 128 - h ..< 128 {
            let row = (data + y * 2560).assumingMemoryBound(to: UInt64.self)
            for x in 0 ..< (w + 1) / 2 { sum = (sum ^ row[x]) &* 1_099_511_628_211; sum ^= sum >> 29 }
        }
        return sum
    }

    mutating func forget() { (marks, ink, prints) = ([:], [], [:]) }
}

@MainActor
final class SurfacePainter {
    /// Une surface à peindre : sa place dans la vue, montrée ou non, et la commande d'où elle naît.
    struct Wanted {
        let id: String; let frame: CGRect; let shown: Bool
        var command: CGRect?
        /// Une autre vue que celle de la session (le bouton flottant) ; `frame` est alors sa place entière.
        var view: NSView?
        /// Sur l'écran principal de la session, où que soit la barre.
        var home = false
        /// Un fondu de cette durée, en ms, à la place du front ; zéro : d'un coup.
        var fades: Double?
    }

    private final class Surface {
        let canvas = OverlayCanvas()
        var piece: OverlayPiece?
        var front: MotionFront?
        var shown = false
        /// Une page : des textes, pas une surface d'encre.
        var plain = false
        /// La feuille en cours, celle d'avant et ce qu'il reste à peindre (pixels, origine en haut).
        var sheet: OverlaySheet?
        var last: OverlaySheet?
        /// La zone de la vue, en pixels, et sa place dans l'image, en points.
        var at = CGRect.zero, place = CGPoint.zero, scale: CGFloat = 1
        var todo: [CGRect] = []
        var home = false
    }

    /// Le secours, sans ligne dans les réglages : `defaults write <app> surfacesPeintes -bool NO` rend
    /// l'ancien affichage et l'ancien ordre, `YES` trace sur tous les écrans ; absent, l'écran décide.
    /// Au lancement (`-surfacesPeintes YES`), la valeur arrive en texte : `bool(forKey:)` la comprend.
    static var asked: Bool? { UserDefaults.standard.object(forKey: "surfacesPeintes") == nil ? nil : UserDefaults.standard.bool(forKey: "surfacesPeintes") }
    /// Une session peut avoir à tracer : son peintre est posé. Lu à son départ.
    static var possible: Bool { asked != false && SessionEngine.overlaysWork }
    /// D'office sur un écran à cadence variable seulement.
    static func traces(variable: Bool) -> Bool { possible && (asked ?? variable) }
    /// Pour le journal, au départ d'une session.
    static func says(_ on: Bool) -> String { on ? "surfaces tracées dans l'image" : asked == true ? "surfaces au-dessus de l'image (tracé demandé, pas disponible)" : "surfaces au-dessus de l'image" }
    /// Le temps de fil principal d'une tranche, en ms : au-delà, la suite attend le tour de boucle d'après.
    static let slice = 1.2
    /// Une bande : tant de pixels en tout, large ou haute selon la zone.
    private static let band: CGFloat = 12_000
    /// À l'ouverture, la personne attend : des tranches plus longues, et moins nombreuses.
    private static let firstSlice = 4.0, firstBand: CGFloat = 60_000
    /// Une page peut couvrir tout l'écran, et chaque bande redessine son image de fond : peu de bandes, donc.
    private static let pageBand: CGFloat = 600_000

    private weak var host: NSView?
    private var surfaces: [String: Surface] = [:]
    private var order: [String] = []
    /// Un relevé par vue, et les avis trouvés dans celle de la session.
    private var scans: [ObjectIdentifier: LayerScan] = [:]
    private var others: [(id: String, frame: CGRect)] = []
    private var named = 0
    private var clock: Timer?
    private var until = 0.0
    private var resumed = false
    /// Relevés de suite sans rien de neuf, depuis la dernière demande.
    private var same = 0
    /// Les dessins animés se repeignent deux fois par demande, et une dernière avant de s'arrêter.
    private var live = 0
    /// Une demande vient d'arriver : tous les textes sont relus.
    private var every = false
    private var closing = false
    /// Le dernier changement vu. Un Mac chargé espace les images d'un fondu : deux relevés pareils ne
    /// prouvent pas qu'il est fini, un quart de seconde de calme oui.
    private var stirred = 0.0
    private static let calm = 0.25
    /// Un dernier regard, une demi-seconde après l'arrêt, s'il n'a pas déjà eu lieu.
    private var lastLook = 0
    private var looked = false
    private var events: Any?
    /// La page lue à côté du bloc, ou plein cadre (connexion, échec, fin, image coupée) ; zéro : aucune.
    /// Dite par la vue elle-même quand elle la dessine. D'une page à l'autre, un fondu.
    var page: () -> Int = { 0 }
    /// Cette page change toute seule (étapes, compte à rebours) : on la regarde sans cesse.
    var lasting: () -> Bool = { false }
    private static let pageFade = 180.0
    /// La page du dernier relevé, et la place qu'elle a prise : elle grandit, sans rétrécir.
    private var leaf = (id: 0, frame: CGRect.null, room: CGSize.zero, turn: 0)
    /// Ce qui est demandé en ce moment, et où va le résultat.
    var wanted: () -> [Wanted] = { [] }
    /// `home` : ce qui va sur l'écran principal de la session ; `here` : là où est la barre.
    var push: (_ here: [OverlayPiece], _ home: [OverlayPiece]) -> Void = { _, _ in }
    /// Pixels par point de l'image, relus à chaque peinture.
    var scale: () -> CGFloat = { 1 }
    var beam: (core: SIMD3<Float>, glow: SIMD3<Float>) = (.one, .one)
    /// L'image de la vue de session montre ses surfaces. Faux (cet écran est bloqué) : seules celles
    /// de l'écran principal restent tracées.
    var here = true {
        didSet {
            guard here != oldValue else { return }
            others = []
            if let host { scans[ObjectIdentifier(host)] = nil }
            let gone = surfaces.filter { !$0.value.home }.map(\.key)
            guard !here, !gone.isEmpty else { return }
            gone.forEach { surfaces[$0] = nil }
            order.removeAll { gone.contains($0) }
            give()
        }
    }
    /// Le temps de fil principal de chaque tour, en ms, s'il est mesuré (essais).
    var measure: ((Double) -> Void)?

    #if DEBUG
    var trialPieces: [OverlayPiece] { surfaces.values.compactMap { $0.shown ? $0.piece : nil } }
    #endif
    /// Une surface est encore sur l'image.
    var showing: Bool { !surfaces.isEmpty }

    /// Plus rien à peindre.
    var idle: Bool { surfaces.values.allSatisfy { $0.todo.isEmpty } }

    init(_ host: NSView, tint: KN.Tint) {
        self.host = host
        let palette = KNPalette(dark: true, tint: tint)
        func rgb(_ c: Color) -> SIMD3<Float> {
            let n = NSColor(c).usingColorSpace(.sRGB) ?? .white
            return SIMD3(Float(n.redComponent), Float(n.greenComponent), Float(n.blueComponent))
        }
        beam = (rgb(palette.beam), rgb(palette.sheath))
    }

    /// Quelque chose a pu changer : on regarde jusqu'à deux relevés de suite sans différence.
    func poke() {
        until = CACurrentMediaTime() + 0.35
        same = 0
        live = 2
        every = true
        closing = false
        lastLook += 1
        looked = false
        start()
    }

    /// Tout de suite, avant que la fenêtre paraisse : la première page est là avec le bloc.
    func rush() {
        poke()
        for _ in 0 ..< 60 {
            host?.layoutSubtreeIfNeeded()
            tick()
            if showing, idle { break }
        }
    }

    private func start() {
        guard clock == nil else { return }
        let t = Timer(timeInterval: 1.0 / 60, repeats: true) { [weak self] _ in MainActor.assumeIsolated { _ = self?.tick() } }
        RunLoop.main.add(t, forMode: .common)
        clock = t
        if events == nil {
            // Survol, glissière, défilement : SwiftUI change seul, sans le dire à la session.
            events = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown, .leftMouseDragged, .leftMouseUp, .scrollWheel, .keyDown, .keyUp, .flagsChanged]) { [weak self] e in
                MainActor.assumeIsolated { if let self, self.concerns(e) { self.poke() } }
                return e
            }
        }
    }

    private func lookAgain() {
        let mine = lastLook
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
            guard let self, self.lastLook == mine, self.clock == nil, self.showing else { return }
            self.looked = true
            // Rien de neuf : deux relevés et c'est fini, sans se redemander. Sinon, on suit jusqu'au calme.
            self.same = 1
            self.closing = true
            self.start()
        }
    }

    /// Un mouvement loin de toute surface n'y change rien : la souris passe son temps sur la vidéo.
    private func concerns(_ e: NSEvent) -> Bool {
        guard !surfaces.isEmpty, let host else { return false }
        guard e.type == .mouseMoved || e.type == .leftMouseDragged, e.window === host.window else { return true }
        let p = host.convert(e.locationInWindow, from: nil), at = CGPoint(x: p.x, y: host.isFlipped ? p.y : host.bounds.height - p.y)
        let on = e.type == .leftMouseDragged || surfaces.values.contains { $0.piece?.frame.insetBy(dx: -8, dy: -8).contains(at) == true }
        // Un dernier regard en sortant : ce qui était survolé ne l'est plus.
        defer { over = on }
        return on || over
    }
    private var over = false

    /// Plus rien sur l'image, tout de suite.
    func clear() {
        clock?.invalidate()
        clock = nil
        if let events { NSEvent.removeMonitor(events) }
        events = nil
        scans = [:]
        others = []
        leaf = (0, .null, .zero, leaf.turn)
        guard !surfaces.isEmpty else { return }
        surfaces = [:]
        order = []
        push([], [])
    }

    /// Un tour : ce qui a changé, une tranche de peinture, puis ce qui s'ouvre ou se ferme. Vrai si l'image a changé.
    @discardableResult func tick(at now: Double = CACurrentMediaTime()) -> Bool {
        guard let host else { clear(); return false }
        let began = Self.busy()
        defer { measure?((Self.busy() - began) * 1000) }
        (host.superview as? PaintVeil)?.settle()
        let all = every || closing
        every = false
        if lasting() { (until, same, live, closing, stirred) = (now + 0.35, 0, max(live, 1), false, CACurrentMediaTime()) }
        let k = scale()
        var list = wanted().filter { here || $0.home }, changed = false, busy = false, moved = false, fresh = false
        let animated = live > 0 && !resumed
        if animated { live -= 1 }
        var zones: [ObjectIdentifier: [CGRect]] = [:]
        func look(_ v: NSView) {
            guard let root = v.layer, zones[ObjectIdentifier(v)] == nil else { return }
            let (new, moving) = scans[ObjectIdentifier(v), default: LayerScan()].changes(of: root, all: all)
            if !new.isEmpty { fresh = true }
            // Une file d'images change sans le dire. La repeindre ne compte pas pour un changement : sinon on n'arrêterait pas.
            zones[ObjectIdentifier(v)] = new + (animated ? moving : [])
        }
        if here { look(host) }
        for w in list { if let v = w.view, w.shown { look(v) } }
        // Celles qui se referment encore ne sont pas des avis.
        let known = list.filter { $0.view == nil && ($0.shown || surfaces[$0.id] != nil) }.map(\.frame)
        if here {
            let found = scans[ObjectIdentifier(host)]?.blobs(outside: known) ?? [], now = page()
            list += sheets(now, found, in: host.bounds.size)
            list += notices(now == 0 ? found : [])
        }
        for w in list {
            let s = surfaces[w.id], view = w.view ?? host
            if w.shown, w.frame.width > 1, w.frame.height > 1, let scan = scans[ObjectIdentifier(view)], let root = view.layer {
                let surface = s ?? { let n = Surface(); surfaces[w.id] = n; order.append(w.id); return n }()
                surface.home = w.home
                surface.plain = w.fades != nil
                let slid = prepare(surface, w, k, zones[ObjectIdentifier(view)] ?? [])
                if paint(surface, scan, root, since: began) || slid {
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
            give()
            if moved || fresh { until = max(until, now + 0.1) }
        }
        if busy { resume() }
        // Une surface qui part ne se repeint plus : seule la fin de son geste reste à attendre.
        let leaving = surfaces.values.contains { !$0.shown }
        same = moved || busy || fresh ? 0 : same + 1
        if same == 0 { (stirred, closing, looked) = (CACurrentMediaTime(), false, false) }
        let calm = same >= 2 && CACurrentMediaTime() - stirred > Self.calm
        if !leaving, calm, !busy, !closing, !surfaces.isEmpty {
            // Un dernier regard aux dessins animés : leur image a pu arriver après coup.
            closing = true
            live = 1
            same = 1
        } else if !leaving, !busy, closing || surfaces.isEmpty && (calm || now > until) {
            clock?.invalidate()
            clock = nil
            if surfaces.isEmpty { clear() } else if !looked { lookAgain() }
        }
        return changed
    }

    /// La page : tout ce qui se voit, d'un seul tenant. Le nom de l'app, dans la barre de titre, est à part : réuni
    /// au texte, il ferait une feuille de toute la largeur.
    private func sheets(_ page: Int, _ found: [CGRect], in room: CGSize) -> [Wanted] {
        let first = leaf.id == 0 && surfaces.isEmpty
        if page != leaf.id { leaf = (page, .null, room, leaf.turn + 1) } else if room != leaf.room { leaf = (page, .null, room, leaf.turn) }
        var out: [Wanted] = []
        if page != 0 {
            let whole = CGRect(origin: .zero, size: room), title = found.filter { $0.maxY <= 44 && $0.width < room.width / 2 }
            let text = found.filter { f in !title.contains(f) }.reduce(CGRect.null) { $0.union($1) }
            if !text.isNull { leaf.frame = leaf.frame.union(text).intersection(whole) }
            // La première paraît avec le bloc, comme l'accueil qu'elle continue.
            let ms = first ? 0 : Self.pageFade
            if let t = title.first { out.append(Wanted(id: "titre", frame: title.dropFirst().reduce(t) { $0.union($1) }, shown: true, fades: ms)) }
            if !leaf.frame.isNull { out.append(Wanted(id: "page \(leaf.turn)", frame: leaf.frame, shown: true, fades: ms)) }
        }
        for id in order where (id == "titre" || id.hasPrefix("page ")) && !out.contains(where: { $0.id == id }) { out.append(Wanted(id: id, frame: .zero, shown: false, fades: Self.pageFade)) }
        return out
    }

    /// Les avis et les cartes de ce relevé, reconnus d'une fois à l'autre par leur place.
    private func notices(_ found: [CGRect]) -> [Wanted] {
        var next: [(id: String, frame: CGRect)] = [], left = others, out: [Wanted] = []
        for f in found {
            func share(_ o: CGRect) -> CGFloat { let i = o.intersection(f); return i.isNull ? 0 : i.width * i.height / max(1, min(o.width * o.height, f.width * f.height)) }
            if let i = left.indices.max(by: { share(left[$0].frame) < share(left[$1].frame) }), share(left[i].frame) > 0.3 {
                next.append((left.remove(at: i).id, f))
            } else {
                named += 1
                next.append(("avis \(named)", f))
            }
            out.append(Wanted(id: next.last!.id, frame: f, shown: true))
        }
        for o in left { out.append(Wanted(id: o.id, frame: o.frame, shown: false)) }
        others = next
        return out
    }

    private func give() {
        func pieces(_ home: Bool) -> [OverlayPiece] {
            order.compactMap { id in surfaces[id].flatMap { $0.home == home && ($0.shown || $0.piece?.gesture != nil) ? $0.piece : nil } }
        }
        push(pieces(false), pieces(true))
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
        if w.fades == 0 { s.piece = piece; return }
        guard w.fades == nil, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else {
            let ms = w.fades ?? (opening ? KN.Motion.reducedOpen : KN.Motion.reducedClose)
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
            self.give()
        }
    }

    /// Ce qu'il faut repeindre de cette surface, ajouté à ce qui l'attend déjà. Vrai si elle n'a fait que glisser.
    private func prepare(_ s: Surface, _ w: Wanted, _ k: CGFloat, _ zones: [CGRect]) -> Bool {
        // Au pixel près, comme la passe la posera.
        let x = (w.frame.minX * k).rounded(), y = (w.frame.minY * k).rounded()
        let size = CGSize(width: (w.frame.maxX * k).rounded() - x, height: (w.frame.maxY * k).rounded() - y)
        let at = CGRect(origin: w.view == nil ? CGPoint(x: x, y: y) : .zero, size: size), place = CGPoint(x: x / k, y: y / k), whole = CGRect(origin: .zero, size: size)
        var slid = false
        if size != s.at.size || k != s.scale || s.piece == nil && s.sheet == nil {
            // Une autre taille : tout est à refaire, sur une feuille neuve.
            s.sheet = nil
            s.last = nil
            s.todo = [whole]
        } else if at.origin != s.at.origin {
            // Déplacée dans sa vue : le même dessin, ailleurs.
            s.todo = [whole]
        } else {
            for z in zones {
                let r = CGRect(x: z.minX * k - at.minX, y: z.minY * k - at.minY, width: z.width * k, height: z.height * k).insetBy(dx: -1, dy: -1).integral.intersection(whole)
                if r.width > 0, r.height > 0 { add(r, to: s) }
            }
            if place != s.place, s.piece != nil {
                s.piece?.frame.origin = place
                slid = s.shown
            }
        }
        (s.at, s.place, s.scale) = (at, place, k)
        return slid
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
    private func paint(_ s: Surface, _ scan: LayerScan, _ root: CALayer, since began: Double) -> Bool {
        guard !s.todo.isEmpty else { return false }
        let w = Int(s.at.width), h = Int(s.at.height)
        if s.sheet == nil {
            guard let sheet = s.canvas.sheet(w, h) else { s.todo = []; return false }
            // Repart de la peinture à l'écran ; seul le reste est à faire.
            if let old = s.last?.context.data, let new = sheet.context.data { memcpy(new, old, sheet.context.bytesPerRow * h) }
            s.sheet = sheet
        }
        guard let sheet = s.sheet else { return false }
        let c = sheet.context, k = s.scale
        var first = true
        let k0 = 1 / k, from = scan.branch(of: root, showing: CGRect(x: s.at.minX * k0, y: s.at.minY * k0, width: s.at.width * k0, height: s.at.height * k0))
        // Une page : personne ne joue, la peinture peut prendre des tranches plus longues.
        let long = !s.shown || s.plain, slice = long ? Self.firstSlice : Self.slice, band = s.plain ? Self.pageBand : long ? Self.firstBand : Self.band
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
            c.translateBy(x: from.at.x - s.at.minX / k, y: from.at.y - s.at.minY / k)
            from.layer.render(in: c)
            c.restoreGState()
        }
        guard s.todo.isEmpty else { return false }
        s.last = sheet
        s.sheet = nil
        s.piece = OverlayPiece(sheet: sheet, frame: CGRect(origin: s.place, size: CGSize(width: s.at.width / k, height: s.at.height / k)), gesture: s.piece?.gesture,
                               beam: (beam.core, beam.glow, Float(KN.Motion.frontInset), Float(KN.Motion.frontThickness)))
        if s.plain { s.piece?.frosted = false }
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
