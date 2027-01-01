// Un stick qui bouge tout seul, à la télé (docs/manettes.md ; maquettes :
// manettes.derive, mesure, muet, tenu, corrige, grandi, sain, usee) : la page
// le montre, le mesure en deux secondes, et pose un cercle où il ne compte
// plus. Ce qui se décide est au cœur (`PadSticks`) ; ici, le dessin et le
// chemin d'une vue à l'autre.

import KyberKit
import SwiftUI

private func g(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.games("stickFix." + key, values) }

/// Où en est la page.
@MainActor @Observable final class TVSticks {
    enum Step { case list, measure, adjust }

    var step = Step.list
    var side = PadSticks.Side.left
    /// Venu par « Régler les sticks » : on passe d'un stick à l'autre.
    var choice = false
    var worn = false
    var held = false
    var grew = false
    /// La manette n'a encore rien dit : on ne sait rien de ses sticks.
    var muted = false
    /// Le stick qui bouge tout seul, à proposer.
    var drifts: PadSticks.Side?
    var zones = [PadSticks.Side.left: 0, .right: 0]
    /// Le stick est poussé, pendant le réglage : on l'essaie, il ne change pas de bouton.
    var pushed = false
    /// À chaque image, lus par le seul cadran : la vraie position, et ce que les jeux reçoivent.
    var raw = PadSticks.Raw(left: .zero, right: .zero)
    var sent = CGPoint.zero
    /// La mesure, de 0 à 1.
    var done = 0.0
    var zone: Int { zones[side] ?? 0 }

    /// Pendant une session, la page ne propose rien d'elle-même.
    @ObservationIgnored var proposes = true
    @ObservationIgnored private var pad: UInt32?
    @ObservationIgnored private var heard = false
    /// Le stick dit au cœur comme étant en réglage.
    @ObservationIgnored private var adjusting: PadSticks.Side?
    /// Mesure demandée avant sa première position : elle partira avec elle.
    @ObservationIgnored private var waiting = false
    /// L'app n'est plus devant : plus rien n'arrive, et la dernière position ne prouve plus rien.
    @ObservationIgnored private var away = false
    @ObservationIgnored private var stale: PadSticks.Raw?

    /// La page s'ouvre, ou montre une autre manette.
    func open(_ id: UInt32?) {
        guard id != pad else { return }
        pad = id
        forget()
        set(\.step, .list)
        if let id { PadSticks.openPage(id); zones = [.left: PadSticks.zone(id, .left), .right: PadSticks.zone(id, .right)] } else { PadSticks.closePage() }
    }
    func close() {
        guard pad != nil else { return }
        pad = nil
        PadSticks.cancel()
        PadSticks.closePage()
    }

    /// Une autre app, l'écran d'accueil, la veille : la mesure s'annule, et la page oublie ce qu'elle avait vu.
    func leaveApp() {
        guard let pad, !away else { return }
        away = true
        stale = raw
        PadSticks.cancel()
        PadSticks.openPage(pad)
        forget()
        waiting = step == .measure
    }
    func backToApp() { away = false }
    private static let rest = PadSticks.Raw(left: .zero, right: .zero)

    private func forget() {
        (heard, adjusting, waiting) = (false, nil, false)
        set(\.drifts, nil)
        set(\.muted, true)
        set(\.pushed, false)
        done = 0
    }

    /// À chaque image, même quand rien ne bouge ; jamais avant que la manette ait donné sa position.
    func tick(_ now: PadSticks.Raw) {
        guard let pad, !away else { return }
        // Au retour dans l'app : la même position, ou un zéro pile que le système suppose, ne prouve aucun mouvement.
        if let stale { guard now != stale, now != Self.rest else { return }; self.stale = nil }
        if !heard { heard = true; set(\.muted, false) }
        if waiting { waiting = false; PadSticks.measure(side) }
        // Le cercle ne grandit que sous les yeux de qui le règle.
        let eyes = step == .adjust && !worn ? side : nil
        if eyes != adjusting { adjusting = eyes; PadSticks.adjust(eyes) }
        let s = PadSticks.tick(now), at = side == .left ? now.left : now.right
        if raw != now { raw = now; sent = PadSticks.corrected(pad, side, at) }
        set(\.drifts, proposes && step == .list ? s.drifts : nil)
        if zones[.left] != s.left || zones[.right] != s.right { zones = [.left: s.left, .right: s.right]; sent = PadSticks.corrected(pad, side, at) }
        set(\.pushed, step == .adjust && hypot(at.x, at.y) > 0.25 && sent != .zero)
        if step == .measure {
            switch s.measure {
            case let .going(part, tenu)?: if done != part { done = part }; if tenu { set(\.held, true) }
            case .done?: (worn, step) = (false, .adjust)
            case .worn?: (worn, step) = (true, .adjust)
            case nil: break
            }
        }
        if s.grew == side { set(\.grew, true) }
    }

