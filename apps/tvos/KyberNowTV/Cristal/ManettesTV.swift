// Les manettes, à la télé (maquettes : scène « manettes ») : qui joue, dans
// quel ordre, et l'essai de chaque touche. À l'essai, la manette ne pilote plus
// l'app : on en sort en gardant Rond (ou B) appuyé, ou par Retour sur la
// télécommande.

import KyberKit
import SwiftUI

private func g(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.games(key, values) }

/// Une manette, telle que la page la montre.
struct TVPadFacts: Identifiable, Equatable {
    var id: UInt32
    var name: String
    var xbox = false
    var link = Ecran.games("controllers.bluetooth")
    var battery: Int?
    var rumbles = true
    /// 1 à 4 ; 0 : elle attend une place.
    var player = 1
    var buttons: Set<String> = TVPadFacts.playstation

    static let common: Set<String> = ["a", "b", "x", "y", "leftShoulder", "rightShoulder", "l2", "r2", "leftStick", "rightStick", "dpadUp", "dpadDown", "dpadLeft", "dpadRight", "start", "back", "guide"]
    static let playstation = common.union(["touchpad"])
}

/// Les manettes branchées, ou le mode d'emploi s'il n'y en a pas ; l'essai d'une manette prend toute la page.
struct TVPadsPage: View {
    let pads: [TVPadFacts]
    let motion: TVPadsMotion
    /// Elle a un capteur : penchée, le dessin la suit.
    var tilts = false
    var chosen: UInt32?
    var trying = false
    /// Essayées, dans cet essai.
    var seen: Set<String> = []
    var hdr: (() -> Void)?
    var shake = 0
    /// Un stick qui bouge tout seul : le montrer, le mesurer, le corriger.
    let sticks: TVSticks
    let pick: (UInt32) -> Void
    let start: () -> Void
    let buzz: () -> Void
    /// Faux : Retour n'a pas fermé la page.
    let close: () -> Bool
    /// La page part : elle ne réclame plus le focus, qui retourne d'où l'on venait.
    @State private var gone = false
    /// Revenu d'un essai : c'est là que le focus attend.
    @State private var tried = false
    @State private var back = "essai"
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    private var pad: TVPadFacts? { pads.first { $0.id == chosen } ?? pads.first }
    /// Redemandé le temps que la nouvelle vue soit là.
    private func stay(_ id: String) {
        Task { for _ in 0 ..< 6 { focus = id; try? await Task.sleep(for: .milliseconds(60)) } }
    }
    private var first: String { sticks.step != .list && pad != nil ? TVSticksPage.first(sticks) : trying ? "essai-zone" : pads.isEmpty ? "vide" : tried ? back : "pad-\(pad?.id ?? 0)" }

    var body: some View {
        ZStack(alignment: .topLeading) {
            kn.background
            if sticks.step != .list, let pad { TVSticksPage(sticks: sticks, pad: pad, focus: $focus) } else if trying, let pad { test(pad) } else if let pad { list(pad) } else { empty }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, first)
        .tvKeepsFocus($focus, gone ? nil : first)
        .onChange(of: trying) { _, on in tv.settles(); (tried, back) = (true, "essai"); focus = on ? "essai-zone" : "essai" }
        // La vue change, parfois toute seule (la mesure finie) : un appui déjà parti ne choisit rien.
        .onChange(of: sticks.step) { _, now in
            tv.settles()
            (tried, back) = (true, sticks.choice ? "sticks" : "essai")
            focus = now == .list ? back : TVSticksPage.first(sticks)
        }
        .onChange(of: sticks.drifts) { old, now in
            tv.settles()
            // La vue de droite a changé sous le focus : il reste sur le même bouton.
            if now != nil, old == nil, let at = focus, ["essai", "vibre"].contains(at) { stay(at) }
            // Le réglage du HDR n'est pas dans cette vue : son voisin.
            if now != nil, old == nil, focus == "hdr" { stay("essai") }
            // « Corriger ce stick » n'est plus là : le focus passe à son voisin.
            if old != nil, now == nil, sticks.step == .list, focus == "corriger" || focus == nil { focus = "essai" }
        }
        .onExitCommand { gone = close() }
        .onAppear {
            #if DEBUG
            if TVVitrine.on { tv.shown = sticks.step != .list ? TVSticksPage.first(sticks) : trying ? "" : pads.first.map { "pad-\($0.id)" } ?? "" }
            #endif
        }
        .accessibilityAddTraits(.isModal)
    }

