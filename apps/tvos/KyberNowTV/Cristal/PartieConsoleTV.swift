// Une partie sur une console PlayStation, à la télé (docs/link-ui.md, « Consoles
// PlayStation » ; maquettes : `session.tele.console.*`) : la même scène qu'une
// session d'ordinateur. La stèle s'ouvre sur l'image, le menu est la même barre,
// en bas, et ses panneaux ; menu fermé et sans avis, l'image est seule.

import GameController
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

/// La combinaison d'une DualSense.
private let combo = "L1 + R1 + Options + Create"

struct ConsoleSessionView: View {
    @ObservedObject var session: PlayStationSession
    @EnvironmentObject private var playstation: PlayStationStore
    @EnvironmentObject private var pads: GamepadBridge

    var body: some View {
        ZStack {
            Color.black
            SessionStage(view: session.streamView, gameOnly: session.phase == .streaming && session.revealed && !session.menuOpen, scale: 1, corner: 0)
                .frame(width: 1920, height: 1080)
            if showsBoard { TVConsoleBoard(session: session, store: playstation) }
        }
        .frame(width: 1920, height: 1080)
        .ignoresSafeArea()
        .onExitCommand { session.exitCommand() }
        .fullScreenCover(isPresented: Binding(get: { session.sheet == .pads || session.sheet == .settings }, set: { if !$0 { session.sheet = nil } })) {
            switch session.sheet {
            case .pads?: GamepadsView(inSession: true) { session.sheet = nil }.environmentObject(pads)
            case .settings?: TVConsoleSettings(consoleID: session.console.id) { session.sheet = nil }.environmentObject(playstation).background { KN.color(0x05070A).ignoresSafeArea() }
            default: EmptyView()
            }
        }
    }

    /// Rien au-dessus de l'image quand il n'y a rien à dire.
    private var showsBoard: Bool {
        guard session.revealed else { return false }
        if case .ended(.some) = session.phase { return true }
        return session.menuOpen || session.boardLingers || session.pinned || session.cantDisplay || session.noticeShown(pads.notice) != nil || session.phase == .connecting
    }
}

private struct TVConsoleBoard: View {
    @ObservedObject var session: PlayStationSession
    @ObservedObject var store: PlayStationStore
    @EnvironmentObject private var pads: GamepadBridge
    @Environment(\.dynamicTypeSize) private var type
    @State private var gate = ListGate()
    /// Le dernier avis : dessiné pendant qu'il se retire.
    @State private var last: NoticeFacts?
    @State private var back: TVMenuReturn?

