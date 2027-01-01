// « Manettes » dans les réglages de l'app : essayer les touches, et corriger un
// stick qui bouge tout seul (docs/manettes.md). Tout se décide au cœur
// (`PadSticks`) ; ici, le dessin, et ce que la page demande.

import KyberKit
import SwiftUI
#if os(macOS)
import AppKit
#else
import UIKit
#endif

/// Ce que montre une image de la page.
struct PadsShot: Equatable {
    struct Line: Identifiable, Equatable { var id: UInt32, name: String, detail: String, sony: Bool, rumbles = true }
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
    // Au téléphone, un écran à la fois.
    enum Step: Equatable { case list, measure, adjust }
    var step = Step.list
    /// Le stick mesuré, ou réglé.
    var side = PadSticks.Side.left
    /// Venu par « Régler les sticks » : on passe de l'un à l'autre.
    var both = false
    /// La proposition a été remise à plus tard ; elle revient avec la dérive.
    var later = false
    /// Le cercle vient de grandir.
    var grew = false
    /// Le réglage vaut pour elle seule ; faux : pour tout son modèle.
    var alone = true

    func stick(_ s: PadSticks.Side) -> Stick { s == .left ? left : right }
    var line: Line? { lines.first { $0.id == chosen } }
    var drifts: PadSticks.Side? { PadSticks.Side.allCases.first { stick($0).card == .drifts } }
}

/// Ce que la page demande.
struct PadsActions {
    var choose: (UInt32) -> Void = { _ in }
    var measure: (PadSticks.Side) -> Void = { _ in }
    var cancel: () -> Void = {}
    var set: (PadSticks.Side, Int) -> Void = { _, _ in }
    /// « Remettre comme avant ».
    var reset: (PadSticks.Side) -> Void = { _ in }
    var rumble: () -> Void = {}
    /// nil : celui qui est corrigé d'abord.
    var adjust: (PadSticks.Side?) -> Void = { _ in }
    var later: () -> Void = {}
}

/// La page vivante : elle lit les manettes tant qu'elle est là.
struct RgPads: View {
    /// La vitrine : une image, sans manette.
    var still: PadsShot?
    @StateObject private var live = PadsLive()
    @Environment(\.rgPhone) private var phone

    var body: some View {
        if let still { page(still, .init()) } else { page(live.shot, live.actions).modifier(InWindow { live.window = $0 }).task { await live.run(alone: phone) } }
    }

    @ViewBuilder private func page(_ s: PadsShot, _ act: PadsActions) -> some View {
        if phone { RgPadsHand(shot: s, act: act) } else { RgPadsPage(shot: s, act: act) }
    }
}

/// La fenêtre de la page, sur Mac ; rien ailleurs.
private struct InWindow: ViewModifier {
    #if os(macOS)
    let found: (NSWindow) -> Void
    func body(content: Content) -> some View { content.background(WindowReader(found: found)) }
    #else
    let found: (Void?) -> Void
    func body(content: Content) -> some View { content }
    #endif
}

/// D'où viennent les manettes : sur Mac, le lecteur du cœur ; sur iPhone et iPad, `GamepadBridge`.
@MainActor
private enum PadSource {
    struct Now { var held: Set<String>, raw: PadSticks.Raw, l2: Double, r2: Double, lean: CGSize?, heard: Bool }

