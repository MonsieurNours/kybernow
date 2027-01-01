// « Manettes » dans les réglages de l'app : essayer les touches, et corriger un
// stick qui bouge tout seul (docs/manettes.md). Tout se décide au cœur
// (`PadSticks`) ; ici, le dessin, et ce que la page demande.

import KyberKit
import SwiftUI
#if os(macOS)
import AppKit
#endif

/// Ce que montre une image de la page.
struct PadsShot: Equatable {
    struct Line: Identifiable, Equatable { var id: UInt32, name: String, detail: String, sony: Bool }
    enum Card: Equatable { case plain, drifts, measuring(done: Double, held: Bool), worn }
    struct Stick: Equatable {
        /// La position que donne la manette, vers le bas positif.
        var at = CGPoint.zero
        /// En pour cent.
        var zone = 0
        var card = Card.plain
    }

    var lines: [Line] = []
    var chosen: UInt32?
    var left = Stick()
    var right = Stick()
    /// Les touches tenues, aux noms du dessin (`ConsolePad`).
    var held: Set<String> = []
    var l2 = 0.0
    var r2 = 0.0
    /// Penchée, en degrés : de côté, vers soi ; nil : elle ne le mesure pas.
    var lean: CGSize?
    /// Ses sticks ont donné leur position.
    var heard = true
    /// Le réglage vaut pour elle seule ; faux : pour tout son modèle.
    var alone = true

    func stick(_ s: PadSticks.Side) -> Stick { s == .left ? left : right }
    var line: Line? { lines.first { $0.id == chosen } }
}

/// Ce que la page demande.
struct PadsActions {
    var choose: (UInt32) -> Void = { _ in }
    var measure: (PadSticks.Side) -> Void = { _ in }
    var cancel: () -> Void = {}
    var set: (PadSticks.Side, Int) -> Void = { _, _ in }
    var rumble: () -> Void = {}
}

/// La page vivante : elle lit les manettes tant qu'elle est là.
struct RgPads: View {
    /// La vitrine : une image, sans manette.
    var still: PadsShot?
    #if os(macOS)
    @StateObject private var live = PadsLive()
    #endif

    var body: some View {
        if let still { RgPadsPage(shot: still, act: .init()) } else {
            #if os(macOS)
            RgPadsPage(shot: live.shot, act: live.actions).background(WindowReader { live.window = $0 }).task { await live.run() }
            #endif
        }
    }
}

#if os(macOS)
@MainActor
private final class PadsLive: ObservableObject {
    @Published private(set) var shot = PadsShot(heard: false)
    private var side: PadSticks.Side?
    private var worn: PadSticks.Side?
    weak var window: NSWindow?

    /// La page se voit et reçoit le clavier : app de côté, fenêtre fermée, cachée ou derrière une session, elle ne lit plus rien.
    private var front: Bool { NSApp.isActive && window.map { $0.isVisible && $0.isKeyWindow && $0.occlusionState.contains(.visible) } == true }

    /// À chaque image, et la liste une fois par seconde.
    func run() async {
        PadSticks.install()
        defer { PadSticks.closePage() }
        var next = ContinuousClock.now
        while !Task.isCancelled {
            // La page n'est plus devant : rien ne se mesure, et ce que la page savait
            // de ce stick ne vaut plus. Au retour, elle relit sa position.
            guard front else {
                if let pad = shot.chosen, shot.heard || side != nil { PadSticks.cancel(); choose(pad) }
                try? await Task.sleep(for: .milliseconds(200))
                continue
            }
            if ContinuousClock.now >= next {
                next = .now + .seconds(1)
                await PadReader.keepReading()
                list()
            }
            look()
            try? await Task.sleep(for: .milliseconds(16))
        }
    }

    private func list() {
        let lines = PadReader.pads().map { p in
            PadsShot.Line(id: p.id, name: p.name.isEmpty ? gm("controllers.yourController") : p.name, detail: p.battery.map { gm("controllers.battery", ["x": "\($0)"]) } ?? "", sony: p.isSony)
        }
        // Une autre manette a pris la place en moins d'une seconde : rien de l'ancienne ne vaut pour elle.
        let swapped = lines.first { $0.id == shot.chosen }.map { $0.name != shot.line?.name } ?? false
        if lines != shot.lines { shot.lines = lines }
        if swapped, let pad = shot.chosen { PadSticks.cancel(); choose(pad) }
        if shot.line == nil, let first = lines.first { choose(first.id) }
        if lines.isEmpty { shot.chosen = nil }
    }

