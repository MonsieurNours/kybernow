// Une partie sur une console : la stèle et ses étapes, puis la barre et les
// panneaux d'une session d'ordinateur, avec ce qui a du sens pour une console
// (docs/link-ui.md, « Consoles PlayStation »). La barre ouverte, la console ne
// reçoit rien ; à la manette, la croix y choisit.

#if os(macOS)
import AppKit
#endif
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

#if os(macOS)
/// La couche SwiftUI de la partie : elle ne prend que ce qui est à elle, le
/// reste va à la vue du clavier et de la souris.
final class PlayStationChromeView: NSHostingView<PlayStationChrome> {
    weak var session: PlayStationSession?

    override func hitTest(_ point: NSPoint) -> NSView? {
        guard let session else { return nil }
        if session.phase != .streaming || session.shortcuts != nil { return super.hitTest(point) }
        guard session.barVisible else { return nil }
        // Un panneau ouvert : un clic à côté le referme.
        if session.panel != nil { return super.hitTest(point) }
        let local = convert(point, from: superview)
        let spot = CGPoint(x: local.x, y: isFlipped ? local.y : bounds.height - local.y)
        return spot.y < session.barHeight ? super.hitTest(point) : nil
    }
}

struct PlayStationChrome: View {
    @ObservedObject var session: PlayStationSession
    @ObservedObject var store: PlayStationStore
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack(alignment: .top) {
            StageContent(page: session.stagePage, kind: .console, tint: .rubis, overPicture: session.stageHasPicture, title: !session.isFullScreen)
                .environment(\.colorScheme, session.stageDark ? .dark : .light)
                .preference(key: StagePageKey.self, value: session.stagePage.id)
            if session.phase == .streaming {
                ConsoleDesk(session: session, store: store)
                notice.frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, 16).allowsHitTesting(false)
                if let sheet = session.shortcuts { ShortcutsOverlay(sheet: sheet, close: session.closeShortcuts) }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .ignoresSafeArea()
        .onPreferenceChange(StagePageKey.self) { session.pageShown = $0 }
        .onPreferenceChange(SessionBarRectKey.self) { if $0 != .zero { session.barRect = $0 } }
        .environment(\.kn, KNPalette(dark: true, tint: .rubis))
        // Sur la vidéo, aucun geste ne se redessine à la cadence de l'écran.
        .environment(\.knPainted, session.tracing)
        .environment(\.knCalm, session.phase == .streaming && session.hasPlay)
        .environment(\.knStill, session.stillOnVideo)
        .environment(\.knDeck, session.padMode ? session.deck : nil)
        .animation(.easeOut(duration: 0.2), value: session.shortcuts != nil)
        .animation(.easeOut(duration: 0.2), value: session.notice)
        .preferredColorScheme(.dark)
    }

    /// Un seul avis en bas de l'image ; le clavier de la console l'emporte.
    @ViewBuilder private var notice: some View {
        if let n = session.notice {
            Group {
                switch n {
                case .stuck: SessionNotice(icon: .alerte, text: LinkText.screenStuck)
                case .protected: SessionNotice(icon: .oeilnon, text: t("playstation.theConsoleCantStreamWhat"))
                case .keyboard: SessionNotice(icon: .sessionClavier, text: t("playstation.typeYourTextReturnTo"))
                case .cut: SessionNotice(icon: .ecran, text: UpscaleRule.cutNotice)
                case let .shortcuts(r): ShortcutsReminderToast(reminder: r)
                case .pad: SessionNotice(combo: "L1 + R1 + Options + Create", text: t("common.theControllerGoesBackTo"))
                case .release: SessionNotice(icon: .souris2, text: PSText.releaseMouse)
                case .click: SessionNotice(icon: .souris2, text: t("playstation.clickThePictureToPlay"))
                }
            }
            .transition(.opacity)
        }
    }
}

enum ConsoleNotice: Equatable { case stuck, protected, keyboard, cut, shortcuts(ShortcutReminder), pad, release, click }