    #if os(macOS)
    static let here = "stickFix.thisMac"
    /// La page se voit et reçoit le clavier : app de côté, fenêtre fermée, cachée ou derrière une session, elle ne lit plus rien.
    static func front(_ window: NSWindow?) -> Bool { NSApp.isActive && window.map { $0.isVisible && $0.isKeyWindow && $0.occlusionState.contains(.visible) } == true }
    /// Au retour, le lecteur relit la vraie position ; GameController, lui, attend que le stick bouge.
    static let reads = true
    static func open() {}
    static func close() {}
    static func refresh() async { await PadReader.keepReading() }
    static func lines() -> [PadsShot.Line] {
        PadReader.pads().map { p in .init(id: p.id, name: p.name.isEmpty ? gm("controllers.yourController") : p.name, detail: p.battery.map { gm("controllers.battery", ["x": "\($0)"]) } ?? "", sony: p.isSony) }
    }
    static func state(_ id: UInt32) -> Now? { PadReader.state(id).map { .init(held: $0.held, raw: $0.raw, l2: $0.leftTrigger, r2: $0.rightTrigger, lean: $0.lean, heard: $0.heard) } }
    static func rumble(_ id: UInt32) { PadReader.rumble(id) }
    #else
    static let here = DeviceDisplay.isPad ? "stickFix.thisIpad" : "stickFix.thisIphone"
    /// Le centre de contrôle et le volet des notifications la prennent aussi.
    /// Les réglages recouvrent la session et s'en vont avec elle : la page n'est jamais dessous.
    static func front(_: Void?) -> Bool { UIApplication.shared.applicationState == .active }
    static let reads = false
    static func open() { GamepadBridge.shared.monitoring = true }
    static func close() { GamepadBridge.shared.monitoring = false }
    static func refresh() async {}
    static func lines() -> [PadsShot.Line] {
        // Celle de l'écran a déjà sa zone, et n'a pas de stick qui s'use.
        GamepadBridge.shared.pads.filter { $0.name != ScreenPadText.name }.map { p in .init(id: p.id, name: p.name, detail: p.battery.map { gm("controllers.battery", ["x": "\(Int(($0 * 100).rounded()))"]) } ?? "", sony: p.kind == .playstation, rumbles: p.rumbles) }
    }
    private static let names = ["a": "cross", "b": "circle", "x": "square", "y": "triangle", "back": "create", "guide": "ps", "start": "options", "leftStick": "l3", "rightStick": "r3", "leftShoulder": "l1", "rightShoulder": "r1",
                                "dpadUp": "dpad_up", "dpadDown": "dpad_down", "dpadLeft": "dpad_left", "dpadRight": "dpad_right", "touchpad": "touchpad"]
    static func state(_ id: UInt32) -> Now? {
        GamepadBridge.shared.live[id].map { s in .init(held: Set(s.pressed.compactMap { names[$0] }), raw: s.raw, l2: Double(s.leftTrigger), r2: Double(s.rightTrigger), lean: s.tilt.map { CGSize(width: $0.x * 25, height: $0.y * -13) }, heard: s.heard) }
    }
    static func rumble(_ id: UInt32) { GamepadBridge.shared.testRumble(id) }
    #endif
}

@MainActor
private final class PadsLive: ObservableObject {
    @Published private(set) var shot = PadsShot(heard: false)
    private var worn: PadSticks.Side?
    #if os(macOS)
    weak var window: NSWindow?
    #else
    var window: Void?
    #endif
    /// Un écran à la fois (téléphone).
    private var alone = false
    /// La position d'avant le départ : elle ne vaut plus tant que le stick n'a pas bougé. Un zéro exact n'est pas un mouvement : GameController le rend quand il ne sait pas.
    private var stale: PadSticks.Raw?
    private static let rest = PadSticks.Raw(left: .zero, right: .zero)
    private var adjusting: PadSticks.Side?
    /// Mesure demandée avant la première position : elle partira avec elle.
    private var waiting: PadSticks.Side?

    /// À chaque image, et la liste une fois par seconde.
    func run(alone: Bool) async {
        self.alone = alone
        PadSticks.install()
        PadSource.open()
        defer { PadSticks.closePage(); PadSource.close() }
        var next = ContinuousClock.now
        while !Task.isCancelled {
            // La page n'est plus devant : rien ne se mesure, et ce que la page savait
            // de ce stick ne vaut plus.
            guard PadSource.front(window) else {
                if let pad = shot.chosen, shot.heard || shot.step == .measure { away(pad) }
                try? await Task.sleep(for: .milliseconds(200))
                continue
            }
            if ContinuousClock.now >= next {
                next = .now + .seconds(1)
                await PadSource.refresh()
                list()
            }
            look()
            try? await Task.sleep(for: .milliseconds(16))
        }
    }