    /// Écrire la même valeur redessinerait la page trente fois par seconde.
    private func set<V: Equatable>(_ path: ReferenceWritableKeyPath<TVSticks, V>, _ v: V) { if self[keyPath: path] != v { self[keyPath: path] = v } }

    // MARK: Les boutons

    /// « Corriger ce stick ».
    func fix(_ s: PadSticks.Side) { (side, choice) = (s, false); measure() }
    /// « Refaire la mesure ».
    func measure() {
        (worn, held, grew, done, step) = (false, false, false, 0, .measure)
        if heard { PadSticks.measure(side) } else { waiting = true }
    }
    /// « Régler les sticks » : celui qui est corrigé d'abord.
    func adjust() {
        side = zones[.left] == 0 && (zones[.right] ?? 0) > 0 ? .right : .left
        (choice, worn, grew, step) = (true, false, false, .adjust)
    }
    func take(_ s: PadSticks.Side) { (side, worn, grew) = (s, false, false) }
    /// La barre.
    func turn(_ by: Int) { put(min(40, max(0, zone + by))) }
    /// « Remettre comme avant ».
    func reset() { put(0); grew = false; if !choice { finish() } }
    private func put(_ z: Int) {
        guard let pad, z != zone else { return }
        PadSticks.set(pad, side, z)
        zones[side] = z
    }
    func finish() {
        if step == .measure { PadSticks.cancel() }
        (waiting, step) = (false, .list)
    }
}

/// Le cadran d'un stick : sa vraie position, le cercle qui ne compte plus, et ce que les jeux reçoivent.
struct TVDialFace: View {
    /// La zone, de 0 à 0,4.
    var zone = 0.0
    var at = CGPoint.zero
    var sent: CGPoint?
    /// Il dérive, ou il est usé.
    var warns = false
    /// Rien n'est encore arrivé de la manette.
    var muted = false
    /// L'anneau des deux secondes.
    var ring: Double?
    /// On le tenait : son trajet.
    var trail = false
    let name: String
    @Environment(\.kn) private var kn

    private var far: Double { hypot(at.x, at.y) }