    private func look() {
        guard let pad = shot.chosen, let now = PadReader.state(pad) else { return }
        var s = shot
        s.heard = now.heard
        s.alone = PadSticks.isOnePad(pad)
        s.held = now.held
        (s.l2, s.r2) = (now.leftTrigger, now.rightTrigger)
        s.lean = now.lean
        s.left.at = CGPoint(x: now.raw.left.x, y: -now.raw.left.y)
        s.right.at = CGPoint(x: now.raw.right.x, y: -now.raw.right.y)
        // Avant la première position, zéro passerait pour un stick sain.
        if now.heard {
            let said = PadSticks.tick(now.raw)
            switch said.measure {
            case .done: worn = nil; PadSticks.adjust(side); UISounds.shared.play(.lamp)
            case .worn: worn = side
            default: break
            }
            for k in PadSticks.Side.allCases {
                var card = PadsShot.Card.plain
                if case let .going(done, held) = said.measure, k == side { card = .measuring(done: done, held: held) } else if worn == k { card = .worn } else if said.drifts == k { card = .drifts }
                let stick = PadsShot.Stick(at: s.stick(k).at, zone: said.zone(k), card: card)
                if k == .left { s.left = stick } else { s.right = stick }
            }
        }
        if s != shot { shot = s }
    }

    private func choose(_ id: UInt32) {
        (side, worn) = (nil, nil)
        PadSticks.openPage(id)
        shot = PadsShot(lines: shot.lines, chosen: id, heard: false)
    }

    var actions: PadsActions {
        PadsActions(choose: { [weak self] in self?.choose($0) },
                    measure: { [weak self] s in self?.side = s; self?.worn = nil; PadSticks.measure(s) },
                    cancel: { PadSticks.cancel() },
                    set: { [weak self] s, v in
                        guard let pad = self?.shot.chosen else { return }
                        PadSticks.adjust(v == 0 ? nil : s)
                        PadSticks.set(pad, s, v)
                    },
                    rumble: { [weak self] in if let pad = self?.shot.chosen { PadReader.rumble(pad) } })
    }
}
#endif

// MARK: Le dessin