    private func list() {
        let lines = PadSource.lines()
        // Une autre manette a pris la place en moins d'une seconde : rien de l'ancienne ne vaut pour elle.
        let swapped = lines.first { $0.id == shot.chosen }.map { $0.name != shot.line?.name } ?? false
        if lines != shot.lines { shot.lines = lines }
        if swapped, let pad = shot.chosen { PadSticks.cancel(); choose(pad) }
        if shot.line == nil, let first = lines.first { choose(first.id) }
        if lines.isEmpty, shot.chosen != nil { PadSticks.cancel(); shot = PadsShot(heard: false) }
    }

    private func look() {
        guard let pad = shot.chosen, let now = PadSource.state(pad) else { return }
        if let old = stale, now.raw != old, now.raw != Self.rest { stale = nil }
        var s = shot
        s.heard = now.heard && stale == nil
        s.alone = PadSticks.isOnePad(pad)
        s.held = now.held
        (s.l2, s.r2) = (now.l2, now.r2)
        s.lean = now.lean
        guard s.heard else { if s != shot { shot = s }; return }
        if let w = waiting { waiting = nil; PadSticks.measure(w) }
        // Le cercle ne grandit que sous les yeux de qui le règle.
        let ruled = s.step == .adjust && worn == nil ? s.side : nil
        if ruled != adjusting { adjusting = ruled; PadSticks.adjust(ruled) }
        // Avant la première position, zéro passerait pour un stick sain.
        let said = PadSticks.tick(now.raw)
        switch said.measure {
        case .done: (worn, s.step) = (nil, .adjust); UISounds.shared.play(.lamp)
        case .worn: (worn, s.step) = (s.side, .adjust)
        default: break
        }
        for k in PadSticks.Side.allCases {
            var card = PadsShot.Card.plain
            if case let .going(done, held) = said.measure, k == s.side { card = .measuring(done: done, held: held) } else if worn == k { card = .worn } else if said.drifts == k { card = .drifts }
            let at = k == .left ? now.raw.left : now.raw.right
            let stick = PadsShot.Stick(at: CGPoint(x: at.x, y: -at.y), zone: said.zone(k), card: card)
            if k == .left { s.left = stick } else { s.right = stick }
        }
        if said.drifts == nil { s.later = false }
        if said.grew == s.side { s.grew = true }
        if s != shot { shot = s }
    }

    private func choose(_ id: UInt32) {
        (worn, stale, adjusting, waiting) = (nil, nil, nil, nil)
        PadSticks.openPage(id)
        shot = PadsShot(lines: shot.lines, chosen: id, heard: false)
    }

    private func away(_ pad: UInt32) {
        let old = shot, last = PadSource.state(pad)?.raw
        PadSticks.cancel()
        choose(pad)
        if !PadSource.reads { stale = last }
        // Un réglage en cours reste ouvert ; une mesure, non.
        if old.step == .adjust, old.stick(old.side).card != .worn { (shot.step, shot.side, shot.both, shot.left.zone, shot.right.zone) = (.adjust, old.side, old.both, old.left.zone, old.right.zone) }
    }

    private func leave() {
        PadSticks.cancel()
        (worn, waiting) = (nil, nil)
        (shot.step, shot.both, shot.grew) = (.list, false, false)
        for k in PadSticks.Side.allCases where shot.stick(k).card != .drifts { if k == .left { shot.left.card = .plain } else { shot.right.card = .plain } }
    }

