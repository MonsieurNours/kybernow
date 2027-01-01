// Les grands schémas des réglages, un par rubrique (922 × 176 sur les
// maquettes). Toujours la même coupe à 45° : à gauche l'ordinateur, à droite
// vous. Ce qui traverse le trait est ce qui passe de l'un à l'autre.

import KyberKit
import SwiftUI

/// De quoi dessiner un schéma, avec les mots des maquettes.
struct RgPen {
    var c: GraphicsContext
    let kn: KNPalette
    let u: CGFloat
    /// Où en sont les pointillés qui avancent.
    var phase: CGFloat = 0

    private func at(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y) }
    private var glass: Color { kn.accent.opacity(0.26) }
    private var hill: Color { kn.accent.opacity(0.52) }

    func rect(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> Path { Path(CGRect(x: x, y: y, width: w, height: h)) }
    func moved(_ x: CGFloat, _ y: CGFloat, _ k: CGFloat = 1) -> RgPen {
        var p = self
        p.c.translateBy(x: x, y: y)
        p.c.scaleBy(x: k, y: k)
        return p
    }
    func fill(_ p: Path, _ color: Color) { c.fill(p, with: .color(color)) }
    func stroke(_ p: Path, _ color: Color, _ w: CGFloat, dash: [CGFloat] = [], phase: CGFloat = 0) { c.stroke(p, with: .color(color), style: StrokeStyle(lineWidth: w, dash: dash, dashPhase: phase)) }
    func path(_ d: String) -> Path { RgSVG.path(d) }

    /// Un écran posé sur son pied, et ce qu'il montre.
    func screen(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, on: Bool = true, foot: Bool = true, _ inside: (RgPen) -> Void = { _ in }) {
        let p = moved(x, y)
        let body = rect(0, 0, w, h)
        p.fill(body, kn.surface)
        p.stroke(body, kn.muted, 1.5)
        p.stroke(rect(2.5, 2.5, w - 5, h - 5), on ? kn.muted : kn.lineStrong, 1.2)
        inside(p)
        if foot {
            let f = p.path("M\(w / 2 - 3) \(h)h6v5h6v2.5h-18v-2.5h6z")
            p.fill(f, kn.surface)
            p.stroke(f, kn.muted, 1.5)
        }
    }
    /// Une image : le fond, la colline, le soleil carré.
    func image(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) {
        fill(rect(x, y, w, h), glass)
        var m = Path()
        m.addLines([at(x, y + h), at(x + w * 0.32, y + h * 0.5), at(x + w * 0.52, y + h * 0.78), at(x + w * 0.7, y + h * 0.56), at(x + w, y + h)])
        m.closeSubpath()
        fill(m, hill)
        fill(rect(x + w * 0.7, y + h * 0.18, h * 0.18, h * 0.18), kn.accent)
    }
    func waves(_ x: CGFloat, _ y: CGFloat, _ d: CGFloat = 1) {
        for i in 0..<3 {
            let n = CGFloat(i)
            var p = Path()
            p.move(to: at(x + d * n * 6, y - 4 - n * 3))
            p.addQuadCurve(to: at(x + d * n * 6, y + 4 + n * 3), control: at(x + d * n * 6 + d * (4 + n * 2), y))
            stroke(p, kn.accent.opacity(1 - Double(i) * 0.26), 1.8)
        }
    }
    func cross(_ x: CGFloat, _ y: CGFloat) { stroke(path("M\(x - 5) \(y - 5)l10 10M\(x + 5) \(y - 5)l-10 10"), kn.bad, 2) }
    func moon(_ x: CGFloat, _ y: CGFloat) { fill(path("M\(x + 7) \(y + 3)a7.5 7.5 0 1 1 -7 -10a6 6 0 0 0 7 10z"), kn.muted) }
    func person(_ x: CGFloat, _ y: CGFloat, on: Bool = true) {
        let head = Path(ellipseIn: CGRect(x: x - 4.6, y: y - 4.6, width: 9.2, height: 9.2)), body = path("M\(x - 8) \(y + 17)v-4a6 6 0 0 1 6 -6h4a6 6 0 0 1 6 6v4z")
        for p in [head, body] { if on { fill(p, kn.textSecond) } else { stroke(p, kn.faint, 1.4) } }
    }
    func key(_ x: CGFloat, _ y: CGFloat) {
        stroke(Path(ellipseIn: CGRect(x: x - 4, y: y - 4, width: 8, height: 8)), kn.accent, 2.2)
        stroke(path("M\(x + 4) \(y)h11v4M\(x + 11) \(y)v3"), kn.accent, 2.2)
    }
    func icon(_ i: KN.Icon, _ x: CGFloat, _ y: CGFloat, _ k: CGFloat, on: Bool = false) { moved(x, y, k).stroke(i.path, on ? kn.accent : kn.muted, 1.6 / k) }

    enum Word { case plain, quiet, strong, measure }
    /// À la télé, un mot discret se lit de plus loin.
    #if os(tvOS)
    private static let quiet: Color? = KN.color(0xA9B7BF)
    #else
    private static let quiet: Color? = nil
    #endif

    func word(_ x: CGFloat, _ y: CGFloat, _ s: String, _ kind: Word = .plain, _ align: TextAlignment = .leading, fit: CGFloat? = nil) {
        guard !s.isEmpty else { return }
        let style = kind == .measure ? KNStyle.custom(12.5, leading: 1, tracking: -0.04, mono: true) : .custom(14, weight: kind == .strong ? 600 : 500, leading: 1)
        let color = switch kind { case .plain: kn.textSecond; case .strong: kn.text; case .quiet: Self.quiet ?? kn.muted; case .measure: kn.muted }
        let line = NSAttributedString(string: s, attributes: [.font: style.font(), .kern: style.tracking, .foregroundColor: PlatformColor(color)])
        var l = CTLineCreateWithAttributedString(line), w = CTLineGetTypographicBounds(l, nil, nil, nil)
        // Un nom trop long pour la scène finit par « … ».
        if let fit, w > fit, let cut = CTLineCreateTruncatedLine(l, fit, .end, CTLineCreateWithAttributedString(NSAttributedString(string: "…", attributes: line.attributes(at: 0, effectiveRange: nil)))) { l = cut; w = CTLineGetTypographicBounds(l, nil, nil, nil) }
        c.withCGContext { g in
            g.saveGState()
            g.setShouldSmoothFonts(false)
            g.setAllowsFontSubpixelPositioning(true)
            g.setShouldSubpixelPositionFonts(true)
            g.setAllowsFontSubpixelQuantization(false)
            g.setShouldSubpixelQuantizeFonts(false)
            g.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
            g.textPosition = at(align == .center ? x - w / 2 : align == .trailing ? x - w : x, y)
            CTLineDraw(l, g)
            g.restoreGState()
        }
    }

    enum Wire { case go, back, thin, off }
    /// Ce qui passe d'un côté à l'autre : des points qui avancent.
    func wire(_ p: Path, _ kind: Wire = .go) {
        switch kind {
        case .go: stroke(p, kn.accent, 2, dash: [3, 9], phase: 12 - phase)
        case .back: stroke(p, kn.accent, 2, dash: [3, 9], phase: phase)
        case .thin: stroke(p, kn.accent.opacity(0.75), 1.4, dash: [3, 9], phase: 12 - phase)
        case .off: stroke(p, kn.faint, 2, dash: [1, 8])
        }
    }
    func wire(_ a: CGFloat, _ b: CGFloat, _ y: CGFloat, _ kind: Wire = .go) { var p = Path(); p.move(to: at(a, y)); p.addLine(to: at(b, y)); wire(p, kind) }

    /// Une horloge et sa part écoulée ; `angle` en degrés.
    func clock(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat, ring: CGFloat, _ angle: Double) {
        stroke(Path(ellipseIn: CGRect(x: x - ring, y: y - ring, width: ring * 2, height: ring * 2)), kn.muted, 1.6)
        var p = Path()
        p.move(to: at(x, y))
        p.addArc(center: at(x, y), radius: r, startAngle: .degrees(-90), endAngle: .degrees(angle - 90), clockwise: false)
        p.closeSubpath()
        fill(p, kn.accent)
    }
    func facets(_ list: [(String, UInt32)]) { for (d, color) in list { let p = path(d); fill(p, KN.color(color)); stroke(p, KN.color(color), KN.Mark.facetStroke) } }
}

