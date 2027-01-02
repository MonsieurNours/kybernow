// Le pupitre d'une session : la barre, le panneau de la commande choisie, et
// l'étiquette des mesures. Rien n'est monté quand rien n'est ouvert.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

// MARK: - Image d'un invité, d'un ami

struct VisitorPictureFacts {
    /// Un invité choisit sa qualité ; un ami, le HDR.
    var quality: PictureFacts.Pick<Int>?
    var hdr: PictureFacts.Toggle?
    /// « Regarder » un ordinateur à plusieurs écrans.
    var displays: PictureFacts.Pick<UInt32>?
    var received: [String]
}

enum VisitorPictureAction { case quality(Int), hdr(Bool), display(UInt32) }

struct VisitorPicturePanel: View {
    /// À la télé, celle du panneau de l'image.
    #if os(tvOS)
    private static let width: CGFloat = 400
    #else
    private static let width: CGFloat = 420
    #endif
    let facts: VisitorPictureFacts
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (VisitorPictureAction) -> Void
    @Environment(\.knUnit) private var u

    var body: some View {
        SessionPanel(title: t("panel.pictureAndQuality"), width: Self.width, maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                if let q = facts.quality {
                    PanelStack(name: t("common.pictureQuality"), help: q.help, ruled: false) { QualityChoice(pick: q) { act(.quality($0)) } }
                }
                if let d = facts.displays {
                    PanelStack(name: t("displays.displayShown"), low: true) { PanelChoice(label: t("displays.displayShown"), options: d.options, selection: d.selection, wide: true) { act(.display($0)) } }
                }
                if let h = facts.hdr {
                    PanelRow(name: t("common.hdr"), help: h.help, dimmed: !h.enabled, ruled: false) { PanelSwitch(label: t("common.hdr"), on: h.on, enabled: h.enabled) { act(.hdr($0)) } }
                }
                ReceivedBox(items: facts.received).padding(.top, 15 * u)
            }
        }
    }
}