private struct RgPadsPage: View {
    let shot: PadsShot
    let act: PadsActions
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        if let line = shot.line {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 12 * u) { ForEach(Array(shot.lines.enumerated()), id: \.element.id) { i, l in tab(i, l) } }
                    .padding(.bottom, 22 * u).accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: gm("controllers.controllers")))
                HStack(alignment: .top, spacing: 20 * u) { RgStickCard(side: .left, stick: shot.left, heard: shot.heard, act: act); RgStickCard(side: .right, stick: shot.right, heard: shot.heard, act: act) }
                    .fixedSize(horizontal: false, vertical: true)
                trying(line).padding(.top, 20 * u)
            }
            .knPiece(settles: true)
        } else {
            VStack(alignment: .leading, spacing: 6 * u) { RgTitle(gm("controllers.noController")); RgHelp(gm("controllers.turnOneOnOrPlug")) }
                .padding(.vertical, 20 * u).accessibilityElement(children: .combine).knPiece(settles: true)
        }
    }

    private func tab(_ i: Int, _ l: PadsShot.Line) -> some View {
        let on = l.id == shot.chosen
        return KNPressable(action: { act.choose(l.id) }, radius: 11 * u) { _ in
            HStack(spacing: 12 * u) {
                KNText(gm("controllers.p", ["x": "\(i + 1)"]), .custom(14, weight: 640), maxLines: 1).frame(width: 34 * u, height: 34 * u)
                    .background { RoundedRectangle(cornerRadius: 8 * u, style: .circular).fill(kn.band) }
                VStack(alignment: .leading, spacing: 0) {
                    KNText(l.name, .strong(), maxLines: 1)
                    if !l.detail.isEmpty { KNText(l.detail, .custom(14, leading: 1.25), color: kn.muted, maxLines: 1) }
                }
            }
            .padding(.leading, 12 * u).padding(.trailing, 18 * u).frame(minHeight: 58 * u)
            .background { let r = RoundedRectangle(cornerRadius: 11 * u, style: .circular); r.fill(kn.surface).overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 2 : 1) } }
        }
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func trying(_ line: PadsShot.Line) -> some View {
        let here = gm("stickFix.thisMac")
        let scope = shot.alone ? gm("stickFix.keptForThisControllerOn", ["a": here]) : gm("stickFix.appliesToAllYourControllers", ["n": line.name, "a": here])
        return HStack(alignment: .center, spacing: 26 * u) {
            ConsolePad(live: shot, sony: line.sony).frame(width: 330 * u)
                .rotationEffect(.degrees(reduce ? 0 : shot.lean?.width ?? 0)).rotation3DEffect(.degrees(reduce ? 0 : shot.lean?.height ?? 0), axis: (1, 0, 0))
            VStack(alignment: .leading, spacing: 5 * u) {
                KNText(gm("stickFix.tryTheController"), .custom(19, weight: 620, width: 106), maxLines: 1).accessibilityAddTraits(.isHeader)
                RgHelp(shot.lean == nil ? gm("controllers.pressTheButtonLightsUp") : gm("stickFix.pressTheButtonLightsUp"))
                RgHelp(scope + " " + gm("stickFix.fixesApplyInGamesOn"))
                KNButton(gm("controllers.testRumble"), size: .small) { act.rumble() }.padding(.top, 9 * u)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// Un stick : où il est, ce qu'il fait, et de quoi agir dessus.
private struct RgStickCard: View {
    let side: PadSticks.Side
    let stick: PadsShot.Stick
    let heard: Bool
    let act: PadsActions
    /// La carte vient de changer toute seule : l'appui parti avant ne compte pas.
    @State private var turned = ContinuousClock.now - .seconds(1)
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func take(_ go: () -> Void) { if ContinuousClock.now - turned >= .milliseconds(500) { go() } }

    private var left: Bool { side == .left }
    private var name: String { gm(left ? "controllers.leftStick" : "controllers.rightStick") }
    private var measuring: Bool { if case .measuring = stick.card { true } else { false } }

    private var words: (title: String, text: String) {
        switch stick.card {
        case .measuring(_, held: true): (gm("stickFix.theStickMovedWhileMeasuring"), gm("stickFix.putTheControllerDownWithout"))
        case .measuring: (gm("stickFix.letGoOfTheSticks"), gm("stickFix.putTheControllerDownOne"))
        case .worn: (gm("stickFix.thisStickIsWornOut"), gm("stickFix.atRestItStopsToo"))
        case .drifts: (gm(left ? "stickFix.drifting.theLeftStickMovesOn" : "stickFix.drifting.theRightStickMovesOn"), gm(left ? "stickFix.driftingHelp.nobodyIsTouchingItAnd" : "stickFix.driftingHelp.nobodyIsTouchingItAndIt"))
        case .plain: (name, !heard ? gm("stickFix.thisControllerHasntSentAnything") : stick.zone > 0 ? gm("stickFix.sous.fixedWhateverMovesInsideThe") : gm("stickFix.itComesBackToThe"))
        }
    }

    var body: some View {
        let words = words
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 20 * u) {
                RgStickDial(stick: stick, name: name).frame(width: 172 * u, height: 172 * u)
                VStack(alignment: .leading, spacing: 6 * u) {
                    KNText(words.title, .custom(19, weight: 620, width: 106, leading: 1.15))
                    KNText(words.text, .custom(15, leading: 1.4), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading).accessibilityElement(children: .combine)
            }
            if stick.card == .plain { bar }
            Spacer(minLength: 0)
            HStack(spacing: 8 * u) { buttons }.padding(.top, 12 * u).frame(minHeight: 56 * u, alignment: .bottom)
        }
        .padding(.horizontal, 22 * u).padding(.top, 20 * u).padding(.bottom, 18 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background { let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular); r.fill(kn.surface).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
        .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: name))
        // Ce qui change sans qu'on ait rien touché se dit.
        .onChange(of: words.title) { _, t in turned = .now; AccessibilityNotification.Announcement(t).post() }
    }

    private var bar: some View {
        let shown = "\(stick.zone)" + (LanguageChoice.effective == "fr" ? "\u{a0}%" : "%")
        return VStack(alignment: .leading, spacing: 4 * u) {
            HStack { KNText(gm("stickFix.circleSize"), .custom(15, weight: 620), maxLines: 1); Spacer(minLength: 8 * u); KNText(gm("stickFix.orDeadZone"), .custom(15), color: kn.muted, maxLines: 1) }
            HStack(spacing: 14 * u) {
                RgSlider(label: gm("stickFix.circleSize"), spoken: shown, value: Double(stick.zone) / 40, step: 1.0 / 40) { v, _ in
                    let n = Int((v * 40).rounded())
                    if n != stick.zone { take { act.set(side, n) } }
                }
                KNText(shown, .custom(15, weight: 500, mono: true), maxLines: 1).frame(minWidth: 48 * u, alignment: .trailing)
            }
        }
        .padding(.top, 18 * u).disabled(!heard)
    }

    @ViewBuilder private var buttons: some View {
        let again = gm("stickFix.measureAgain")
        switch stick.card {
        case .measuring: KNButton(gm("common.cancel"), kind: .bare, size: .small) { take { act.cancel() } }
        case .worn: KNButton(again, size: .small) { take { act.measure(side) } }
        case .drifts: KNButton(gm("stickFix.fixThisStick"), kind: .primary, size: .small) { take { act.measure(side) } }
        case .plain where stick.zone > 0:
            KNButton(again, size: .small) { take { act.measure(side) } }
            KNButton(gm("stickFix.putItBackAsIt"), kind: .bare, size: .small, tint: kn.accent) { take { act.set(side, 0) } }
        case .plain: KNButton(gm("stickFix.measureAnyway"), size: .small) { take { act.measure(side) } }.disabled(!heard)
        }
    }
}

/// Le cadran : la course du stick, le cercle qui ne compte plus, et le point.
private struct RgStickDial: View {
    let stick: PadsShot.Stick
    let name: String
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let drifts = stick.card == .drifts || stick.card == .worn
        var ring: Double?
        if case let .measuring(done, _) = stick.card { ring = reduce ? (done * 4).rounded(.down) / 4 : done }
        let zone = ring == nil ? Double(stick.zone) / 100 : 0, p = stick.at, r = Double(hypot(p.x, p.y)), on = ring
        let keep = r <= zone ? 0 : r >= 1 || zone == 0 ? 1 : (r - zone) / (1 - zone) / r
        return Canvas { c, size in
            c.translateBy(x: size.width / 2, y: size.height / 2)
            c.scaleBy(x: size.width / 212, y: size.width / 212)
            func circle(_ at: CGPoint, _ r: CGFloat) -> Path { Path(ellipseIn: CGRect(x: at.x * 100 - r, y: at.y * 100 - r, width: 2 * r, height: 2 * r)) }
            let edge = circle(.zero, 100)
            c.fill(edge, with: .color(kn.dark ? kn.surface : kn.band)); c.stroke(edge, with: .color(kn.lineStrong), lineWidth: 1.4)
            var cross = Path()
            cross.move(to: CGPoint(x: -100, y: 0)); cross.addLine(to: CGPoint(x: 100, y: 0)); cross.move(to: CGPoint(x: 0, y: -100)); cross.addLine(to: CGPoint(x: 0, y: 100))
            c.stroke(cross, with: .color(kn.lineStrong), lineWidth: 0.8)
            if zone > 0 { c.fill(circle(.zero, zone * 100), with: .color(kn.accent.opacity(0.17))); c.stroke(circle(.zero, zone * 100), with: .color(kn.accent), lineWidth: 1.6) }
            // Ce que la manette dit encore, et qui ne compte plus.
            if zone > 0, keep == 0, r > 0.02 { c.stroke(circle(p, 5), with: .color(kn.muted), style: StrokeStyle(lineWidth: 1.2, dash: [2, 2.4])) }
            if drifts { c.stroke(circle(p, 10), with: .color(kn.warn), lineWidth: 1.4) }
            c.fill(circle(CGPoint(x: p.x * keep, y: p.y * keep), 5), with: .color(drifts ? kn.warn : kn.text))
            if let on { c.stroke(Path { $0.addArc(center: .zero, radius: 100, startAngle: .degrees(-90), endAngle: .degrees(-90 + 360 * on), clockwise: false) }, with: .color(kn.accent), lineWidth: 4) }
        }
        .accessibilityElement().accessibilityAddTraits(.updatesFrequently)
        .accessibilityLabel(Text(verbatim: r < 0.02 ? gm("stickFix.centred", ["s": name])
            : gm("stickFix.fromTheCentre", ["s": name, "x": "\(Int((r * 100).rounded()))", "d": gm("stickFix.dir.\(Int((atan2(p.y, p.x) / .pi * 2 + 4).rounded()) % 4)")])))
    }
}