#if os(macOS)
private typealias PlatformColor = NSColor
#else
private typealias PlatformColor = UIColor
#endif

/// Les tracés écrits à la main sur les maquettes : absolus ou relatifs, lignes,
/// courbes et arcs. Lus une fois, puis gardés.
enum RgSVG {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var kept: [String: Path] = [:]

    static func path(_ d: String) -> Path {
        lock.withLock {
            if let p = kept[d] { return p }
            let p = read(d)
            if kept.count > 400 { kept.removeAll() }
            kept[d] = p
            return p
        }
    }

    private static func read(_ d: String) -> Path {
        var p = Path(), now = CGPoint.zero, start = CGPoint.zero
        let s = Array(d.unicodeScalars)
        var i = 0, command: Unicode.Scalar = "M"
        func skip() { while i < s.count, s[i] == " " || s[i] == "," { i += 1 } }
        func number() -> CGFloat? {
            skip()
            let from = i
            if i < s.count, s[i] == "-" || s[i] == "+" { i += 1 }
            var dot = false
            while i < s.count, ("0"..."9").contains(s[i]) || s[i] == "." && !dot { if s[i] == "." { dot = true }; i += 1 }
            var t = String.UnicodeScalarView()
            t.append(contentsOf: s[from..<i])
            if let v = Double(String(t)) { return CGFloat(v) }
            i = from
            return nil
        }
        while true {
            skip()
            guard i < s.count else { return p }
            if s[i].properties.isAlphabetic { command = s[i]; i += 1 }
            let small = command.properties.isLowercase, o = small ? now : .zero
            func point() -> CGPoint? { guard let x = number(), let y = number() else { return nil }; return CGPoint(x: o.x + x, y: o.y + y) }
            switch String(command).uppercased() {
            case "M": guard let q = point() else { return p }; p.move(to: q); (now, start) = (q, q); command = small ? "l" : "L"
            case "L": guard let q = point() else { return p }; p.addLine(to: q); now = q
            case "H": guard let x = number() else { return p }; now.x = o.x + x; p.addLine(to: now)
            case "V": guard let y = number() else { return p }; now.y = o.y + y; p.addLine(to: now)
            case "Q": guard let a = point(), let q = point() else { return p }; p.addQuadCurve(to: q, control: a); now = q
            case "C": guard let a = point(), let b = point(), let q = point() else { return p }; p.addCurve(to: q, control1: a, control2: b); now = q
            case "A":
                guard let r = number(), number() != nil, number() != nil, let large = number(), let sweep = number(), let q = point() else { return p }
                arc(&p, now, q, r, large != 0, sweep != 0)
                now = q
            default: p.closeSubpath(); now = start
            }
        }
    }