/// Cinq qualités : deux dessus, trois dessous.
private struct QualityChoice: View {
    let pick: PictureFacts.Pick<Int>
    let go: (Int) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.sessionSizes) private var sizes
    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) { ForEach(pick.options.prefix(2)) { cell($0) } }
            HStack(spacing: 0) { ForEach(pick.options.dropFirst(2)) { cell($0) } }
        }
        .background(SessionInk.well, in: RoundedRectangle(cornerRadius: 7))
        .overlay { RoundedRectangle(cornerRadius: 7).strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("common.pictureQuality")))
    }
    private func cell(_ o: PanelChoice<Int>.Option) -> some View {
        let on = o.id == pick.selection
        return KNPressable(action: { go(o.id) }, radius: 7, focusGap: -3) { s in
            KNText(o.title, .custom(14.1, weight: 550, leading: 1.35), color: s.lit ? SessionInk.onLit : on ? .white : s.hover ? kn.text : SessionInk.quiet, maxLines: 1).fixedSize()
                .frame(maxWidth: .infinity, minHeight: sizes.tele ? sizes.row * 62 / 74 : 44)
                .background { if s.lit {
                    RoundedRectangle(cornerRadius: 7).fill(SessionInk.lit).overlay(alignment: .bottom) { if on { SessionInk.onLit.frame(height: 3).padding(.horizontal, 12.3 * u).padding(.bottom, 7) } }
                } else if on { RoundedRectangle(cornerRadius: 7).fill(SessionInk.chosen).overlay(alignment: .bottom) { kn.accent.frame(height: 2).padding(.horizontal, 11.562 * (sizes.tele ? u : 1)).padding(.bottom, 5) } } }
        }
        .knNamed("qualité/\(o.id)")
        .accessibilityLabel(Text(verbatim: o.title))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: - Partir

/// La question avant de partir : seulement quand partir arrête autre chose.
struct LeaveFacts {
    let title: String
    let lines: [String]
    /// Rester, ou, pour un ami, rendre l'ordinateur.
    let first: (title: String, icon: KN.Icon?)
    let leave: String
    /// Le premier bouton agit, lui aussi.
    var acts = false
}

struct LeavePanel: View {
    let facts: LeaveFacts
    let close: () -> Void
    let act: (_ leave: Bool) -> Void
    @Environment(\.knUnit) private var u
    var body: some View {
        SessionPanel(title: facts.title, close: close) {
            VStack(alignment: .leading, spacing: 15 * u) {
                VStack(alignment: .leading, spacing: 9 * u) { ForEach(facts.lines, id: \.self) { KNText($0, .panelText, color: SessionInk.quiet) } }
                HStack(spacing: 7.5 * u) {
                    PanelButton(title: facts.first.title, icon: facts.first.icon) { act(false) }.environment(\.knFocusHere, true)
                    PanelButton(title: facts.leave, kind: .primary) { act(true) }
                }
                // À la manette, on arrive sur la croix : ces deux boutons agissent tout de suite.
                .environment(\.knDeckAside, facts.acts)
            }
        }
    }
}

#if os(macOS)
// MARK: - Le pupitre

struct SessionDeskView: View {
    @ObservedObject var session: SessionController
    @ObservedObject var share: ShareHostModel
    @ObservedObject var lend: LendHostModel
    @ObservedObject var sessions: SessionManager
    @State private var frames: [SessionBarPart: CGRect] = [:]
    @State private var back = false
    /// Le panneau montré : gardé pendant qu'il se referme.
    @State private var shown: SessionBarPart?
    @State private var column = CGRect.zero
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        GeometryReader { g in
            let narrow = g.size.width < 1060, high = g.size.height - 78
            ZStack(alignment: .top) {
                Color.clear
                if let button = session.barAnchor {
                    SessionColumnPlace(button: button, spot: session.buttonSpot) {
                        KNSurface(shown: session.barVisible, from: button, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session) { bar(column: true).environment(\.sessionStill, session.panel == .state) }
                            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(SessionBoardSpace.name)) } action: { column = $0 }
                    }
                } else {
                    KNSurface(shown: session.barVisible, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session) { bar(column: false).environment(\.sessionStill, session.panel == .state) }.frame(maxWidth: .infinity)
                }
                if let part = session.panel ?? shown, let from = frames[part] {
                    SessionPanelPlace(from: from, column: session.barAnchor == nil ? nil : column, bar: (frames[.end]?.maxX ?? 0) + 3 - (frames[.computer]?.minX ?? 0)) {
                        KNSurface(shown: session.panel != nil, from: from, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session, gone: { shown = nil }) {
                            KNPage(id: part, back: back) { panel($0, narrow, high) }
                                .environment(\.panelBare, true)
                                .modifier(PanelGlass())
                                .environment(\.knDeckLayer, 1)
                                // Il reste ouvert pendant qu'on joue : un flou serait refait à chaque image du flux.
                                .environment(\.sessionFlat, part == .state)
                                .background(GeometryReader { p in
                                    Color.clear.onChange(of: p.frame(in: .global), initial: true) { _, r in if session.panel != nil { session.panelRect = r; session.panelCommand = from; session.painter?.poke() } }
                                })
                        }
                    }
                    .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: KN.Motion.swapDuration / 1000), value: part)
                }
                if session.figuresPinned, !session.stillOnVideo, session.panel != .state {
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

    // MARK: La barre

    private func bar(column: Bool) -> some View {
        TimelineView(.animation(minimumInterval: 1, paused: session.stillOnVideo || session.recordingShown?.active != true && !session.isBorrower)) { time in
            SessionBarView(facts: session.barFacts(at: time.date), slot: { part, label in
                Button { press(part) } label: { label }.buttonStyle(.plain).knDeckTarget(radius: 7, gap: -4) { press(part) }.disabled(!usable(part)).knHelp(help(part))
            }, open: session.panel, column: column)
        }
        .background(GeometryReader { g in Color.clear.preference(key: SessionBarRectKey.self, value: g.frame(in: SessionChrome.space)) })
        .padding(.horizontal, column ? 0 : 8)
    }

    private func usable(_ p: SessionBarPart) -> Bool {
        switch p {
        case .computer: !session.isVisitor
        case .microphone: session.mic.reason == nil
        case .recording: !session.isGuest
        default: true
        }
    }

    private func help(_ p: SessionBarPart) -> String {
        switch p {
        case .state: (session.weakness.map { $0 + "\n" } ?? "") + t("statistics.statistics") + " (⌃⌥⌘S)"
        case .picture: (session.pyrowaveChip.map { $0 + "\n" + PyroWaveText.bannerBody + "\n" } ?? "") + session.receivedParts.joined(separator: " · ")
        case .microphone: session.mic.tooltip
        case .camera: (session.cameraState == .off ? CameraText.turnOn : CameraText.turnOff) + " (⌃⌥⌘C)"
        case .fullScreen: t(session.isFullScreen ? "plein.exitFullScreen" : "common.fullScreen") + " (⌃⌥⌘F)"
        case .end: session.barFacts(at: .now).end + " (⌃⌥⌘D)"
        case .recording: session.isGuest ? session.recordingShown?.texts.guestTooltip ?? "" : t("recording.stopRecording") + " (⌃⌥⌘R)"
        default: ""
        }
    }

    private func press(_ p: SessionBarPart) {
        switch p {
        case .recording: session.toggleRecording()
        // Là où « Arrêter » se trouve.
        case .watchers: session.togglePanel(.computer)
        case .microphone: session.toggleMicrophone()
        case .camera: session.toggleCamera()
        case .fullScreen: session.closePanel(); session.toggleFullScreen()
        case .end: session.leaveFacts == nil ? session.end() : session.togglePanel(.end)
        default: session.togglePanel(p)
        }
    }

    // MARK: Les panneaux

    @ViewBuilder private func panel(_ part: SessionBarPart, _ narrow: Bool, _ high: CGFloat) -> some View {
        let close = { session.closePanel() }
        switch part {
        case .computer where session.addingDisplay: AddDisplayPanel(facts: session.addDisplayFacts, maxHeight: high, close: { session.setAddingDisplay(false); close() }) { session.change($0) }
        case .computer: ComputerPanel(facts: session.computerFacts, maxHeight: high, close: close) { session.change($0) }
        case .state: FiguresPanel(facts: session.figureFacts, narrow: narrow, maxHeight: high, close: close) { session.change($0) }
        case .picture:
            if session.isVisitor { VisitorPicturePanel(facts: session.visitorPictureFacts, maxHeight: high, close: close) { session.change($0) } }
            else { PicturePanel(facts: session.pictureFacts, narrow: narrow, maxHeight: high, close: close) { session.change($0) } }
        case .sound: SoundPanel(facts: session.soundFacts, maxHeight: high, close: close) { session.change($0) }
        case .controls: ControlsPanel(facts: session.controlsFacts, narrow: narrow, maxHeight: high, close: close) { session.change($0) }
        case .share:
            TimelineView(.periodic(from: .now, by: session.stillOnVideo ? 86400 : session.recordingShown?.active == true ? 1 : 20)) { _ in
                SharingPanel(facts: session.sharingFacts, maxHeight: high, close: close) { session.change($0) }
                    .onAppear { session.sharingGate.show([]) }
                    .onChange(of: session.askingNow, initial: true) { _, ids in session.sharingGate.show(ids) }
            }
        case .end:
            if let f = session.leaveFacts { LeavePanel(facts: f, close: close) { session.answerLeave($0) } }
        default: EmptyView()
        }
    }
}