// MARK: - Le bloc et ses pages

extension PlayStationSession {
    var stagePage: StagePage {
        switch phase {
        case .streaming: return .none
        case .connecting:
            // Reprise après une coupure : l'image reste, la barre le dit.
            return revealed || enteringPicture ? .none : .steps(ConnectionSteps(title: console.name, source: .live(steps), left: !leftFullScreen ? nil : .init(text: LinkText.leftFullScreen) { [weak self] in self?.toggleFullScreen() }) { [weak self] in self?.close() })
        case let .ended(text):
            guard let text else { return .none }
            let home = SessionProblem.backHome(true) { [weak self] in self?.close() }
            return .problem(SessionProblem(name: console.name, title: t("playstation.theGameStopped"), lead: text,
                                           actions: [HomeAction(id: "again", title: t("playstation.tryAgain"), kind: .primary) { [weak self] in self?.again() }, home]))
        }
    }

    var notice: ConsoleNotice? {
        guard phase == .streaming else { return nil }
        if stuck { return .stuck }
        if cantDisplay { return .protected }
        if consoleKeyboard { return .keyboard }
        if shortcuts != nil { return nil }
        if upscaleCut { return .cut }
        if padMode, barVisible { return .pad }
        if let shortcutsReminder { return .shortcuts(shortcutsReminder) }
        if showReleaseHint { return .release }
        // Une manette branchée l'emporte sur le clavier et la souris.
        return mouseCaptured || padConnected || barVisible ? nil : .click
    }
}

// MARK: - La barre et ses panneaux

private struct ConsoleDesk: View {
    @ObservedObject var session: PlayStationSession
    @ObservedObject var store: PlayStationStore
    @State private var frames: [SessionBarPart: CGRect] = [:]
    @State private var shown: SessionBarPart?
    @State private var back = false
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        GeometryReader { g in
            let high = g.size.height - 78
            ZStack(alignment: .top) {
                if session.panel == nil { Color.clear } else { Color.clear.contentShape(Rectangle()).onTapGesture { session.setBar(false) }.accessibilityHidden(true) }
                KNSurface(shown: session.barVisible, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session) { bar.environment(\.sessionStill, session.panel == .state) }.frame(maxWidth: .infinity)
                if let part = session.panel ?? shown, let from = frames[part] {
                    SessionPanelPlace(from: from, column: nil, bar: (frames[.end]?.maxX ?? 0) + 3 - (frames[.computer]?.minX ?? 0)) {
                        KNSurface(shown: session.panel != nil, from: from, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session, gone: { shown = nil }) {
                            KNPage(id: part, back: back) { panel($0, high) }
                                .environment(\.panelBare, true).modifier(PanelGlass()).environment(\.knDeckLayer, 1).environment(\.sessionFlat, part == .state)
                        }
                    }
                    .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: KN.Motion.swapDuration / 1000), value: part)
                }
                if session.pinned, session.panel != .state {
                    PinnedFigures(items: session.pinnedItems).environment(\.sessionFlat, true).padding(12).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing).allowsHitTesting(false)
                }
            }
        }
        .coordinateSpace(.named(SessionBoardSpace.name))
        .onPreferenceChange(SessionPartFrames.self) { new in if !new.isEmpty { frames = new } }
        .onChange(of: session.panel) { old, p in
            if let old, let p { back = p.rank < old.rank }
            if let p { shown = p }
        }
        .ignoresSafeArea()
    }

    private var bar: some View {
        SessionBarView(facts: session.barFacts(custom: store.isCustom(session.console)), slot: { part, label in
            Button { press(part) } label: { label }.buttonStyle(.plain).knDeckTarget(radius: 7, gap: -4) { press(part) }.allowsHitTesting(part != .computer).knHelp(help(part))
        }, open: session.panel)
        .background(GeometryReader { g in Color.clear.preference(key: SessionBarRectKey.self, value: g.frame(in: SessionChrome.space)) })
        .padding(.horizontal, 8)
    }

    private func help(_ p: SessionBarPart) -> String {
        switch p {
        case .state: t("statistics.statistics") + " (⌃⌥⌘S)"
        case .mouse: t(session.mouseCaptured ? "playstation.releaseTheMouse" : "playstation.captureTheMouse") + " (⌃⌥⌘M)"
        case .fullScreen: t(session.isFullScreen ? "plein.exitFullScreen" : "common.fullScreen") + " (⌃⌥⌘F)"
        case .rest: t("playstation.putTheConsoleInRest")
        case .end: t("common.disconnect") + " (⌃⌥⌘D)"
        default: ""
        }
    }

    private func press(_ p: SessionBarPart) {
        switch p {
        case .mouse: session.toggleMouse()
        case .fullScreen: session.panel = nil; session.toggleFullScreen()
        case .rest: session.goToRest()
        case .end: session.close()
        default: session.panel = session.panel == p ? nil : p
        }
    }

    @ViewBuilder private func panel(_ p: SessionBarPart, _ high: CGFloat) -> some View {
        let close = { session.panel = nil }
        switch p {
        case .picture: ConsolePicture(session: session, store: store, maxHeight: high, close: close)
        case .sound:
            SessionPanel(title: t("group.sound"), maxHeight: high, close: close) {
                PanelRow(name: t("common.muteHere"), ruled: false) { PanelSwitch(label: t("common.muteHere"), on: session.muted) { _ in session.toggleMute() } }
            }
        case .controls: ConsoleControls(session: session, store: store, maxHeight: high, close: close)
        case .state: ConsoleFigures(session: session, maxHeight: high, close: close)
        default: EmptyView()
        }
    }
}