    private static func arc(_ p: inout Path, _ a: CGPoint, _ b: CGPoint, _ r: CGFloat, _ large: Bool, _ sweep: Bool) {
        let dx = b.x - a.x, dy = b.y - a.y, d = (dx * dx + dy * dy).squareRoot()
        guard d > 0, r > 0 else { return }
        let k = max(r, d / 2), h = max(0, k * k - d * d / 4).squareRoot(), side: CGFloat = large == sweep ? -1 : 1
        let c = CGPoint(x: (a.x + b.x) / 2 - side * h * dy / d, y: (a.y + b.y) / 2 + side * h * dx / d)
        p.addArc(center: c, radius: k, startAngle: .radians(atan2(a.y - c.y, a.x - c.x)), endAngle: .radians(atan2(b.y - c.y, b.x - c.x)), clockwise: !sweep)
    }
}

/// Le cadre d'un schéma : la plaque claire, la plaque de cristal, la coupe.
struct RgScene: View {
    let left: String
    let right: String
    /// L'appareil est nommé en haut (la liste occupe le bas).
    var rightOnTop = false
    var moves = true
    let draw: (RgPen) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knFrozen) private var frozen
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.rgStill) private var still

    var body: some View {
        let frame = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
        TimelineView(.animation(minimumInterval: 1 / 30, paused: !moves || reduce || still)) { time in
            Canvas { g, size in
                let k = u, w = size.width / k, x0 = (w - 922) / 2
                var c = g
                c.scaleBy(x: k, y: k)
                // Les deux plaques.
                var a = Path(); a.addLines([.zero, CGPoint(x: x0 + 553, y: 0), CGPoint(x: x0 + 377, y: 176), CGPoint(x: 0, y: 176)]); a.closeSubpath()
                var b = Path(); b.addLines([CGPoint(x: x0 + 553, y: 0), CGPoint(x: w, y: 0), CGPoint(x: w, y: 176), CGPoint(x: x0 + 377, y: 176)]); b.closeSubpath()
                let (s, e) = Self.ends(w, 176, 135), (s2, e2) = Self.ends(w, 176, 315)
                c.fill(a, with: .linearGradient(Gradient(stops: [.init(color: kn.plaster.opacity(0.13), location: 0), .init(color: kn.plaster.opacity(0), location: 0.62)]), startPoint: s, endPoint: e))
                c.fill(b, with: .linearGradient(Gradient(stops: [.init(color: kn.fill.opacity(0.26), location: 0), .init(color: kn.fill.opacity(0.05), location: 0.7)]), startPoint: s2, endPoint: e2))
                var cut = Path(); cut.move(to: CGPoint(x: x0 + 553, y: 0)); cut.addLine(to: CGPoint(x: x0 + 377, y: 176))
                var lit = c
                if kn.dark { lit.addFilter(.shadow(color: kn.sheath, radius: 5)) }
                lit.stroke(cut, with: .color(kn.beam), lineWidth: 2)
                c.translateBy(x: x0, y: 0)
                draw(RgPen(c: c, kn: kn, u: k, phase: reduce || still ? 0 : CGFloat(time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.4) / 1.4 * 12)))
            }
        }
        .frame(height: 176 * u)
        .overlay(alignment: .topLeading) { KNText(left, .custom(14, weight: 600), color: kn.textSecond, maxLines: 1).padding(.leading, 16 * u).padding(.top, 12 * u) }
        .overlay(alignment: rightOnTop ? .topTrailing : .bottomTrailing) { KNText(right, .custom(14, weight: 600), color: kn.textSecond, maxLines: 1).padding(.trailing, 16 * u).padding(rightOnTop ? .top : .bottom, (rightOnTop ? 12 : 11) * u) }
        .background { frame.fill(kn.surface) }
        .clipShape(frame)
        .overlay { frame.strokeBorder(kn.line, lineWidth: 1) }
        .padding(.bottom, 12 * u)
        .accessibilityHidden(true)
        .knPiece(settles: true)
    }

    /// Les bouts d'un dégradé CSS à cet angle.
    static func ends(_ w: CGFloat, _ h: CGFloat, _ degrees: CGFloat) -> (CGPoint, CGPoint) {
        let a = degrees * .pi / 180, l = abs(w * sin(a)) + abs(h * cos(a)), dx = sin(a) * l / 2, dy = -cos(a) * l / 2
        return (CGPoint(x: w / 2 - dx, y: h / 2 - dy), CGPoint(x: w / 2 + dx, y: h / 2 + dy))
    }
}