    var body: some View {
        let scale = type.tvScale
        ZStack(alignment: .topLeading) {
            if session.cantDisplay, session.phase == .streaming { TVConsoleWall() }
            if session.menuOpen || session.boardLingers { menu }
            notice
            if session.pinned, session.phase == .streaming, !(session.menuOpen && session.panel == .state) {
                PinnedFigures(items: session.pinnedItems).environment(\.sessionFlat, true).padding(44)
                    .frame(width: 1920, height: 1080, alignment: session.menuOpen ? .topTrailing : .bottomTrailing).allowsHitTesting(false)
            }
            if case let .ended(text?) = session.phase { stopped(text) }
            if session.sheet == .shortcuts, let sheet = Shortcuts.sheet(session.shortcutsContext) {
                KNSurface(shown: true, space: SessionBoardSpace.name, radius: 0) {
                    ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: CGSize(width: 1920, height: 1080)) { session.sheet = nil }
                }
                .frame(width: 1920, height: 1080)
                .onExitCommand { session.sheet = nil }
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .coordinateSpace(.named(SessionBoardSpace.name))
        .environment(\.kn, KNPalette(dark: true, tint: .rubis))
        .environment(\.knUnit, 26 / 15 * scale)
        .environment(\.sessionSizes, .tele(scale))
        .environment(\.colorScheme, .dark)
    }

    // MARK: Le menu

    private var menu: some View {
        TVMenuFrame(now: { [session] in (session.menuOpen, session.panel) }, covered: session.sheet != nil, combo: Preferences.shared.menuCombo ? combo : nil, returns: back,
                    show: { session.panel = $0 }, usable: { $0 != .computer }, first: first) { m in
            TVSessionBar(facts: session.barFacts(custom: store.isCustom(session.console)), computerOpens: false, sleep: t("playstation.restMode"), open: TVBarPart(panel: session.panel), reach: m.reach, focus: m.focus) { press($0, m) }
        } content: { part, m in content(part, m) }
        .onChange(of: session.sheet) { old, now in
            guard now == nil, let old, session.menuOpen, session.panel != nil else { return }
            back = TVMenuReturn(name: old == .shortcuts ? t("common.shortcuts") : gm(old == .pads ? "settings.tryTheController" : "common.consoleSettings"))
        }
    }

    private func first(_ part: SessionBarPart) -> String? {
        switch part {
        case .state: t("statistics.keepOnScreen")
        case .picture: t("common.upscaleThePictureToThe")
        case .sound: t("common.muteHere")
        case .controls: session.padConnected ? gm("settings.rumble") + " −" : t("common.shortcuts")
        default: nil
        }
    }

    private func press(_ p: TVBarPart, _ m: TVMenuHand) {
        switch p {
        case .resume: session.closeMenu()
        case .sleep: session.goToRest()
        case .end: session.close()
        case .state, .picture, .sound, .controls:
            guard let part = p.panel else { return }
            if session.panel != part { session.panel = part }
            m.enter()
        case .computer, .share, .recording, .giveBack: break
        }
    }

    @ViewBuilder private func content(_ part: SessionBarPart, _ m: TVMenuHand) -> some View {
        switch part {
        case .picture: ConsolePicture(session: session, store: store, maxHeight: m.high, close: m.leave)
        case .sound: TVConsoleSound(session: session, maxHeight: m.high, close: m.leave)
        case .controls: ConsoleControls(session: session, store: store, maxHeight: m.high, close: m.leave)
        case .state: ConsoleFigures(session: session, maxHeight: m.high, close: m.leave)
        default: EmptyView()
        }
    }

    // MARK: Les avis

    private var notice: some View {
        let now = session.noticeShown(pads.notice)
        return ZStack {
            if let n = now ?? last {
                KNSurface(shown: now != nil, space: SessionBoardSpace.name, radius: 0, gone: { last = nil }) {
                    SessionNotice(facts: n, warn: KNPalette(dark: true, tint: .rubis).warn, room: 1920)
                }
                .id(n.id)
            }
        }
        .frame(width: 1920).padding(.top, 44)
        .frame(width: 1920, height: 1080, alignment: .top)
        .allowsHitTesting(false)
        .onChange(of: now?.id, initial: true) { _, _ in
            guard let now else { return }
            last = now
            UIAccessibility.post(notification: .announcement, argument: [now.title, now.lead, now.combo, now.text].compactMap { $0 }.joined(separator: " "))
        }
    }

    // MARK: Arrêtée en cours de partie

    /// La dernière image se fend : la raison, et l'on reprend ou l'on ferme.
    private func stopped(_ text: String) -> some View {
        ZStack {
            SessionCut()
            KNSurface(shown: true, space: SessionBoardSpace.name, radius: 0) { TVConsoleStopped.dialog(text, pairs: session.unpaired, close: { gate.run { session.close() } }, again: { gate.run { session.retry() } }) }
        }
        .frame(width: 1920, height: 1080)
        // Retour vaut « Fermer ».
        .onExitCommand { gate.run { session.close() } }
        .onAppear { gate.show(["arrêtée"]) }
    }
}

enum TVConsoleStopped {
    @MainActor static func dialog(_ text: String, pairs: Bool = false, close: @escaping () -> Void, again: @escaping () -> Void) -> SessionDialog {
        SessionDialog(title: t("playstation.theGameStopped"), text: text, actions: [NoticeAction("close", gm("common.close"), run: close), NoticeAction("again", pairs ? PSText.pair : t("playstation.tryAgain"), primary: true, run: again)])
    }
}

/// Un contenu protégé : la console n'envoie que du noir, on dit pourquoi.
struct TVConsoleWall: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        ZStack {
            KN.color(0x05070A)
            HStack(spacing: 15 * u) {
                KNIcon(.oeilnon, side: 25 * u, color: kn.textSecond)
                KNText(t("playstation.theConsoleCantStreamWhat"), .custom(18.75, weight: 560, leading: 1.35)).fixedSize()
            }
            .accessibilityElement(children: .combine)
        }
        .frame(width: 1920, height: 1080)
        .allowsHitTesting(false)
        .onAppear { UIAccessibility.post(notification: .announcement, argument: t("playstation.theConsoleCantStreamWhat")) }
    }
}