extension PlayStationSession {
    func barFacts(custom: Bool) -> SessionBarFacts {
        let codec = stats.map { $0.hevc ? "H.265" : "H.264" } ?? (console.hasHDR ? "H.265" : "H.264"), lost = phase == .connecting
        return SessionBarFacts(
            name: console.name, place: path.viaRelay ? t("common.viaTheRelay") : [console.model, account].compactMap { $0 }.joined(separator: " · "),
            link: lost ? .lost : .ok, state: t(lost ? "state.reconnecting" : "state.smooth"), latency: stats.map { t("common.fps", ["n": "\(Int($0.fps.rounded()))"]) } ?? "–",
            picture: t(custom ? "profile.custom" : "profile.auto") + " · " + codec, sound: t(muted ? "common.soundOff" : "channels.stereo"), muted: muted,
            controls: t(padConnected ? "playstation.dualsense" : "playstation.keyboardAndMouse"),
            fullScreen: t(isFullScreen ? "plein.exitFullScreen" : "common.fullScreen"), end: t("common.disconnect"),
            stele: true, mouse: padConnected ? nil : .init(on: mouseCaptured, help: t(mouseCaptured ? "playstation.releaseTheMouse" : "playstation.captureTheMouse")),
            rest: t("playstation.putTheConsoleInRest"))
    }
}
#endif

extension PlayStationSession {
    /// Ce qu'on reçoit : « 1920 × 1080 », « 60 i/s », « H.265 », « HDR ».
    var received: [String] {
        guard let s = stats, s.width > 0 else { return [] }
        return [LinkFormat.dims(s.width, s.height), t("common.fps", ["n": "\(Int(s.fps.rounded()))"]), s.hevc ? "H.265" : "H.264"] + (s.hdr ? ["HDR"] : [])
    }

    var pinnedItems: [String] { received + (stats.map { [t("common.mbitS", ["n": FiguresPanel.number($0.mbps)])] } ?? []) }
}

struct ConsolePicture: View {
    @ObservedObject var session: PlayStationSession
    @ObservedObject var store: PlayStationStore
    let maxHeight: CGFloat
    let close: () -> Void
    @Environment(\.knUnit) private var u