extension EnvironmentValues {
    /// Rien ne bouge tout seul (vitrine).
    @Entry var rgStill = false
}

// MARK: - Une rubrique, son schéma

extension ComputerDesk {
    static let deg = [30.0, 60, 120, 359.9]

    @ViewBuilder func scene(_ s: RgSection) -> some View {
        switch s {
        case .son: soundScene
        case .commandes: controlsScene
        case .connexion: chainScene
        case .ecrans: displaysScene
        case .veille: wakeScene
        case .apps: appsScene
        case .invites: guestsScene
        case .pret: lendScene
        case .videos: videosScene
        case .maj: updateScene
        default: EmptyView()
        }
    }

    private var soundScene: some View {
        let i = AudioChoice.allCases.firstIndex(of: settings.audio) ?? 0, far = i == 4, mic = settings.microphone, hd = settings.camera1080
        return RgScene(left: name, right: here) { p in
            p.screen(84, 40, 104, 66) { $0.image(2.5, 2.5, 99, 61) }
            if far { p.waves(204, 72) } else { p.cross(210, 72) }
            p.word(136, 142, rg(far ? "scene.son" : "scene.muet"), .quiet, .center)
            p.screen(776, 34, 104, 66) { $0.image(2.5, 2.5, 99, 61) }
            let spots: [(CGFloat, CGFloat)] = [(772, 22), (884, 22), (828, 10), (764, 60), (892, 60), (828, 128), (778, 118), (878, 118)]
            for (x, y) in spots.prefix([2, 2, 6, 8, 0][i]) { p.fill(p.rect(x - 4, y - 4, 8, 8), p.kn.accent) }
            if !far {
                p.wire(236, 744, 50)
                p.word(566, 42, rg("scene.son") + " " + rg("value.voies.\(i)"))
            }
            p.wire(744, 236, 92, mic ? .back : .off)
            p.word(566, 84, rg(mic ? "scene.micro" : "scene.micOff"), mic ? .plain : .quiet)
            p.wire(744, 236, 134, .off)
            p.word(566, 126, rg("scene.camera") + " " + rg("value.camera.\(hd ? 1 : 0)") + ", " + rg("scene.camEt"), .quiet)
        }
    }