    // MARK: La liste

    private func list(_ pad: TVPadFacts) -> some View {
        ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: 0) {
                KNText(g("controllers.controllers"), .title(64, tracking: -0.03), maxLines: 1)
                KNText(g("controllers.eachControllerIsAPlayer"), .body(28), color: kn.muted).padding(.top, 16).padding(.bottom, 34)
                VStack(spacing: 14) {
                    ForEach(1 ..< 5, id: \.self) { i in
                        if let p = pads.first(where: { $0.player == i }) { row(p, p.id == pad.id) } else { free(i) }
                    }
                }
                if let w = pads.first(where: { $0.player == 0 }) { waiting(w) }
                TVItem(title: Ecran.games("stickFix.adjustTheSticks"), id: "sticks", focus: $focus, look: .bar) { sticks.adjust() }.padding(.top, 18).padding(.leading, -24)
            }
            // Aussi haute que l'autre : « gauche », depuis les boutons du bas, y revient.
            .frame(width: 640, height: 920, alignment: .topLeading)
            // Chaque zone à sa taille : avec ses marges, celle de droite couvrirait celle de gauche.
            .focusSection()
            .defaultFocus($focus, "pad-\(pad.id)", priority: .userInitiated)
            .padding(.leading, 90).padding(.top, 84)