    private var s: PSSettings { store.settings(session.console) }
    private func update(_ change: (inout PSSettings) -> Void) { var v = s; change(&v); store.setSettings(v, for: session.console) }
    private func choice<T: Hashable>(_ label: String, _ o: [(T, String)], _ now: T, wide: Bool = false, _ set: @escaping (T) -> Void) -> some View {
        PanelChoice(label: label, options: o.map { .init(id: $0.0, title: $0.1) }, selection: now, wide: wide, pick: set)
    }

    var body: some View {
        #if os(tvOS)
        // Vu de loin : ce qu'on reçoit est sous le titre, et chaque choix dit ce qu'il fait.
        let under: String? = session.received.isEmpty ? nil : session.received.joined(separator: " · "), what: String? = t("upscaling.fromToThisScreens", ["n": session.received.first ?? LinkFormat.dims(1920, 1080), "m": LinkFormat.dims(TVDisplay.native.width, TVDisplay.native.height)])
        #else
        let under: String? = nil, what: String? = nil
        #endif
        SessionPanel(title: t("group.picture"), under: under, maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                PartTitle(gm("settings.appliesRightAway"), .vite)
                let stopped = session.upscaleStopped, shown = s.upscales && !stopped
                PanelRow(name: t("common.upscaleThePictureToThe"), help: s.upscaleHeld ?? (s.upscales && stopped ? UpscaleRule.cutHelp : what), warns: s.upscaleHeld != nil && UpscaleRule.isCut("console") || s.upscales && stopped, ruled: false) {
                    PanelSwitch(label: t("common.upscaleThePictureToThe"), on: shown) { v in
                        update { $0.upscale = v }
                        if v, stopped { session.upscaleAgain(s.upscaleSettings) }
                    }
                }
                if shown {
                    #if os(tvOS)
                    PanelDial(name: t("common.sharpness"), spoken: PSText.percent(s.sharpness), value: Double(s.sharpness) / 100) { v, done in if done { update { $0.sharpness = Int((v * 20).rounded()) * 5 } } }
                    #else
                    PanelStack(name: t("common.sharpness") + " · " + PSText.percent(s.sharpness), ruled: false) {
                        PanelSlider(label: t("common.sharpness"), spoken: PSText.percent(s.sharpness), value: Double(s.sharpness) / 100) { v, done in if done { update { $0.sharpness = Int((v * 20).rounded()) * 5 } } }
                    }
                    #endif
                }
                PartTitle(t("playstation.fromTheNextGame"), .update).padding(.top, far ? 0 : 15 * u)
                PanelStack(name: t("common.resolution"), ruled: false) { choice(t("common.resolution"), PSSettings.resolutions.map { ($0, PSSettings.resolutionLabel($0)) }, s.resolution, wide: true) { v in update { $0.resolution = v } } }
                PanelRow(name: t("common.framesPerSecond")) { choice(t("common.framesPerSecond"), [(60, "60"), (30, "30")], s.fps == 30 ? 30 : 60) { v in update { $0.fps = v } }.fixedSize() }
                PanelRow(name: t("common.videoFormat"), help: session.console.hasHDR ? nil : t("playstation.264")) {
                    if session.console.hasHDR { choice(t("common.videoFormat"), PSSettings.codecs.map { ($0, $0 == "h264" ? "H.264" : $0 == "h265" ? "H.265" : t("format.auto")) }, s.codec) { v in update { $0.codec = v } }.fixedSize() }
                }
                #if !os(tvOS)
                ReceivedBox(items: session.received).padding(.top, 15 * u)
                #endif
            }
        }
    }
}

#if os(tvOS)
/// Un panneau de la télé, lu de loin.
private let far = true
#else
private let far = false
#endif

private struct PartTitle: View {
    let text: String
    let icon: KN.Icon
    @Environment(\.knUnit) private var u
    init(_ text: String, _ icon: KN.Icon) { (self.text, self.icon) = (text, icon) }
    var body: some View {
        HStack(spacing: 7.5 * u) { KNIcon(icon, side: 17.2 * u, color: SessionInk.quiet); KNText(text, far ? .custom(13.5, weight: 560, width: 112, leading: 1.06) : .part, color: SessionInk.quiet, maxLines: 1) }.padding(.bottom, 4.5 * u).accessibilityAddTraits(.isHeader)
    }
}