    private var controlsScene: some View {
        let kinds: [(String, KN.Icon, Int)] = [
            ("souris", .curseur, MouseChoice.allCases.firstIndex(of: settings.mouse) ?? 0), ("stylet", .stylet, settings.pen == .pressure ? 0 : 1),
            ("immersif", .clavier, ImmersiveChoice.allCases.firstIndex(of: settings.immersive) ?? 0), ("manette", .pad, padIndex)]
        return RgScene(left: name, right: here, rightOnTop: true) { p in
            for (i, k) in kinds.enumerated() {
                let y = CGFloat(44 + i * 32)
                p.icon(k.1, 862, y - 13, 1.08, on: true)
                p.word(850, y + 5, rg("scene.vous.\(k.0)"), .plain, .trailing)
                p.wire(728, 304, y, .back)
                p.word(286, y + 5, rg("scene.recus.\(k.0).\(k.2)"), .strong, .trailing)
            }
        }
    }

    private var chainScene: some View {
        let d = last?.chain ?? []
        return RgScene(left: name, right: here, moves: false) { p in
            var a: CGFloat = 247
            let k = min(50, 445 / max(1, d.reduce(0, +)))
            for (i, m) in d.enumerated() {
                let w = m * k, y = CGFloat(20 + i * 27), text = LinkFormat.decimal(m) + " ms"
                p.fill(p.rect(a, y - 6, w, 12), i == 3 ? p.kn.beam : i > 3 ? p.kn.accent : p.kn.dark ? p.kn.plaster : p.kn.faint)
                if i < 3 {
                    p.word(a - 12, y + 5, rg("scene.etapes.\(i)"), .strong, .trailing)
                    p.word(a + w + 10, y + 5, text, .measure)
                } else {
                    p.word(a + w + 12, y + 5, rg("scene.etapes.\(i)"), .strong)
                    p.word(a + w + 104, y + 5, text, .measure)
                }
                a += w
            }
        }
    }

    private var displaysScene: some View {
        let bare = json.text("screen.trigger") == "off", quiet = json.text("sound.trigger") == "off"
        return RgScene(left: name, right: here) { p in
            for x: CGFloat in [56, 150] { p.screen(x, 46, 84, 54, on: bare) { if bare { $0.image(2.5, 2.5, 79, 49) } } }
            if !bare {
                p.fill(p.rect(262, 40, 104, 66), p.kn.surface); p.stroke(p.rect(262, 40, 104, 66), p.kn.muted, 1.5)
                p.image(264.5, 42.5, 99, 61)
                p.word(314, 132, rg("scene.cree"), .strong, .center)
                p.word(145, 132, rg("scene.eteints"), .quiet, .center)
            }
            let a: CGFloat = bare ? 248 : 382
            p.wire(a, 742, 64)
            p.screen(776, 34, 104, 66) { $0.image(2.5, 2.5, 99, 61) }
            if quiet { p.waves(242, 72) } else {
                p.wire(a, 742, 96, .thin)
                p.word(566, 88, rg("scene.son"))
                p.waves(890, 68)
            }
        }
    }

    private var wakeScene: some View {
        let asleep = !alive || waking?.state == .ligne, state = waking?.state ?? .repos, awake = json.bool("awake.session") ?? true
        let helper = waking?.by ?? wakers.last?.name
        return RgScene(left: name, right: here) { p in
            if asleep {
                p.screen(70, 44, 112, 72, on: state == .ligne) { if state == .ligne { $0.image(2.5, 2.5, 107, 67) } }
                if state != .ligne { p.moon(126, 82) }
                p.word(126, 148, state == .ligne ? rg("wake.ligne", ["c": name]) : rg("scene.veille"), state == .ligne ? .strong : .quiet, .center)
                if let helper {
                    p.screen(413, 48, 104, 64) { $0.fill($0.rect(34, 24, 36, 16), p.kn.accent) }
                    p.word(465, 148, helper, .strong, .center)
                    let going = state == .envoi || state == .attente
                    p.wire(396, 204, 80, going ? .go : state == .ligne ? .thin : .off)
                    if state == .rien { p.cross(300, 80) }
                    p.wire(746, 534, 80, going || state == .ligne ? .thin : .off)
                }
                p.screen(764, 44, 112, 72) { $0.image(2.5, 2.5, 107, 67) }
            } else {
                p.screen(120, 40, 124, 78, on: awake) { if awake { $0.image(2.5, 2.5, 119, 73) } }
                if !awake { p.moon(182, 80); p.word(182, 150, rg("scene.veille"), .quiet, .center) }
                p.wire(700, 268, 78, .back)
                p.word(566, 68, rg("scene.reveil"))
                p.screen(776, 42, 104, 66) { $0.fill($0.rect(36, 26, 32, 14), p.kn.accent) }
            }
        }
    }