    var actions: PadsActions {
        PadsActions(choose: { [weak self] in self?.choose($0) },
                    measure: { [weak self] s in
                        guard let self else { return }
                        worn = nil
                        if !(alone && shot.step == .adjust) { shot.both = false }
                        (shot.side, shot.step, shot.grew) = (s, .measure, false)
                        if shot.heard { PadSticks.measure(s) } else { waiting = s }
                    },
                    cancel: { [weak self] in self?.leave() },
                    set: { [weak self] s, v in
                        guard let self, let pad = shot.chosen else { return }
                        if shot.step == .measure { PadSticks.cancel() }
                        PadSticks.set(pad, s, v)
                        shot.grew = false
                        if s == .left { shot.left.zone = v } else { shot.right.zone = v }
                        // À la barre, sur le Mac : ce stick est celui que l'on règle. À zéro, la page reste sous le doigt.
                        if !alone { (shot.side, shot.step) = (s, v == 0 ? .list : .adjust) }
                    },
                    reset: { [weak self] s in
                        guard let self else { return }
                        actions.set(s, 0)
                        if alone, !shot.both { leave() }
                    },
                    rumble: { [weak self] in if let pad = self?.shot.chosen { PadSource.rumble(pad) } },
                    adjust: { [weak self] s in
                        guard let self else { return }
                        worn = nil
                        (shot.step, shot.side, shot.both, shot.grew) = (.adjust, s ?? (shot.left.zone == 0 && shot.right.zone > 0 ? .right : .left), true, false)
                    },
                    later: { [weak self] in self?.shot.later = true })
    }
}

/// Au téléphone, un écran de plus dans une rubrique : le retour y ramène à la rubrique, pas aux réglages.
@MainActor
final class RgInner: ObservableObject {
    @Published var back: (() -> Void)?
}

#if DEBUG
extension PadsShot {
    /// Les états des maquettes (« settings.manettes… », « tvset.tel.manettes… »).
    static func vitrine(_ state: String, alone: Bool = true) -> PadsShot {
        func says(_ link: String, _ x: Int) -> String { gm("stickFix.battery", ["l": gm("controllers.\(link)"), "x": "\(x)"]) }
        let off = CGPoint(x: 0.14, y: -0.075), near = CGPoint(x: 0.01, y: 0.01)
        var s = PadsShot(lines: [.init(id: 0, name: "DualSense", detail: says("usb", 82), sony: true), .init(id: 1, name: "Xbox", detail: says("bluetooth", 47), sony: false)], chosen: 0, lean: .zero, alone: alone)
        (s.left.at, s.right.at) = (near, near)
        switch state {
        case "derive": s.left = .init(at: off, card: .drifts)
        case "mesure": s.left = .init(at: off, card: .measuring(done: 0.62, held: false)); s.step = .measure
        case "tenu": s.left = .init(at: CGPoint(x: 0.3, y: 0.22), card: .measuring(done: 0, held: true)); s.step = .measure
        case "corrige": s.left = .init(at: off, zone: 18); s.step = .adjust
        case "sain": s.step = .adjust; s.both = true
        case "usee": s.left = .init(at: CGPoint(x: 0.47, y: -0.16), card: .worn); s.step = .adjust
        default: break
        }
        return s
    }
}
#endif

// MARK: Le dessin

private struct RgPadsPage: View {
    let shot: PadsShot
    let act: PadsActions
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if let line = shot.line {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 12 * u) { ForEach(Array(shot.lines.enumerated()), id: \.element.id) { i, l in RgPadTab(number: i + 1, line: l, on: l.id == shot.chosen) { act.choose(l.id) } } }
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