/// Le son d'une console est toujours en stéréo : on le coupe ici, rien d'autre à choisir.
struct TVConsoleSound: View {
    @ObservedObject var session: PlayStationSession
    let maxHeight: CGFloat
    let close: () -> Void
    var body: some View {
        SessionPanel(title: t("group.sound"), maxHeight: maxHeight, close: close) {
            PanelRow(name: t("common.muteHere"), ruled: false) { PanelSwitch(label: t("common.muteHere"), on: session.muted) { _ in session.toggleMute() } }
        }
    }
}

// MARK: - À côté de la stèle

/// Les étapes de la connexion, ou l'échec avant l'image.
struct TVConsoleStage: View {
    @ObservedObject var session: PlayStationSession
    let layout: TVLayout
    let stage: StageDirector
    var body: some View { TVStagePage(page: session.stagePage, titles: false, console: true, layout: layout, stage: stage) }
}

extension PlayStationSession {
    var stagePage: StagePage {
        switch phase {
        case .streaming: return .none
        case .connecting: return revealed ? .none : .steps(ConnectionSteps(title: console.name, source: .live(steps)) { [weak self] in self?.close() })
        case let .ended(text):
            guard let text, !revealed else { return .none }
            let home = SessionProblem.backHome(true) { [weak self] in self?.close() }
            return .problem(SessionProblem(name: console.name, title: t("playstation.theGameStopped"), lead: text,
                                           actions: [HomeAction(id: "again", title: unpaired ? PSText.pair : t("playstation.tryAgain"), kind: .primary) { [weak self] in self?.retry() }, home]))
        }
    }

    func barFacts(custom: Bool) -> SessionBarFacts {
        let codec = stats.map { $0.hevc ? "H.265" : "H.264" } ?? (console.hasHDR ? "H.265" : "H.264"), lost = phase == .connecting
        return SessionBarFacts(
            name: console.name, place: path.viaRelay ? t("common.viaTheRelay") : [console.model, account].compactMap { $0 }.joined(separator: " · "),
            link: lost ? .lost : .ok, state: t(lost ? "state.reconnecting" : "state.smooth"), latency: stats.map { t("common.fps", ["n": "\(Int($0.fps.rounded()))"]) } ?? "–",
            picture: t(custom ? "profile.custom" : "profile.auto") + " · " + codec, sound: t(muted ? "common.soundOff" : "channels.stereo"), muted: muted,
            controls: padConnected ? t("playstation.dualsense") : LinkText.controllers(0) ?? gm("controllers.noController"), end: t("common.disconnect"), stele: true)
    }

    /// L'avis du moment, un seul à la fois.
    func noticeShown(_ pad: String?) -> NoticeFacts? {
        guard revealed else { return nil }
        if phase == .connecting { return NoticeFacts(id: "reprise", icon: .alerte, warns: true, text: t("connectionLost.reconnecting")) }
        guard phase == .streaming else { return nil }
        if upscaleCut { return NoticeFacts(id: "agrandir", icon: .ecran, text: UpscaleRule.cutNotice) }
        if let pad { return NoticeFacts(id: "manette \(pad)", icon: .pad, text: pad) }
        if let r = shortcutsReminder, !menuOpen {
            guard Preferences.shared.menuBack, Preferences.shared.menuCombo else { return NoticeFacts(id: "arrival", icon: .pad, text: r.text) }
            return .arrival(t("arrival.backOrMenuAndShortcuts"), combo: combo)
        }
        return nil
    }
}