    private var appsScene: some View {
        let a = launchIndex, title = launchName, icon = deviceIcon, who = deviceName
        return RgScene(left: name, right: "") { p in
            p.screen(136, 20, 176, 112) { s in
                let line = s.kn.faint
                switch a {
                case 0:
                    for i in 0..<3 { s.stroke(s.rect(10, CGFloat(11 + i * 20), 12, 12), line, 1.2) }
                    s.fill(s.rect(4, 101, 168, 6), s.kn.muted)
                case 1:
                    s.fill(s.rect(2.5, 2.5, 171, 107), s.kn.accent.opacity(0.26))
                    for i in 0..<4 { s.fill(s.rect(CGFloat(14 + i * 39), 34, 31, 46), i == 0 ? s.kn.accent : s.kn.muted) }
                case 2:
                    s.fill(s.rect(2.5, 2.5, 171, 107), s.kn.accent.opacity(0.26))
                    s.fill(s.rect(10, 12, 36, 88), s.kn.muted)
                    for i in 0..<8 { let r = s.rect(CGFloat(56 + i % 4 * 28), CGFloat(14 + (i > 3 ? 44 : 0)), 21, 34); if i == 0 { s.fill(r, s.kn.accent) } else { s.stroke(r, line, 1.2) } }
                default:
                    s.stroke(s.rect(58, 26, 60, 56), s.kn.accent, 1.5, dash: [4, 3])
                    s.stroke(s.path("M88 40v28M74 54h28"), s.kn.faint, 1.6)
                }
            }
            p.word(224, 158, a == 0 ? rg("scene.rien") : title, .strong, .center)
            p.wire(720, 330, 76, .back)
            p.icon(icon, 772, 34, 3.4, on: true)
            p.word(812, 146, who, .strong, .center, fit: 200)
        }
    }

    private var guestsScene: some View {
        let on = json.bool("share.enabled") ?? true, list = guests.filter { !$0.pending }
        return RgScene(left: name, right: "") { p in
            p.screen(120, 40, 124, 78) { $0.image(2.5, 2.5, 119, 73) }
            guard on else { return p.cross(510, 78) }
            for (i, g) in list.prefix(3).enumerated() {
                let x = CGFloat(640 + i * 96)
                p.moved(x, 62, 1.7).person(0, 0)
                p.word(x, 122, g.name, .strong, .center)
                p.word(x, 142, rg("guests.roles.\(g.role)"), .quiet, .center)
            }
            if list.isEmpty { p.wire(268, 500, 78, .off); p.word(640, 83, rg("guests.personne"), .quiet) } else { p.wire(268, 596, 78) }
        }
    }

    private var lendScene: some View {
        let on = json.bool("lend.enabled") ?? false, lent = borrower != nil, i = durationIndex
        return RgScene(left: name, right: "") { p in
            p.screen(120, 40, 124, 78, on: on) { if lent { $0.image(2.5, 2.5, 119, 73) } }
            if on, !lent { p.moved(182, 76, 1.7).key(-8, 0) }
            if on { p.wire(268, 600, 78, lent ? .go : .off) } else { p.cross(510, 78) }
            p.moved(646, 58, 1.8).person(0, 0, on: lent)
            p.word(646, 128, borrower?.name ?? "", .strong, .center)
            p.clock(812, 80, 36, ring: 46, Self.deg[i])
            p.word(812, 152, rg("value.duree.\(i)"), .strong, .center)
        }
    }