struct ConsoleControls: View {
    @ObservedObject var session: PlayStationSession
    @ObservedObject var store: PlayStationStore
    let maxHeight: CGFloat
    let close: () -> Void
    @Environment(\.knUnit) private var u

    var body: some View {
        let s = store.settings(session.console)
        SessionPanel(title: t("group.controls"), maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                if session.padConnected {
                    KNText(t("playstation.dualsense"), .part).padding(.bottom, 4.5 * u).accessibilityAddTraits(.isHeader)
                    strength(gm("settings.rumble"), s.rumble, ruled: false) { v in var n = s; n.rumble = v; store.setSettings(n, for: session.console) }
                    strength(gm("settings.adaptiveTriggers"), s.triggers) { v in var n = s; n.triggers = v; store.setSettings(n, for: session.console) }
                    #if os(macOS)
                    // iOS ne donne pas la carte son de la DualSense.
                    KNText(t("playstation.hdHapticsGoThroughThe"), .rowHelp, color: SessionInk.quiet).padding(.top, 6 * u)
                    #elseif os(tvOS)
                    KNText(PSTVText.controllerHelp, .rowHelp, color: SessionInk.quiet).padding(.top, 6 * u)
                    #endif
                }
                #if os(macOS)
                if !session.padConnected {
                    KNText(t("playstation.theKeyboardAndMouseStand"), .panelText, color: SessionInk.quiet).padding(.bottom, 6 * u)
                    PanelRow(name: t("playstation.mouse"), help: t("playstation.capturedItTurnsTheCamera"), ruled: false) {
                        PanelButton(title: t(session.mouseCaptured ? "playstation.releaseTheMouse" : "playstation.captureTheMouse")) { session.toggleMouse() }
                    }
                }
                #endif
                HStack(spacing: 7.5 * u) {
                    #if os(iOS)
                    if DeviceDisplay.isPad { PanelButton(title: t("playstation.setUpTheKeys"), icon: .sessionClavier) { session.openConsoleSettings(.controls) } }
                    if session.shortcutsReachable { PanelButton(title: Shortcuts.texts(.settings(.ios)).entry, icon: .aide, kind: .bare) { session.toggleShortcuts() } }
                    #elseif os(tvOS)
                    VStack(alignment: .leading, spacing: 7.5 * u) {
                        HStack(spacing: 7.5 * u) {
                            PanelButton(title: t("common.shortcuts"), icon: .aide) { session.sheet = .shortcuts }
                            PanelButton(title: gm("settings.tryTheController"), icon: .pad) { session.sheet = .pads }
                        }
                        PanelButton(title: gm("common.consoleSettings"), icon: .reglages) { session.sheet = .settings }
                    }
                    #else
                    PanelButton(title: t("playstation.setUpTheKeys"), icon: .sessionClavier) { session.openConsoleSettings(session.padConnected ? .pad : .controls) }
                    PanelButton(title: Shortcuts.texts(.settings(.mac)).entry, icon: .aide, kind: .bare) { session.toggleShortcuts() }
                    #endif
                }
                .padding(.top, 15 * u)
            }
        }
    }

    private func strength(_ name: String, _ value: Int, ruled: Bool = true, _ set: @escaping (Int) -> Void) -> some View {
        #if os(tvOS)
        PanelDial(name: name, ruled: ruled, spoken: PSText.percent(value), value: Double(value) / 100, step: 0.1) { v, done in if done { set(Int((v * 10).rounded()) * 10) } }
        #else
        PanelStack(name: name + " · " + PSText.percent(value), ruled: ruled) { PanelSlider(label: name, spoken: PSText.percent(value), value: Double(value) / 100, step: 0.1) { v, done in if done { set(Int((v * 10).rounded()) * 10) } } }
        #endif
    }
}