    private func trying(_ line: PadsShot.Line) -> some View {
        let scope = shot.scope
        return HStack(alignment: .center, spacing: 26 * u) {
            ConsolePad(live: shot, sony: line.sony).frame(width: 330 * u)
                .modifier(RgLean(lean: shot.lean))
            VStack(alignment: .leading, spacing: 5 * u) {
                KNText(gm("stickFix.tryTheController"), .custom(19, weight: 620, width: 106), maxLines: 1).accessibilityAddTraits(.isHeader)
                RgHelp(shot.lean == nil ? gm("controllers.pressTheButtonLightsUp") : gm("stickFix.pressTheButtonLightsUp"))
                RgHelp(scope + " " + gm("stickFix.fixesApplyInGamesOn"))
                KNButton(gm("controllers.testRumble"), size: .small) { act.rumble() }.disabled(!line.rumbles).padding(.top, 9 * u)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

extension PadsShot {
    /// À quoi vaut le réglage : cette manette, ou toutes celles de son modèle.
    @MainActor var scope: String {
        let here = gm(PadSource.here)
        return alone ? gm("stickFix.keptForThisControllerOn", ["a": here]) : gm("stickFix.appliesToAllYourControllers", ["n": line?.name ?? "", "a": here])
    }
}

extension PadsShot.Stick {
    func name(_ side: PadSticks.Side) -> String { gm(side == .left ? "controllers.leftStick" : "controllers.rightStick") }

    /// Ce que fait le stick, et ce que cela change. [alone] : l'écran n'est qu'à lui, il dit ce qui vient d'être fait.
    func words(_ side: PadSticks.Side, heard: Bool, alone: Bool = false) -> (title: String, text: String) {
        let left = side == .left
        switch card {
        case .measuring(_, held: true): return (gm("stickFix.theStickMovedWhileMeasuring"), gm("stickFix.putTheControllerDownWithout"))
        case .measuring: return (gm("stickFix.letGoOfTheSticks"), gm("stickFix.putTheControllerDownOne"))
        case .worn: return (gm("stickFix.thisStickIsWornOut"), gm("stickFix.atRestItStopsToo"))
        case .drifts: return (gm(left ? "stickFix.drifting.theLeftStickMovesOn" : "stickFix.drifting.theRightStickMovesOn"), gm(left ? "stickFix.driftingHelp.nobodyIsTouchingItAnd" : "stickFix.driftingHelp.nobodyIsTouchingItAndIt"))
        case .plain where alone && zone > 0: return (gm(left ? "stickFix.fixed.theLeftStickIsFixed" : "stickFix.fixed.theRightStickIsFixed"), gm("stickFix.whateverMovesInsideTheCircle"))
        case .plain: return (name(side), zone > 0 ? gm("stickFix.sous.fixedWhateverMovesInsideThe") : gm(heard ? "stickFix.itComesBackToThe" : "stickFix.thisControllerHasntSentAnything"))
        }
    }
}

/// Au téléphone, et sur un iPad étroit : la liste, puis un écran par chose à faire, sous le cadran ; couché, à côté de lui.
private struct RgPadsHand: View {
    let shot: PadsShot
    let act: PadsActions
    /// La page vient de changer toute seule : l'appui parti avant ne compte pas.
    @State private var turned = ContinuousClock.now - .seconds(1)
    @EnvironmentObject private var inner: RgInner
    @Environment(\.rgPageHeight) private var high
    /// En grand texte, la page garde le bouton principal en bas de l'écran (SettingsPhone.swift).
    @Environment(\.knSheetPins) private var pins
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private enum Shown: Equatable { case list, drift(PadSticks.Side), measure, adjust }
    private var shown: Shown {
        guard shot.line != nil else { return .list }
        switch shot.step {
        case .measure: return .measure
        case .adjust: return .adjust
        case .list: return !shot.later ? shot.drifts.map { .drift($0) } ?? .list : .list
        }
    }

    private func take(_ go: () -> Void) { if ContinuousClock.now - turned >= .milliseconds(500) { go() } }

    var body: some View {
        Group { if let line = shot.line, shown != .list { stick(line) } else { list } }
            .environment(\.knGate) { go in take(go) }
            .onAppear { inner.back = back }
            .onDisappear { inner.back = nil }
            .onChange(of: shown) { _, _ in turned = .now; inner.back = back }
    }

    private var back: (() -> Void)? {
        switch shown {
        case .list: nil
        case .drift: act.later
        case .measure, .adjust: act.cancel
        }
    }

    // MARK: La liste

    @ViewBuilder private var list: some View {
        RgHeader(title: rg("section.manettes.title"), help: rg("section.manettes.help")) {}
        if let line = shot.line {
            VStack(alignment: .leading, spacing: 0) {
                VStack(spacing: 8 * u) { ForEach(Array(shot.lines.enumerated()), id: \.element.id) { i, l in RgPadTab(number: i + 1, line: l, on: l.id == shot.chosen, wide: true) { act.choose(l.id) } } }
                    .padding(.bottom, 18 * u)
                ConsolePad(live: shot, sony: line.sony).frame(maxWidth: 420 * u).modifier(RgLean(lean: shot.lean)).frame(maxWidth: .infinity)
                KNText(gm("controllers.pressTheButtonLightsUp") + (line.rumbles ? "" : " " + gm("controllers.thisControllerHasNoRumble") + "."), .custom(16), color: kn.textSecond, align: .center).frame(maxWidth: .infinity).padding(.top, 8 * u).padding(.bottom, 16 * u)
                RgControls(spacing: 8) {
                    KNButton(gm("stickFix.adjustTheSticks")) { act.adjust(nil) }
                    KNButton(gm("controllers.testRumble")) { act.rumble() }.disabled(!line.rumbles)
                }
            }
            .knPiece(settles: true)
        } else {
            VStack(alignment: .leading, spacing: 6 * u) { RgTitle(gm("controllers.noController")); RgHelp(gm("controllers.turnOneOnOrPlug")) }
                .accessibilityElement(children: .combine).knPiece(settles: true)
        }
    }

    // MARK: Un stick

    @ViewBuilder private func stick(_ line: PadsShot.Line) -> some View {
        let side: PadSticks.Side = if case let .drift(s) = shown { s } else { shot.side }
        // Avant la première position, la mesure attend le stick.
        let waits = shown == .measure && !shot.heard
        let stick = waits ? PadsShot.Stick(card: .measuring(done: 0, held: false)) : shot.stick(side)
        let words = waits ? (title: gm("stickFix.moveTheStickThenLet"), text: gm("stickFix.thisControllerHasntSentAnything")) : stick.words(side, heard: shot.heard, alone: true)
        // Couché, une manette accrochée : tout tient sans défiler. En points de l'écran : un grand texte ne couche pas un petit téléphone.
        let flat = high * u < 440
        // Debout, le cadran prend la hauteur que le reste laisse (retour, marges, textes, barre, bouton) : le bouton principal se voit sans défiler.
        let dial = flat ? min(high * u < 340 ? 180 : 236, max(120, high - 76)) * u : max(120, min(236 * u, 260, (high - 420 - (shown == .adjust && shot.both && stick.zone > 0 ? 66 : 0)) * u))
        let tight = !flat && high * u < 560
        let other: PadSticks.Side = side == .left ? .right : .left
        let layout = flat ? AnyLayout(HStackLayout(alignment: .top, spacing: 28 * u)) : AnyLayout(VStackLayout(spacing: (tight ? 16 : 30) * u))
        layout {
            RgStickDial(stick: stick, name: stick.name(side)).frame(width: dial, height: dial).padding(.top, (flat ? 0 : tight ? 6 : 26) * u)
            VStack(alignment: flat ? .leading : .center, spacing: 0) {
                VStack(alignment: flat ? .leading : .center, spacing: (flat ? 6 : 12) * u) {
                    HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                        KNText(words.title, .title(flat ? 24 : 27, leading: 1.1), wrap: .balance, align: flat ? .leading : .center).accessibilityAddTraits(.isHeader)
                        if flat, shown == .adjust, shot.both, stick.card != .worn {
                            Spacer(minLength: 0)
                            KNButton(stick.name(other), kind: .bare, size: .small, tint: kn.accent) { act.adjust(other) }.fixedSize()
                        }
                    }
                    KNText(words.text, .custom(16.5, leading: 1.42), color: kn.textSecond, align: flat ? .leading : .center)
                }
                .accessibilityElement(children: flat ? .contain : .combine)
                buttons(side, stick, flat, tight)
                let foot = foot(line, stick)
                if !foot.isEmpty { KNText(foot, .custom(14.5), color: kn.muted, align: flat ? .leading : .center).padding(.top, 10 * u) }
            }
            // Couché, le cadran reste en haut, à portée de regard, même si les boutons défilent.
            .frame(maxWidth: 420 * u, minHeight: flat ? dial : nil, alignment: flat ? .leading : .center)
        }
        .frame(maxWidth: .infinity)
        .onChange(of: words.title) { _, t in AccessibilityNotification.Announcement(t).post() }
    }

    private func foot(_ line: PadsShot.Line, _ stick: PadsShot.Stick) -> String {
        if case .drift = shown { return line.name }
        guard shown == .adjust, stick.card != .worn, stick.zone > 0 else { return "" }
        return (shot.grew ? gm("stickFix.itSettledALittleFurther") + " " : "") + shot.scope
    }

    /// Le bouton principal : en grand texte, il reste en bas de l'écran, et le reste défile.
    private func main(_ title: String, _ kind: KNButton.Kind = .primary, flat: Bool, _ go: @escaping () -> Void) -> some View {
        SheetButtons { big(title, kind, flat: flat, go).environment(\.knGate) { go in take(go) } }
    }

    private func big(_ title: String, _ kind: KNButton.Kind = .outline, flat: Bool, beside: Bool = false, _ go: @escaping () -> Void) -> some View {
        KNButton(title, kind: kind, height: flat ? 48 : 54, wide: true, tint: kind == .bare ? kn.accent : nil, action: go).padding(.top, (kind == .primary || beside ? (flat ? 8 : 26) : flat ? 8 : 12) * u)
    }

    @ViewBuilder private func buttons(_ side: PadSticks.Side, _ stick: PadsShot.Stick, _ flat: Bool, _ tight: Bool) -> some View {
        switch shown {
        case .list: EmptyView()
        case .drift:
            main(gm("stickFix.fixThisStick"), flat: flat) { act.measure(side) }
            big(gm("controllers.tryEveryButton"), flat: flat) { act.later() }
        case .measure: main(gm("common.cancel"), .bare, flat: flat) { act.cancel() }
        case .adjust where stick.card == .worn:
            main(gm("stickFix.measureAgain"), flat: flat) { act.measure(side) }
            big(gm("stickFix.done"), flat: flat) { act.cancel() }
        case .adjust:
            let other: PadSticks.Side = side == .left ? .right : .left
            if shot.both, !flat { big(stick.name(other), .bare, flat: tight) { act.adjust(other) } }
            RgCircleBar(zone: stick.zone, top: (flat ? 6 : tight ? 10 : 26) * u) { n in take { act.set(side, n) } }
            // Couché, les deux boutons sur une ligne : rien ne passe sous le bord.
            let pair = flat && !pins ? AnyLayout(HStackLayout(spacing: 8 * u)) : AnyLayout(VStackLayout(spacing: 0))
            pair {
                main(gm("stickFix.done"), flat: flat || tight) { act.cancel() }.frame(maxWidth: flat && !pins ? 120 * u : .infinity)
                if stick.zone > 0 { big(gm("stickFix.putItBackAsIt"), .bare, flat: flat, beside: flat) { act.reset(side) } } else { big(gm("stickFix.measureAnyway"), flat: flat, beside: flat) { act.measure(side) } }
            }
        }
    }
}

/// Le dessin penche avec la manette.
private struct RgLean: ViewModifier {
    let lean: CGSize?
    @Environment(\.accessibilityReduceMotion) private var reduce
    func body(content: Content) -> some View {
        content.rotationEffect(.degrees(reduce ? 0 : lean?.width ?? 0)).rotation3DEffect(.degrees(reduce ? 0 : lean?.height ?? 0), axis: (1, 0, 0))
    }
}

/// Une manette de la liste.
private struct RgPadTab: View {
    let number: Int
    let line: PadsShot.Line
    let on: Bool
    var wide = false
    let choose: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: choose, radius: 11 * u) { _ in
            HStack(spacing: 12 * u) {
                KNText(gm("controllers.p", ["x": "\(number)"]), .custom(14, weight: 640), maxLines: 1).frame(width: 34 * u, height: 34 * u)
                    .background { RoundedRectangle(cornerRadius: 8 * u, style: .circular).fill(kn.band) }
                VStack(alignment: .leading, spacing: 0) {
                    KNText(line.name, .strong(), maxLines: wide ? 2 : 1)
                    if !line.detail.isEmpty { KNText(line.detail, .custom(14, leading: 1.25), color: kn.muted, maxLines: wide ? 2 : 1) }
                }
            }
            .padding(.leading, 12 * u).padding(.trailing, 18 * u).padding(.vertical, (wide ? 9 : 0) * u).frame(maxWidth: wide ? .infinity : nil, minHeight: 58 * u, alignment: .leading)
            .background { let r = RoundedRectangle(cornerRadius: 11 * u, style: .circular); r.fill(kn.surface).overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 2 : 1) } }
        }
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// « Taille du cercle », ou « zone morte ».
private struct RgCircleBar: View {
    let zone: Int
    var top: CGFloat
    let set: (Int) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let shown = "\(zone)" + (LanguageChoice.effective == "fr" ? "\u{a0}%" : "%")
        VStack(alignment: .leading, spacing: 4 * u) {
            let (size, other) = (KNText(gm("stickFix.circleSize"), .custom(15, weight: 620), maxLines: 1), KNText(gm("stickFix.orDeadZone"), .custom(15), color: kn.muted, maxLines: 1))
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 0) { size; Spacer(minLength: 8 * u); other }
                VStack(alignment: .leading, spacing: 2 * u) { size; other }
            }
            HStack(spacing: 14 * u) {
                RgSlider(label: gm("stickFix.circleSize"), spoken: shown, value: Double(zone) / 40, step: 1.0 / 40) { v, _ in
                    let n = Int((v * 40).rounded())
                    if n != zone { set(n) }
                }
                KNText(shown, .custom(15, weight: 500, mono: true), maxLines: 1).frame(minWidth: 48 * u, alignment: .trailing)
            }
        }
        .padding(.top, top)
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

    private var name: String { stick.name(side) }

    var body: some View {
        let words = stick.words(side, heard: heard)
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 20 * u) {
                RgStickDial(stick: stick, name: name).frame(width: 172 * u, height: 172 * u)
                VStack(alignment: .leading, spacing: 6 * u) {
                    KNText(words.title, .custom(19, weight: 620, width: 106, leading: 1.15))
                    KNText(words.text, .custom(15, leading: 1.4), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading).accessibilityElement(children: .combine)
            }
            if stick.card == .plain { RgCircleBar(zone: stick.zone, top: 18 * u) { n in take { act.set(side, n) } }.disabled(!heard) }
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

    @ViewBuilder private var buttons: some View {
        let again = gm("stickFix.measureAgain")
        switch stick.card {
        case .measuring: KNButton(gm("common.cancel"), kind: .bare, size: .small) { take { act.cancel() } }
        case .worn: KNButton(again, size: .small) { take { act.measure(side) } }
        case .drifts: KNButton(gm("stickFix.fixThisStick"), kind: .primary, size: .small) { take { act.measure(side) } }
        case .plain where stick.zone > 0:
            KNButton(again, size: .small) { take { act.measure(side) } }
            KNButton(gm("stickFix.putItBackAsIt"), kind: .bare, size: .small, tint: kn.accent) { take { act.reset(side) } }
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