    private var videosScene: some View {
        let i = keepIndex, n = [3, 6, 9, 14][i], on = json.bool("recordings.allowed") ?? true
        return RgScene(left: name, right: here) { p in
            for k in 0..<14 {
                let r = p.rect(CGFloat(50 + k * 24), CGFloat(54 + k % 3 * 9), 16, CGFloat(64 - k % 3 * 9))
                if k >= 14 - n { p.fill(r, k == 13 ? p.kn.accent : p.kn.muted) } else { p.stroke(r, p.kn.faint, 1.2) }
            }
            p.stroke(p.path("M46 126h340"), p.kn.faint, 1.6)
            p.word(386, 150, today, .quiet, .trailing)
            p.word(50, 150, rg("value.gardervid.\(i)"), .strong)
            p.wire(400, 720, 86, .thin)
            p.screen(752, 34, 128, 82, foot: false) { s in
                s.image(2.5, 2.5, 123, 77)
                if on { s.fill(Path(ellipseIn: CGRect(x: 109.5, y: 8.5, width: 9, height: 9)), s.kn.bad) }
                s.fill(s.path("M52 27v28l24 -14z"), s.kn.text)
            }
        }
    }

    private var updateScene: some View {
        let going = stationTask != nil, station = stationVersion ?? "", mine = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "", link = linkVersion ?? mine, tint = tint
        return RgScene(left: name, right: here) { p in
            let a = p.moved(150, 34, 2)
            a.facets(KN.Mark.topLeftFacets[tint] ?? [])
            a.fill(a.path(KN.Mark.bottomRight), p.kn.plaster)
            p.word(198, 158, "Station " + station, .strong, .center)
            let b = p.moved(720, 34, 2)
            b.fill(b.path(KN.Mark.topLeft), p.kn.plaster)
            b.facets(KN.Mark.bottomRightFacets[tint] ?? [])
            p.word(768, 158, "Link " + link, .strong, .center)
            p.wire(272, 694, 82, going ? .back : .thin)
        }
    }

    var today: String {
        let f = DateFormatter()
        f.locale = Locale(identifier: LanguageChoice.effective)
        (f.dateStyle, f.timeStyle, f.doesRelativeDateFormatting) = (.medium, .none, true)
        let s = f.string(from: .now)
        return (s.prefix(1).uppercased() + s.dropFirst()).replacingOccurrences(of: "'", with: "’")
    }

    // MARK: Ce que les schémas et les pages lisent

    var padIndex: Int { demoPad ?? PadView.choices.firstIndex(of: settings.padView.shown) ?? 0 }
    var durationIndex: Int { json.has("lend.duration") ? [3600: 0, 7200: 1, 14400: 2][json.int("lend.duration") ?? 0] ?? 3 : json.has("lend") ? 3 : 1 }
    var keepIndex: Int { [7: 0, 30: 1, 90: 2, 0: 3][json.int("recordings.keep_days") ?? 30] ?? 1 }

    struct Guest: Identifiable { var id: String, name: String, role: Int, pending: Bool, detail: String }
    var guests: [Guest] {
        share.list("share.guests").map { g in
            let r = g.text("role") ?? "", role = r.contains("kbm") ? 2 : r == "player" ? 1 : 0
            return Guest(id: g.text("id") ?? "", name: g.text("name") ?? "", role: role, pending: g.bool("pending") ?? false, detail: g.text("detail") ?? "")
        }
    }

    /// L'app au début de la session, pour l'appareil choisi dans la page.
    var launchDevice: RgJSON? { devices.list("devices").first { $0.text("id") == chosenDevice } ?? devices.list("devices").first }
    var launchIndex: Int {
        guard let l = launchDevice, l.has("launch.kind") else { return 0 }
        let words = ((l.text("launch.target") ?? "") + " " + (l.text("launch.name") ?? "")).lowercased()
        return words.contains("bigpicture") || words.contains("big picture") ? 1 : words.contains("playnite") ? 2 : 3
    }
    var launchName: String { launchIndex == 3 ? launchDevice?.text("launch.name") ?? "" : rg("apps.liste.\(launchIndex)").replacingOccurrences(of: "…", with: "") }
    var deviceName: String { launchDevice?.text("shown") ?? launchDevice?.text("name") ?? here }
    var deviceIcon: KN.Icon { Self.icon(launchDevice?.text("kind") ?? "") }
    static func icon(_ kind: String) -> KN.Icon {
        let k = kind.lowercased()
        return k.contains("tv") || k.contains("webos") ? .tv : k.contains("tab") || k.contains("ipad") ? .tablet : k.contains("phone") || k.contains("ios") || k.contains("android") ? .phone : .laptop
    }
}