struct ConsoleFigures: View {
    @ObservedObject var session: PlayStationSession
    let maxHeight: CGFloat
    let close: () -> Void
    @Environment(\.knUnit) private var u

    var body: some View {
        SessionPanel(title: t("statistics.statistics"), maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                FigureCurve(curve: .init(name: t("statistics.bitrate"), values: session.rates, guide: Double(session.stats?.targetKbps ?? 0) / 1000, guideName: t("statistics.targetBitrate")) { t("common.mbitS", ["n": FiguresPanel.number($0)]) })
                VStack(spacing: 5.5 * u) { ForEach(rows, id: \.0) { name, value in
                    HStack(alignment: .firstTextBaseline, spacing: 16.5 * u) { KNText(name, .custom(13.8, leading: 1.35), color: SessionInk.quiet, maxLines: 1).fixedSize(); KNText(value, .custom(13.8, leading: 1.35), align: .trailing).frame(maxWidth: .infinity, alignment: .trailing) }.accessibilityElement(children: .combine)
                } }
                .padding(.top, (far ? 19 : 15) * u)
                PanelRow(name: t("statistics.keepOnScreen")) { PanelSwitch(label: t("statistics.keepOnScreen"), on: session.pinned) { session.pinned = $0 } }.padding(.top, (far ? 11.7 : 9) * u)
            }
        }
    }

    private var rows: [(String, String)] {
        guard let s = session.stats else { return [] }
        return [(t("playstation.received"), t("common.fps", ["n": "\(Int(s.fps.rounded()))"]) + " · " + t("common.mbitS", ["n": FiguresPanel.number(s.mbps)])),
                (t("group.picture"), [LinkFormat.dims(s.width, s.height), t("common.fps", ["n": "\(session.requestedFps)"]), s.hevc ? "H.265" : "H.264"].joined(separator: " · ") + (s.hdr ? " · HDR" : "")),
                (t("playstation.requestedBitrate"), t("common.mbitS", ["n": "\(s.targetKbps / 1000)"])),
                (t("statistics.connection"), t(session.path.viaRelay ? "common.viaTheRelay" : "common.direct")),
                (t("statistics.lostFrames"), "\(session.lostTotal)"), (t("playstation.repairedFrames"), "\(session.repairedTotal)")]
    }
}

#if DEBUG && os(macOS)
extension PlayStationStore {
    /// `essai-geste.sh console …` : une partie de démonstration, conduite de l'extérieur.
    func trial(_ words: [String], _ app: AppModel) {
        let s = sessions.values.first
        switch words.first {
        case "jouer": if let c = consoles.first { status(c) == .standby ? wakeAndPlay(c, app: app) : play(c, app: app) }
        case "barre": s?.setBar(words.last != "non", pad: words.last == "manette")
        case "panneau": s?.setBar(true); s?.panel = words.last.flatMap(SessionBarPart.init(rawValue:))
        case "fin": s?.close()
        case "veille": s?.goToRest()
        case "raccourcis": s?.toggleShortcuts()
        case "touche": s?.trialPad(words.last ?? "")
        case "mesures": s?.pinned.toggle()
        default: break
        }
    }
}
#endif

// MARK: - La fin

/// La partie finie, à l'accueil.
struct ConsoleEnd: Equatable {
    let console: UUID
    /// La console se met en veille.
    var rests = false
}

struct ConsoleEndColumn: View {
    let end: ConsoleEnd
    let again: () -> Void
    let home: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ComputerName(gm("common.gameEnded"), size: 58, width: 704).padding(.bottom, 12 * u)
            KNText(gm(end.rests ? "common.theConsoleIsGoingInto" : "common.theConsoleStaysOn"), .body(), color: kn.muted)
            HStack(spacing: 10 * u) {
                KNButton(gm(end.rests ? "common.wakeAndPlay" : "common.resumeTheGame"), kind: .primary, size: .large, action: again).keyboardShortcut(.defaultAction)
                KNButton(gm("common.backToHome"), size: .large, action: home)
            }
            .fixedSize().padding(.top, 22 * u)
        }
    }
}