    var body: some View {
        Canvas { c, size in
            let k = size.width / 212
            c.scaleBy(x: k, y: k)
            c.translateBy(x: 106, y: 106)
            func circle(_ x: Double, _ y: Double, _ r: Double) -> Path { Path(ellipseIn: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r)) }
            let (x, y) = (at.x * 100, -at.y * 100), to = sent ?? at, calm = zone > 0 && hypot(to.x, to.y) < 0.001 && far > 0.02
            c.fill(circle(0, 0, 100), with: .color(kn.surface))
            c.stroke(circle(0, 0, 100), with: .color(kn.lineStrong), lineWidth: 1.4)
            var cross = Path()
            cross.move(to: CGPoint(x: -100, y: 0)); cross.addLine(to: CGPoint(x: 100, y: 0)); cross.move(to: CGPoint(x: 0, y: -100)); cross.addLine(to: CGPoint(x: 0, y: 100))
            c.stroke(cross, with: .color(kn.lineStrong), lineWidth: 0.8)
            if zone > 0 {
                c.fill(circle(0, 0, zone * 100), with: .color(kn.accent.opacity(0.17)))
                c.stroke(circle(0, 0, zone * 100), with: .color(kn.accent), lineWidth: 1.6)
            }
            if trail { c.stroke(Self.wander, with: .color(kn.warn.opacity(0.55)), lineWidth: 1.2) }
            if calm { c.stroke(circle(x, y, 5), with: .color(kn.muted), style: StrokeStyle(lineWidth: 1.2, dash: [2, 2.4])) }
            if warns { c.stroke(circle(x, y, 10), with: .color(kn.warn), lineWidth: 1.4) }
            if !muted { c.fill(circle(to.x * 100, -to.y * 100, 5), with: .color(warns ? kn.warn : kn.text)) }
            if let ring, ring > 0 {
                var arc = Path()
                arc.addArc(center: .zero, radius: 100, startAngle: .degrees(-90), endAngle: .degrees(-90 + 360 * ring), clockwise: false)
                c.stroke(arc, with: .color(kn.accent), lineWidth: 4)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(Text(verbatim: spoken))
    }

    private static let wander = KN.path("M-8 4C10 -22 34 -8 22 14C10 36 52 34 30 22")
    private var spoken: String {
        guard far >= 0.02 else { return g("centred", ["s": name]) }
        let turn = (Int((atan2(-at.y, at.x) / .pi * 2).rounded()) + 4) % 4
        return g("fromTheCentre", ["s": name, "x": "\(Int((far * 100).rounded()))", "d": g("dir.\(turn)")])
    }
}

/// Le cadran d'un stick, en direct : lui seul se redessine à chaque image.
private struct TVDialLive: View {
    let sticks: TVSticks
    let side: PadSticks.Side
    var warns = false
    var measuring = false
    var body: some View {
        TVDialFace(zone: measuring ? 0 : Double(sticks.zones[side] ?? 0) / 100, at: side == .left ? sticks.raw.left : sticks.raw.right, sent: measuring || warns ? nil : sticks.sent,
                   warns: warns, muted: sticks.muted, ring: measuring ? sticks.done : nil, trail: measuring && sticks.held, name: TVSticksPage.name(side))
    }
}

/// À droite de la liste : ce stick bouge tout seul.
struct TVStickDrift: View {
    let sticks: TVSticks
    let side: PadSticks.Side
    let pad: TVPadFacts
    let motion: TVPadsMotion
    let focus: FocusState<String?>.Binding
    let start: () -> Void
    let buzz: () -> Void
    @Environment(\.kn) private var kn
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                TVPadDrawing(live: motion.live[pad.id] ?? .init(), xbox: pad.xbox, drifts: side).frame(width: 600)
                Spacer(minLength: 0)
                TVDialLive(sticks: sticks, side: side, warns: true).frame(width: 360, height: 360)
            }
            .frame(height: 560)
            KNText(g("drifting.the\(side == .left ? "Left" : "Right")StickMovesOn"), .title(46), maxLines: 2).padding(.top, 8).accessibilityAddTraits(.isHeader)
            KNText(g("driftingHelp.\(side == .left ? "nobodyIsTouchingItAnd" : "nobodyIsTouchingItAndIt")"), .body(28), color: kn.textSecond).frame(maxWidth: 896, alignment: .leading).padding(.top, 14).padding(.bottom, 40)
            HStack(spacing: 18) {
                TVItem(title: g("fixThisStick"), id: "corriger", focus: focus, look: .primary) { sticks.fix(side) }
                TVItem(title: Ecran.games("controllers.tryEveryButton"), id: "essai", focus: focus, action: start)
                if pad.rumbles { TVItem(title: Ecran.games("controllers.testRumble"), id: "vibre", focus: focus, action: buzz) }
            }
        }
        .frame(width: 1030, height: 920, alignment: .topLeading)
    }
}

/// La mesure, puis le réglage : toute la page.
struct TVSticksPage: View {
    let sticks: TVSticks
    let pad: TVPadFacts
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    static func name(_ s: PadSticks.Side) -> String { Ecran.games(s == .left ? "controllers.leftStick" : "controllers.rightStick") }

    /// L'élément qui attend le focus, à l'arrivée de chaque vue.
    static func first(_ s: TVSticks) -> String { s.step == .measure ? "mesure" : s.worn ? "refaire" : "fini" }

    var body: some View { if sticks.step == .measure { measuring } else { adjusting } }

    private var measuring: some View {
        VStack(spacing: 0) {
            TVDialLive(sticks: sticks, side: sticks.side, measuring: true).frame(width: 470, height: 470).padding(.bottom, 54)
            KNText(g(sticks.muted ? "moveTheStickThenLet" : sticks.held ? "theStickMovedWhileMeasuring" : "letGoOfTheSticks"), .title(76, tracking: -0.03), align: .center)
            KNText(g(sticks.muted ? "thisControllerHasntSentAnything" : sticks.held ? "putTheControllerDownWithout" : "putTheControllerDownOne"), .body(32), color: kn.textSecond, align: .center).padding(.top, 20)
                .accessibilityAddTraits(.updatesFrequently)
        }
        .frame(width: 1800)
        .frame(width: 1920, height: 1080)
        // Rien à choisir pendant la mesure ; Retour l'annule.
        .overlay { TVPress(id: "mesure", focus: focus, action: {}) { _ in Color.clear.frame(width: 1, height: 1) }.accessibilityHidden(true) }
    }