            if let side = sticks.drifts {
                TVStickDrift(sticks: sticks, side: side, pad: pad, motion: motion, focus: $focus, start: start, buzz: buzz)
                    .focusSection()
                    .defaultFocus($focus, "corriger", priority: .userInitiated)
                    .padding(.leading, 800).padding(.top, 84)
            } else { VStack(spacing: 0) {
                TVPadAlive(motion: motion, pad: pad)
                    .frame(width: 940)
                    .modifier(TVShake(animatableData: CGFloat(shake)))
                    .animation(reduce ? nil : .linear(duration: 0.7), value: shake)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                KNText(g(tilts ? "controllers.tiltTheControllerTheDrawing" : "controllers.pressTheButtonLightsUp"),
                       .body(28, leading: 1.45), color: kn.textSecond, wrap: .balance, align: .center)
                    .frame(maxWidth: 900).frame(minHeight: 82, alignment: .top)
                    .padding(.top, 10).padding(.bottom, 14)
                HStack(spacing: 18) {
                    TVItem(title: g("controllers.tryEveryButton"), id: "essai", focus: $focus, look: .primary, action: start)
                    if pad.rumbles {
                        TVItem(title: g("controllers.testRumble"), id: "vibre", focus: $focus, icon: .vibre, action: buzz)
                    } else {
                        KNText(g("controllers.thisControllerHasNoRumble"), .body(28), color: kn.muted, maxLines: 2).frame(maxWidth: 420, alignment: .leading)
                    }
                    if let hdr { TVItem(title: g("controllers.hdrCalibration"), id: "hdr", focus: $focus, icon: .ecran, look: .bar, action: hdr) }
                }
            }
            .frame(width: 1030, height: 920)
            .focusSection()
            .defaultFocus($focus, "essai", priority: .userInitiated)
            .padding(.leading, 800).padding(.top, 84) }
        }
    }

    private func row(_ p: TVPadFacts, _ taken: Bool) -> some View {
        TVPress(id: "pad-\(p.id)", focus: $focus, action: { pick(p.id) }) { on in
            let r = RoundedRectangle(cornerRadius: 16, style: .circular), ink = on ? KN.color(0x05070A) : kn.text
            HStack(spacing: 24) {
                seat(p.player, taken: true)
                VStack(alignment: .leading, spacing: 2) {
                    KNText(p.name, .custom(30, weight: 620, leading: 1.2), color: ink, maxLines: 1)
                    KNText(p.link, .custom(24, weight: 450), color: on ? KN.color(0x3E4B55) : kn.muted, maxLines: 1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if let b = p.battery { TVBattery(level: b, lit: on) }
            }
            .padding(.leading, 22).padding(.trailing, 28)
            .frame(height: 116)
            .background { if on { r.fill(KN.color(0xE3EDF0)) } else if taken { r.fill(kn.accent.opacity(0.09)) } }
            .overlay { if !on { r.strokeBorder(taken ? kn.accent : kn.lineStrong, lineWidth: taken ? 3 : 2) } }
            .environment(\.knTextShadowOff, on)
        }
        .accessibilityLabel(Text(verbatim: [g("controllers.p", ["x": "\(p.player)"]), p.name, p.link].joined(separator: ", ")))
        .accessibilityValue(Text(verbatim: p.battery.map { g("controllers.battery", ["x": "\($0)"]) } ?? ""))
        .accessibilityAddTraits(taken ? .isSelected : [])
    }

    private func free(_ i: Int) -> some View {
        HStack(spacing: 24) {
            seat(i, taken: false)
            VStack(alignment: .leading, spacing: 2) {
                KNText(g("controllers.freeSlot"), .custom(30, weight: 550, leading: 1.2), color: kn.muted, maxLines: 1)
                KNText(g("controllers.turnOnAControllerTo"), .custom(24, weight: 450), color: kn.muted, maxLines: 1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, 22).padding(.trailing, 28)
        .frame(height: 116)
        .overlay { RoundedRectangle(cornerRadius: 16, style: .circular).strokeBorder(kn.line, lineWidth: 2) }
        .accessibilityElement(children: .combine)
    }

    private func seat(_ i: Int, taken: Bool) -> some View {
        KNText(g("controllers.p", ["x": "\(i)"]), .custom(25, weight: taken ? 500 : 550, leading: 1, mono: true), color: taken ? .white : kn.muted, maxLines: 1)
            .environment(\.knTextShadowOff, true)
            .fixedSize()
            .frame(width: 66, height: 66)
            .background { KNCutShape(radius: 9, chamfer: 14).fill(taken ? kn.fill : kn.surface) }
    }

    private func waiting(_ p: TVPadFacts) -> some View {
        HStack(alignment: .top, spacing: 18) {
            KNIcon(.pad, side: 33, color: kn.warn)
            KNText("**" + g("controllers.isWaitingForASlot", ["n": p.name]) + "** " + g("controllers.fourPlayersAtMostIt"), .body(25, leading: 1.35), color: kn.textSecond, strong: kn.text)
        }
        .padding(.top, 22)
        .accessibilityElement(children: .combine)
    }

    // MARK: Aucune manette

    private var empty: some View {
        HStack(spacing: 70) {
            TVPadDrawing(xbox: false).frame(width: 940).opacity(0.42)
            VStack(alignment: .leading, spacing: 0) {
                KNText(g("controllers.noController"), .title(72, tracking: -0.03), maxLines: 2)
                KNText(g("controllers.turnOneOnOrPlug"), .body(32, leading: 1.45)).padding(.top, 20).padding(.bottom, 38)
                ForEach(["dualsenseHoldCreateAndPs", "xboxHoldThePairingButton"], id: \.self) { k in
                    VStack(alignment: .leading, spacing: 0) {
                        kn.line.frame(height: 2)
                        KNText(g("controllers.profiles.\(k)"), .custom(28, weight: 560, leading: 1.45)).padding(.vertical, 20)
                    }
                }
                kn.line.frame(height: 2).padding(.top, 4)
                KNText(g("controllers.profiles.whenItsLightFlashesFast"), .body(27, leading: 1.45), color: kn.muted).padding(.top, 16)
            }
            .frame(width: 710, alignment: .leading)
        }
        .padding(.leading, 90)
        .frame(width: 1920, height: 1080, alignment: .leading)
        // Rien à choisir : un élément invisible garde le focus, et Retour marche.
        .overlay { TVPress(id: "vide", focus: $focus, action: {}) { _ in Color.clear.frame(width: 1, height: 1) }.accessibilityHidden(true) }
        .accessibilityElement(children: .contain)
    }

    // MARK: L'essai

    private func test(_ pad: TVPadFacts) -> some View {
        let n = seen.intersection(pad.buttons).count
        return ZStack(alignment: .topLeading) {
            TVPadAlive(motion: motion, pad: pad, seen: seen, trails: true)
                .frame(width: 1080)
                .padding(.leading, 420).padding(.top, 201.5)
            HStack(alignment: .firstTextBaseline, spacing: 34) {
                KNText(pad.name, .title(50, tracking: -0.03), maxLines: 1).fixedSize()
                KNText(g("controllers.whileTryingTheButtonsNo"), .body(28), color: kn.muted, maxLines: 2).frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(width: 1740, alignment: .leading)
            .padding(.leading, 90).padding(.top, 64)

            TVPadFigures(motion: motion, pad: pad)

            HStack {
                KNText(n == pad.buttons.count ? g("controllers.everythingWorks") : g("controllers.ofButtonsTried", ["x": "\(n)", "y": "\(pad.buttons.count)"]), .custom(34, weight: 620), maxLines: 1)
                    .accessibilityAddTraits(.updatesFrequently)
                Spacer(minLength: 20)
                HStack(spacing: 18) {
                    ZStack {
                        Circle().stroke(kn.lineStrong, lineWidth: 4.9)
                        TVLeaving(motion: motion)
                    }
                    .padding(4.9).frame(width: 54, height: 54)
                    let words = g("controllers.holdToFinish", ["b": "§"]).components(separatedBy: "§")
                    HStack(spacing: 10) {
                        KNText((words.first ?? "").trimmingCharacters(in: .whitespaces), .body(28), color: kn.textSecond, maxLines: 1)
                        Circle().fill(kn.relief).overlay { Circle().strokeBorder(kn.lineStrong, lineWidth: 2) }
                            .overlay {
                                if pad.xbox { KNText("B", .custom(23, weight: 640, leading: 1), maxLines: 1).fixedSize() }
                                else { Circle().strokeBorder(kn.text, lineWidth: 3).frame(width: 20, height: 20) }
                            }
                            .frame(width: 46, height: 46)
                        KNText((words.dropFirst().first ?? "").trimmingCharacters(in: .whitespaces), .body(28), color: kn.textSecond, maxLines: 1)
                    }
                }
                .fixedSize()
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Text(verbatim: g("controllers.holdToFinish", ["b": pad.xbox ? "B" : "Rond"])))
            }
            .frame(width: 1740, height: 70)
            .padding(.leading, 90).padding(.top, 954)
            // La manette ne choisit rien pendant l'essai : un seul élément, muet, garde le focus.
            TVPress(id: "essai-zone", focus: $focus, action: {}) { _ in Color.clear.frame(width: 1, height: 1) }.accessibilityHidden(true)
        }
    }
}

/// Le dessin, qui vit.
private struct TVPadAlive: View {
    let motion: TVPadsMotion
    let pad: TVPadFacts
    var seen: Set<String> = []
    var trails = false
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        let l = motion.live[pad.id] ?? .init()
        TVPadDrawing(live: l, xbox: pad.xbox, seen: seen, trails: trails ? motion.trails : [[], []]).modifier(TVTilt(tilt: reduce ? nil : l.tilt))
    }
}

private struct TVLeaving: View {
    let motion: TVPadsMotion
    @Environment(\.kn) private var kn
    var body: some View { Circle().trim(from: 0, to: motion.leaving).stroke(kn.accent, lineWidth: 6.1).rotationEffect(.degrees(-90)) }
}

/// Les sticks et les gâchettes, en chiffres.
private struct TVPadFigures: View {
    let motion: TVPadsMotion
    let pad: TVPadFacts
    @Environment(\.kn) private var kn
    var body: some View {
        let l = motion.live[pad.id] ?? .init()
        ZStack(alignment: .topLeading) {
            figures(g("controllers.leftStick"), l.left, .leading).padding(.leading, 90).padding(.top, 610)
            figures(g("controllers.rightStick"), l.right, .trailing).padding(.leading, 1580).padding(.top, 610)
            trigger(pad.xbox ? "LT" : "L2", l.l2, .leading).padding(.leading, 90).padding(.top, 721)
            trigger(pad.xbox ? "RT" : "R2", l.r2, .trailing).padding(.leading, 1580).padding(.top, 721)
        }
    }

    private func figures(_ name: String, _ p: CGPoint, _ side: HorizontalAlignment) -> some View {
        func n(_ v: CGFloat) -> String { String(format: "%.2f", locale: Locale(identifier: LanguageChoice.effective), abs(v) < 0.005 ? 0 : v) }
        return VStack(alignment: side, spacing: 0) {
            KNText(name, .custom(25, weight: 560), color: kn.textSecond, maxLines: 1)
            KNText("x\u{a0}\(n(p.x))\u{a0}\u{a0}y\u{a0}\(n(-p.y))", .custom(25, tracking: -0.04, mono: true), maxLines: 1).fixedSize()
        }
        .frame(width: 250, alignment: side == .leading ? .leading : .trailing)
    }

    private func trigger(_ name: String, _ v: Double, _ side: HorizontalAlignment) -> some View {
        VStack(alignment: side, spacing: 12) {
            KNText(name, .custom(25, weight: 560), color: kn.textSecond, maxLines: 1)
            ZStack(alignment: side == .leading ? .leading : .trailing) {
                kn.line
                kn.accent.frame(width: 250 * v)
            }
            .frame(width: 250, height: 9)
            .clipShape(RoundedRectangle(cornerRadius: 4, style: .circular))
        }
        .frame(width: 250, alignment: side == .leading ? .leading : .trailing)
    }
}

/// La charge : une pile, puis son pour cent.
struct TVBattery: View {
    let level: Int
    var lit = false
    @Environment(\.kn) private var kn
    var body: some View {
        let ink = lit ? KN.color(0x05070A) : kn.text, low = level < 50
        HStack(spacing: 12) {
            RoundedRectangle(cornerRadius: 5, style: .circular).strokeBorder(ink, lineWidth: 2)
                .overlay(alignment: .leading) {
                    RoundedRectangle(cornerRadius: 1, style: .circular)
                        .fill(lit ? KN.color(low ? 0xA86A00 : 0x138A4E) : low ? kn.warn : kn.ok)
                        .frame(width: 38 * CGFloat(level) / 100).padding(4)
                }
                .frame(width: 46, height: 23)
            KNText("\(level)" + (LanguageChoice.effective == "fr" ? "\u{a0}%" : "%"), .custom(22, weight: 500, leading: 1, tracking: -0.03, mono: true), color: ink, maxLines: 1).fixedSize()
        }
        .accessibilityHidden(true)
    }
}

/// Penchée, la manette fait pencher son dessin.
private struct TVTilt: ViewModifier {
    let tilt: CGPoint?
    func body(content: Content) -> some View {
        content
            .rotation3DEffect(.degrees((tilt?.y ?? 0) * -13), axis: (1, 0, 0), perspective: 0.6)
            .rotation3DEffect(.degrees((tilt?.x ?? 0) * 15), axis: (0, 1, 0), perspective: 0.6)
    }
}

/// La vibration d'essai secoue le dessin.
private struct TVShake: GeometryEffect {
    var animatableData: CGFloat
    func effectValue(size: CGSize) -> ProjectionTransform {
        ProjectionTransform(CGAffineTransform(translationX: 7 * sin(animatableData * .pi * 16), y: 3 * sin(animatableData * .pi * 22)))
    }
}

// MARK: - Dans l'app

struct GamepadsView: View {
    var inSession = false
    var onClose: (() -> Void)?
    /// Pas observé : il publie l'état des touches trente fois par seconde, et seul le dessin en a besoin.
    private let bridge = GamepadBridge.shared
    @State private var plugged = GamepadBridge.shared.pads
    @EnvironmentObject private var app: AppModel
    @State private var chosen: UInt32?
    @State private var trying = false
    @State private var seen: Set<String> = []
    @State private var held: Date?
    @State private var motion = TVPadsMotion()
    @State private var sticks = TVSticks()
    @State private var tilts: Set<UInt32> = []
    @State private var shake = 0
    @State private var left: Date?
    /// Le dernier appui sur Rond (ou B), de n'importe quelle manette.
    @State private var circle: Date?

    private var pads: [TVPadFacts] {
        #if DEBUG
        // Démonstration, sans manette : les deux des maquettes ; `-demoPads 0` : aucune.
        if app.store.demo {
            return UserDefaults.standard.string(forKey: "demoPads") == "0" ? [] : [TVPadFacts(id: 9001, name: "DualSense", battery: 82, player: 1), TVPadFacts(id: 9002, name: "Xbox", xbox: true, battery: 47, player: 2, buttons: TVPadFacts.common)]
        }
        #endif
        let guide = Preferences.shared.guideButton == .game
        return plugged.map { p in
            TVPadFacts(id: p.id, name: p.name, xbox: p.kind != .playstation, battery: p.battery.map { Int(($0 * 100).rounded()) }, rumbles: p.rumbles, player: p.player,
                       buttons: guide ? p.buttons : p.buttons.subtracting(["guide"]))
        }
    }
    private var pad: TVPadFacts? { let all = pads; return all.first { $0.id == chosen } ?? all.first { $0.player > 0 } ?? all.first }

    var body: some View {
        let all = pads
        TVPadsPage(pads: all, motion: motion, tilts: pad.map { tilts.contains($0.id) } ?? false, chosen: pad?.id, trying: trying, seen: seen,
                   hdr: inSession || onClose != nil || !app.screenHDR ? nil : { app.showCalibration(from: .gamepads) }, shake: shake, sticks: sticks,
                   pick: { chosen = $0 }, start: start, buzz: buzz, close: back)
            .knTheme(.spectre, alwaysDark: true)
            .onAppear { bridge.monitoring = true }
            .onDisappear { bridge.monitoring = false; sticks.close() }
            .onChange(of: pad?.id, initial: true) { _, id in sticks.proposes = !inSession && onClose == nil; sticks.open(id) }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.willResignActiveNotification)) { _ in sticks.leaveApp() }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)) { _ in sticks.backToApp() }
            .task { await listen() }
            .onReceive(bridge.$pads) { plugged = $0 }
            .onReceive(bridge.$live) { now in
                motion.live = now.mapValues(TVPadLive.init)
                if trying, now.values.contains(where: { $0.pressed.contains("b") }) { circle = Date() }
                let t = Set(now.filter { $0.value.tilt != nil }.keys)
                if t != tilts { tilts = t }
                if let id = pad?.id, let l = motion.live[id] { follow(l) }
            }
            // Sa manette s'est éteinte : l'essai n'a plus rien à montrer.
            .onChange(of: pad?.id) { old, now in if trying, old != now { finish() } }
            .task(id: held) { await leave() }
    }

    private func start() {
        (seen, held) = ([], nil)
        (motion.trails, motion.leaving) = ([[], []], 0)
        chosen = pad?.id
        trying = true
    }
    private func finish() {
        (trying, held, left, motion.leaving) = (false, nil, Date(), 0)
    }
    private func buzz() {
        guard let pad else { return }
        bridge.testRumble(pad.id)
        shake += 1
    }

    /// À chaque image, même quand rien ne bouge : un stick immobile se mesure aussi.
    private func listen() async {
        #if DEBUG
        let demo = demoStick
        #endif
        while !Task.isCancelled {
            if !trying, let id = pad?.id {
                #if DEBUG
                if let demo { sticks.tick(demo()) } else if let l = bridge.live[id], l.heard { sticks.tick(l.raw) }
                #else
                if let l = bridge.live[id], l.heard { sticks.tick(l.raw) }
                #endif
            }
            do { try await Task.sleep(for: .milliseconds(33)) } catch { return }
        }
    }

    #if DEBUG
    /// Démonstration : `-demoStick 16`, le stick gauche au repos à 16 % du centre, sur une manette sans réglage gardé.
    /// `-demoStick 16 -demoPush YES` : poussé à fond une seconde sur trois, pour essayer le réglage.
    private var demoStick: (() -> PadSticks.Raw)? {
        guard app.store.demo, let n = UserDefaults.standard.string(forKey: "demoStick").flatMap(Double.init) else { return nil }
        for p in pads { PadSticks.demo(p.id, name: p.name) }
        let start = Date(), pushes = UserDefaults.standard.bool(forKey: "demoPush")
        // Arrivé d'un coup, comme ramené par son ressort, puis immobile.
        return { [sticks] in
            if pushes, sticks.step == .adjust { return PadSticks.Raw(left: Int(Date().timeIntervalSince(start)) % 3 == 0 ? CGPoint(x: 1, y: 0) : .zero, right: .zero) }
            return PadSticks.Raw(left: Date().timeIntervalSince(start) < 0.4 ? CGPoint(x: 0.9, y: 0) : CGPoint(x: n / 100, y: 0), right: .zero)
        }
    }
    #endif

    /// Retour. À l'essai, Rond arrive aussi par là : seule la télécommande en sort d'un appui.
    private func back() -> Bool {
        if sticks.step != .list { sticks.finish(); return false }
        if trying {
            // Bref, il est déjà relâché quand son « Retour » arrive.
            if bridge.live.values.contains(where: { $0.pressed.contains("b") }) || circle.map({ Date().timeIntervalSince($0) < 0.6 }) == true { return false }
            finish()
            return false
        }
        // La touche tenue pour finir l'essai ne ferme pas la page en plus.
        if let left, Date().timeIntervalSince(left) < 0.6 { return false }
        if let onClose { onClose() } else { app.screen = app.gamepadsReturn }
        return true
    }

    private func follow(_ l: TVPadLive) {
        guard trying else { return }
        var now = l.held
        if l.l2 > 0.9 { now.insert("l2") }
        if l.r2 > 0.9 { now.insert("r2") }
        if !now.isSubset(of: seen) { seen.formUnion(now) }
        for (i, p) in [l.left, l.right].enumerated() { motion.trails[i] = Array((motion.trails[i] + [p]).suffix(46)) }
        if l.held.contains("b") { if held == nil { held = Date() } } else if held != nil { (held, motion.leaving) = (nil, 0) }
    }

    private func leave() async {
        guard let held else { return }
        while !Task.isCancelled {
            motion.leaving = min(1, Date().timeIntervalSince(held))
            if motion.leaving >= 1 { return finish() }
            try? await Task.sleep(for: .milliseconds(33))
        }
    }
}