// MARK: - Ce que dit la barre

extension SessionController {
    func barFacts(at now: Date) -> SessionBarFacts {
        let lost = if case .reconnecting = phase { true } else { false }
        let weak = !lost && networkWeak
        let latency = stats?.latencyMs.map { t("common.ms", ["n": FiguresPanel.number($0)]) } ?? stats.map { t("common.fps", ["n": "\(Int($0.fps.rounded()))"]) } ?? "–"
        let codec = LinkFormat.codec(imageCodec), asks = share.requests.count + lend.requests.filter { !$0.slot }.count, guests = share.guests.count
        // PyroWave sans câble : dit à la place du format, en ambre (l'ancienne puce de la barre).
        let warn = isVisitor ? nil : pyrowaveChip
        let place: String, picture: String
        if isGuest {
            let role = shareRole
            place = t(role.pads && role.keyboardAndMouse ? "role.playerKeyboardAndMouse" : role.pads ? "role.player" : role.keyboardAndMouse ? "role.keyboardAndMouse" : "role.spectator")
            picture = shareImageLabel
        } else if isBorrower {
            place = BorrowClock.label(until: loan?.until, notice: lendNotice, host: lendHost, now: now)
            picture = codec
        } else {
            place = path.transport == .directAway || !path.viaRelay ? t("common.directConnection") : t("common.viaTheRelay")
            picture = "\(host.settings.profileLabel) · \(codec)"
        }
        let channels = switch audioStats?.channels { case 6?: t("channels.51"); case 8?: t("channels.71"); case 2?: t("channels.stereo"); default: t("channels.\(["auto", "stereo", "51", "71", "onTheComputer"][AudioChoice.allCases.firstIndex(of: host.settings.audio) ?? 0])") }
        let muted = soundMuted || host.settings.audio == .off && !isVisitor
        let recording = recordingShown.flatMap { $0.active ? $0.clock(at: now) : nil }
        return SessionBarFacts(
            name: isGuest ? t("guest.guestOn", ["n": host.name]) : isBorrower ? t("borrower.lentBy", ["n": lendHost]) : title, place: place,
            link: lost ? .lost : weak ? .weak : .ok, state: t(lost ? "state.reconnecting" : weak ? "state.weakNetwork" : "state.smooth"), latency: latency,
            picture: warn ?? picture, pictureWarns: warn != nil, sound: soundMuted ? t("common.soundOff") : channels, muted: muted,
            controls: isGuest && !hasKeyboardAndMouse ? nil : t(["mouse.auto", "mouse.desktopMouse", "mouse.gameMouse"][MouseChoice.allCases.firstIndex(of: host.settings.mouse) ?? 0]),
            share: isVisitor ? nil : asks > 0 ? (asks == 1 ? t("count.n1Request") : ShareText.requestCount(asks)) : guests == 1 ? t("count.n1Guest") : guests > 1 ? t("count.guests", ["n": "\(guests)"]) : share.state.map { Share.formatCode($0.code) } ?? t("sharePages.withACode"),
            shareCalls: asks > 0, recording: recording, watchers: watcherNames,
            microphone: micShown ? .init(on: mic.lit, enabled: mic.reason == nil, help: t(mic.lit ? "micro.microphoneSentToTheComputer" : "micro.microphoneOff")) : nil,
            camera: cameraOffered && !isGuest ? .init(on: cameraState != .off, help: t(cameraState == .off ? "camera.turnOnCamera" : "camera.turnOffCamera")) : nil,
            fullScreen: canToggleFullScreen ? t(isFullScreen ? "plein.exitFullScreen" : "common.fullScreen") : nil,
            end: isWatching ? Share.watchWord(.stop) : t(isGuest ? "leave.leave" : "common.disconnect"))
    }