    private var adjusting: some View {
        let z = sticks.zone, left = sticks.side == .left
        return ZStack(alignment: .leading) {
            TVDialLive(sticks: sticks, side: sticks.side, warns: sticks.worn).frame(width: 600, height: 600).padding(.leading, 150)
            VStack(alignment: .leading, spacing: 0) {
                if sticks.choice {
                    HStack(spacing: 4) {
                        ForEach([PadSticks.Side.left, .right], id: \.rawValue) { s in
                            TVItem(title: Self.name(s), id: "stick\(s.rawValue)", focus: focus, look: .choice(on: s == sticks.side)) { sticks.take(s) }.disabled(sticks.pushed && focus.wrappedValue != "stick\(s.rawValue)")
                        }
                    }
                    .padding(.leading, -4).padding(.bottom, 26).focusSection()
                }
                KNText(sticks.worn ? g("thisStickIsWornOut") : z > 0 ? g(left ? "fixed.theLeftStickIsFixed" : "fixed.theRightStickIsFixed") : Self.name(sticks.side), .title(62, tracking: -0.03)).accessibilityAddTraits(.isHeader)
                KNText(g(sticks.worn ? "atRestItStopsToo" : z > 0 ? "whateverMovesInsideTheCircle" : "itComesBackToThe"), .body(29, leading: 1.42), color: kn.textSecond).padding(.top, 22)
                if !sticks.worn { bar(z) }
                HStack(spacing: 18) {
                    if sticks.worn {
                        item("measureAgain", "refaire", .primary) { sticks.measure() }
                        item("done", "fini") { sticks.finish() }
                    } else {
                        item("done", "fini", .primary) { sticks.finish() }
                        item(z > 0 ? "measureAgain" : "measureAnyway", "refaire") { sticks.measure() }
                        if z > 0 { item("putItBackAsIt", "avant") { focus.wrappedValue = "fini"; sticks.reset() } }
                    }
                }
                .padding(.top, 34)
                .focusSection()
                if !sticks.worn, z > 0 {
                    KNText(g(sticks.grew ? "itSettledALittleFurther" : "tryItMoveTheStick") + "\n" + g("appliesToAllYourControllers", ["n": pad.name, "a": g("thisTv")]), .body(25, leading: 1.42), color: kn.muted).padding(.top, 44)
                }
            }
            .frame(width: 920, alignment: .leading)
            .padding(.leading, 870)
        }
        .frame(width: 1920, height: 1080, alignment: .leading)
    }

    private func item(_ key: String, _ id: String, _ look: TVItem.Look = .plain, _ act: @escaping () -> Void) -> some View {
        // Le stick qu'on essaie ne fait pas passer d'un bouton à l'autre.
        TVItem(title: g(key), id: id, focus: focus, look: look, action: act).disabled(sticks.pushed && focus.wrappedValue != id)
    }

    private func bar(_ z: Int) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .firstTextBaseline) {
                KNText(g("circleSize"), .custom(29, weight: 620), maxLines: 1)
                Spacer(minLength: 20)
                KNText(g("orDeadZone"), .body(25), color: kn.muted, maxLines: 1)
            }
            HStack(spacing: 26) {
                TVPress(id: "cercle", focus: focus, action: {}) { on in
                    GeometryReader { geo in
                        ZStack(alignment: .leading) {
                            RoundedRectangle(cornerRadius: 6, style: .circular).fill(kn.lineStrong)
                            RoundedRectangle(cornerRadius: 6, style: .circular).fill(kn.accent).frame(width: geo.size.width * Double(z) / 40)
                                .overlay(alignment: .trailing) { Circle().fill(.white).frame(width: 38, height: 38).offset(x: 19) }
                        }
                    }
                    .frame(height: 12).padding(.horizontal, 14).frame(height: 64)
                    .overlay { if on { RoundedRectangle(cornerRadius: 14, style: .circular).stroke(kn.text, lineWidth: 4).padding(-2) } }
                }
                .disabled(sticks.pushed && focus.wrappedValue != "cercle")
                .onMoveCommand { way in
                    guard !sticks.pushed else { return }
                    if way == .left { sticks.turn(-1) } else if way == .right { sticks.turn(1) }
                }
                .accessibilityLabel(Text(verbatim: g("circleSize"))).accessibilityValue(Text(verbatim: TVNumbers.percent(z)))
                .accessibilityAdjustableAction { sticks.turn($0 == .increment ? 1 : -1) }
                KNText(TVNumbers.percent(z), .custom(27.5, weight: 500, mono: true), maxLines: 1).fixedSize().frame(width: 88, alignment: .trailing)
            }
            .padding(.horizontal, -14)
            .focusSection()
        }
        .padding(.top, 48)
    }
}