    /// « Réseau faible », expliqué dans l'infobulle.
    var weakness: String? {
        guard networkWeak else { return nil }
        guard !pyrowaveStrained, let aim = stats?.target else { return PyroWaveText.strained + ". " + PyroWaveText.bannerBody }
        return t("weakNetwork.theBitrateWentFromTo", ["n": "\(aim.profile / 1_000_000)", "m": "\(aim.bitrate / 1_000_000)"])
    }

    /// Le réseau tient moins que ce que l'on vise.
    var networkWeak: Bool { pyrowaveStrained || (stats?.target).map { $0.reason == 1 && Double($0.bitrate) < 0.67 * Double($0.profile) } ?? false }

    // MARK: Un invité, un ami

    var visitorPictureFacts: VisitorPictureFacts {
        var f = VisitorPictureFacts(received: receivedParts)
        if isGuest {
            let keys = ["auto", "sameAsHost", "n4k60Hz", "n1080p60Hz", "n720p30Hz"]
            f.quality = .init(options: ShareQuality.allCases.enumerated().map { .init(id: $0, title: keys.indices.contains($0) ? t("guestQuality.\(keys[$0])") : $1.label) },
                              selection: ShareQuality.allCases.firstIndex(of: shareQuality), help: t("qualite.theHostAlwaysComesFirst"))
            if !watchScreens.isEmpty { f.displays = .init(options: watchScreens.map { .init(id: $0.id, title: $0.label) }, selection: watchDisplay) }
        } else {
            let h = hdrState
            if h.shown { f.hdr = .init(on: h.on(host.settings.hdr), help: h.available ? t("hdr.richerColoursAndBrighterHighlights") : HDRText.help(h), enabled: h.available) }
        }
        return f
    }

    func change(_ a: VisitorPictureAction) {
        switch a {
        case let .quality(i): setShareQuality(ShareQuality.allCases[i])
        case let .hdr(on): setHDR(on)
        case let .display(id): watchScreen(id)
        }
    }

    // MARK: Partir

    /// La question avant de partir ; nil : partir n'arrête rien d'autre.
    var leaveFacts: LeaveFacts? {
        if isBorrower {
            return LeaveFacts(title: t("leave.giveTheComputerBackTo", ["n": lendHost]), lines: [t("leave.disconnectingClosesTheSessionYou") + " " + t("leave.givingItBackEndsThe")],
                              first: (t("leave.giveBackTheComputer"), .lend), leave: t("common.disconnect"), acts: true)
        }
        guard !isGuest else { return nil }
        var lines: [String] = []
        if let r = recordingShown, r.active { lines.append("\(t("recording.recording")) `\(r.clock())`. \(t("leave.recordingStopsAndTheFile"))") }
        if !share.guests.isEmpty { lines.append(t("leave.sharingStops", ["n": share.guests.count == 1 ? t("count.n1Guest") : t("count.guests", ["n": "\(share.guests.count)"])])) }
        guard !lines.isEmpty else { return nil }
        return LeaveFacts(title: t("leave.disconnectFrom", ["n": host.name]), lines: lines, first: (t("leave.stay"), nil), leave: t("common.disconnect"))
    }

    func answerLeave(_ leave: Bool) {
        if leave { leaveConfirmed() } else if isBorrower { closePanel(); giveBackNow() } else { closePanel() }
    }
}
#endif
