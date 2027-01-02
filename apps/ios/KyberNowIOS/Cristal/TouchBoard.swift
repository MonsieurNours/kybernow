// Ce qui se pose sur l'image, au doigt : la poignée et son tiroir, les avis,
// la coupure, les raccourcis, la manette à l'écran. Rien n'est monté sans
// raison : l'image seule n'a que la poignée au-dessus d'elle, et rien ne se
// redessine tant qu'on ne touche à rien.

import Combine
import GameController
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct TouchBoard: View {
    @ObservedObject var session: SessionController
    @ObservedObject var share: ShareHostModel
    @ObservedObject var lend: LendHostModel
    let size: CGSize
    let insets: EdgeInsets
    @State private var back = false
    @State private var gate = ListGate()
    @State private var noticeGate = ListGate()
    /// Le tiroir garde sa page pendant qu'il se referme.
    @State private var page: SessionBarPart?
    /// Le dernier avis montré : il reste dessiné pendant qu'il se retire.
    @State private var last: NoticeFacts?
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.dynamicTypeSize) private var type

    static let space = "kn.session"

    private var form: DrawerForm { DrawerForm(size) }
    /// Les cotes des panneaux sont à la taille de texte de 15 ; au doigt, 16.
    private var u: CGFloat { 16 / 15 * min(1.4, type.knScale) }
    private var streaming: Bool { session.phase == .streaming }
    private var lost: Bool { if case .reconnecting = session.phase { true } else { false } }
    private var typing: Bool { session.keyboardShown || session.screenPad }

    var body: some View {
        let kn = KNPalette(dark: true, tint: session.host.crystal)
        ZStack(alignment: .topLeading) {
            if let near = session.near { AsDisplayBoard(session: session, near: near, insets: insets) }
            if session.external { ExternalSurface().allowsHitTesting(false).transition(.opacity) }
            if streaming, session.screenPad { pad }
            // Coupée, elle reste sous le voile, à sa place.
            if session.near == nil {
                if streaming || lost, !session.barOpen, session.shortcuts == nil { handle }
                notices(kn)
            }
            if session.figuresPinned, streaming, !(session.barOpen && session.panel == .state) {
                PinnedFigures(items: session.pinnedItems).environment(\.sessionFlat, true)
                    .padding(EdgeInsets(top: 0, leading: 0, bottom: max(12, insets.bottom), trailing: 12 + edge))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                    .allowsHitTesting(false)
            }
            lending
            drawer
            if let sheet = session.shortcuts { shortcuts(sheet) }
            if let idle = session.idle, streaming { idleDialog(idle) }
            if lost { dropped.onAppear { session.dialogShown(true) }.onDisappear { session.dialogShown(false) } }
        }
        .frame(width: size.width, height: size.height)
        .coordinateSpace(.named(Self.space))
        .environment(\.kn, kn)
        .environment(\.knUnit, u)
        .environment(\.sessionTouch, SessionTouch())
        .environment(\.knDeck, session.padMode || session.padDialog ? session.deck : nil)
        // « Commandes » ouvert, une manette arrive ou part : ce que les jeux en voient est relu.
        .onReceive(GamepadBridge.shared.$pads.dropFirst().debounce(for: .seconds(1), scheduler: DispatchQueue.main)) { _ in if session.panel == .controls { session.readPads() } }
        .onChange(of: session.panel) { old, p in back = (p?.touchRank ?? 0) < (old?.touchRank ?? 0) }
    }

    // MARK: La poignée

    /// Couché, l'encoche peut être du côté de la poignée : elle se pose à côté.
    private var edge: CGFloat { form == .side && session.notchRight ? insets.trailing : 0 }

    private var handlePlace: CGRect {
        let h = SessionHandle.size
        let y = typing ? 12 + (form == .sheet ? insets.top - 12 : 0) : (form == .sheet ? 0.58 : 0.5) * size.height - h.height / 2
        return CGRect(x: size.width - h.width - edge, y: max(0, y), width: h.width, height: h.height)
    }

    private var handle: some View {
        let r = handlePlace
        return SessionHandle(keyboard: session.hasKeyboardAndMouse ? session.keyboardShown : nil, pad: session.screenPad,
                             open: { session.setBar(true) }, toggle: { session.act(session.screenPad ? .pad : .keyboard) })
            .position(x: r.midX, y: r.midY)
            .transition(.opacity)
    }

    // MARK: Le tiroir

    private var drawerWidth: CGFloat { form == .sheet ? size.width : min(size.width, (form == .card ? 390 : 360) * u + edge) }

    private var drawer: some View {
        let open = session.barOpen, width = drawerWidth
        let high = form == .sheet ? 0.76 * size.height : form == .card ? size.height - 40 : size.height
        let below = form == .sheet ? max(16, insets.bottom) : form == .side ? insets.bottom : 0
        return KNSurface(shown: open, from: handlePlace, space: Self.space, radius: 0, gone: { session.drawerGone() }) {
            KNPage(id: session.panel, back: back) { part in
                Group {
                    if let part { panel(part, high - below) } else { root(high - below) }
                }
                .environment(\.sessionTouch, SessionTouch(short: form == .side && size.height < 480, back: { session.panel = nil }))
                .environment(\.panelBare, true)
                .environment(\.knDeckLayer, 1)
            }
            .padding(.trailing, edge)
            .padding(.bottom, below)
            .frame(width: width, alignment: .topLeading)
            .frame(maxHeight: form == .side ? .infinity : high, alignment: .top)
            .fixedSize(horizontal: false, vertical: form != .side)
            .modifier(DrawerGlass())
            // Un panneau reste ouvert pendant qu'on joue : un flou serait refait à chaque image du flux.
            .environment(\.sessionFlat, session.panel == .state)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: form == .sheet ? .bottom : form == .card ? .trailing : .topTrailing)
        .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: KN.Motion.swapDuration / 1000), value: session.panel)
        .accessibilityAction(.escape) { session.panel == nil ? session.setBar(false) : (session.panel = nil) }
    }

    private func root(_ high: CGFloat) -> some View {
        TimelineView(.animation(minimumInterval: 1, paused: !session.recordingActive && !session.isBorrower)) { time in
            SessionDrawer(facts: session.drawerFacts(at: time.date), form: form, fills: form == .side, room: high) { session.act($0) }
        }
        .frame(maxHeight: form == .side ? .infinity : nil, alignment: .top)
    }

    @ViewBuilder private func panel(_ part: SessionBarPart, _ high: CGFloat) -> some View {
        let close = { session.setBar(false) }
        switch part {
        case .computer where session.addingDisplay:
            AddDisplayPanel(facts: session.addDisplayFacts, maxHeight: high, close: { session.setAddingDisplay(false); close() }) { session.change($0) }
        case .computer: ComputerPanel(facts: session.computerFacts, maxHeight: high, close: close) { session.change($0) }
        case .state: FiguresPanel(facts: session.figureFacts, maxHeight: high, close: close) { session.change($0) }
        case .picture:
            if session.isVisitor { VisitorPicturePanel(facts: session.visitorPictureFacts, maxHeight: high, close: close) { session.change($0) } }
            else { PicturePanel(facts: session.pictureFacts, maxHeight: high, close: close) { session.change($0) } }
        case .sound: SoundPanel(facts: session.soundFacts, maxHeight: high, close: close) { session.change($0) }
        case .controls: ControlsPanel(facts: session.controlsFacts, maxHeight: high, close: close) { session.change($0) }
        case .share:
            TimelineView(.periodic(from: .now, by: session.recordingActive ? 1 : 20)) { _ in
                SharingPanel(facts: session.sharingFacts, maxHeight: high, close: close) { session.change($0) }
            }
        case .end:
            if let f = session.leaveFacts { LeavePanel(facts: f, close: close) { session.answerLeave($0) } }
        default: EmptyView()
        }
    }

    // MARK: Le prêt

    /// La demande d'un ami, chez l'hôte ; le préavis, chez l'ami.
    @ViewBuilder private var lending: some View {
        if streaming, session.shortcuts == nil {
            if let q = session.lendAsked, !session.barOpen {
                LendAskCard(request: q) { yes in gate.run { session.answerLend(q, yes) } }
                    .frame(maxWidth: size.width - 24)
                    .padding(.top, max(12, insets.top + 7)).padding(.horizontal, 12 + edge)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: form == .sheet ? .top : .topTrailing)
                    .onAppear { gate.show([q.id]) }
                    .transition(.opacity)
            }
            if session.isBorrower, let notice = session.lendNotice {
                LendLeaving(notice: notice, host: session.lendHost).allowsHitTesting(false).transition(.opacity)
            }
        }
    }

    // MARK: La manette à l'écran

    private var pad: some View {
        let s = session.host.settings
        return ScreenPadOverlay(layout: s.screenPadLayout, size: s.screenPadSize, opacity: s.screenPadOpacity,
                                haptics: PadHaptics.available ? s.screenPadHaptics : .off) { session.toggleScreenPadLayout() }
            .ignoresSafeArea()
            .allowsHitTesting(!session.barOpen)
            .transition(.opacity)
    }

    // MARK: Les avis

    private func notices(_ kn: KNPalette) -> some View {
        let now = session.noticeShown, side: CGFloat = 14
        // Le tiroir ouvert sur le côté ne cache pas une question : elle se pose à côté de lui.
        let free = session.barOpen && form != .sheet ? max(size.width - drawerWidth, 300) : size.width
        let room = free - 2 * (form == .side ? insets.trailing : 0)
        return ZStack {
            if let n = now ?? last {
                KNSurface(shown: now != nil, space: Self.space, radius: 8, chamfer: 12, gone: { last = nil }) {
                    SessionNotice(icon: n.icon, tint: n.warns ? kn.warn : nil, title: n.title, combo: n.combo, text: n.text, actions: n.actions.map { a in NoticeAction(a.id, a.title, primary: a.primary) { noticeGate.run(a.run) } }, close: n.close,
                                  room: room, wraps: form == .sheet || room < 560, paired: n.paired)
                }
                .id(n.id)
            }
        }
        .padding(.top, max(form == .sheet ? 54 : side, insets.top + (form == .sheet ? 7 : 0)))
        .frame(width: free, height: size.height, alignment: .top)
        .frame(width: size.width, alignment: .leading)
        .allowsHitTesting(!(now?.actions.isEmpty ?? true) || now?.close != nil)
        .onChange(of: now?.id, initial: true) { _, _ in
            guard let now else { noticeGate.show([]); return }
            last = now
            // Il paraît pendant qu'on joue : ses boutons attendent une demi-seconde.
            noticeGate.show([now.id])
            UIAccessibility.post(notification: .announcement, argument: [now.title, now.text].compactMap { $0 }.joined(separator: ". "))
        }
    }

    // MARK: « Vous êtes toujours là ? »

    /// Il ne prend rien : la première action le lève, et va aussi à l'ordinateur.
    private func idleDialog(_ idle: IdleShown) -> some View {
        let n = idle.notice, rec = session.recordingActive ? session.recording : nil
        return KNSurface(shown: true, space: Self.space, radius: 10, chamfer: SessionDialog.chamfer) {
            SessionDialog(title: n.title, text: n.text, extra: AnyView(IdleCount(ends: idle.ends, recording: rec?.active == true ? { rec?.clock(at: $0) ?? "" } : nil)), keys: false,
                          actions: session.idleActions(stay: n.stay, held: idle.ends == nil).map { a in NoticeAction(a.id, a.title, primary: a.primary, run: a.run) })
        }
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { session.idleRect = $0 }
        .id(n.id)
        .padding(12)
        .frame(width: size.width, height: size.height)
        .onAppear {
            session.idleDisplayed(n.id)
        }
    }

    // MARK: La coupure, les raccourcis

    private var dropped: some View {
        ZStack {
            SessionCut()
            KNSurface(shown: true, space: Self.space, radius: 10, chamfer: SessionDialog.chamfer) {
                SessionDialog(title: t("connectionLost.theConnectionDropped"), text: session.near == nil ? t("connectionLost.yourComputerKeepsRunningThe") : NearText.lost(session.host.name), status: t("connectionLost.reconnecting"), actions: [
                    NoticeAction("leave", session.near != nil ? Ecran.link("titles.useAsDisplay.stop") : session.isWatching ? Share.watchWord(.stop) : session.isGuest ? t("leave.leave") : t("common.disconnect")) { gate.run { session.end() } },
                    NoticeAction("again", t("connectionLost.tryAgain"), primary: true) { gate.run { session.connectAgain() } },
                ].filter { $0.id != "again" || !session.isVisitor })
            }
            .environment(\.knDeckLayer, 2)
            .padding(12)
        }
        // Elle tombe pendant qu'on joue : ses boutons attendent une demi-seconde, à chaque coupure.
        .onAppear { gate.show(["dropped"]) }
        .onDisappear { gate.show([]) }
        .frame(width: size.width, height: size.height)
    }

    private func shortcuts(_ sheet: ShortcutSheet) -> some View {
        ZStack {
            Color.black.opacity(0.001).onTapGesture { session.closeShortcuts() }
            KNSurface(shown: true, space: Self.space, radius: 10, chamfer: SessionDialog.chamfer) {
                ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: CGSize(width: size.width - insets.leading - insets.trailing, height: size.height - insets.top - insets.bottom)) { session.closeShortcuts() }
            }
            .environment(\.sessionTouch, SessionTouch())
            .environment(\.knDeckLayer, 2)
        }
        .frame(width: size.width, height: size.height)
        .accessibilityAction(.escape) { session.closeShortcuts() }
    }
}

extension SessionBarPart {
    /// L'ordre du tiroir : plus loin, la page arrive de la droite.
    fileprivate var touchRank: Int { self == .computer ? 1 : 2 }
}

// MARK: - L'écran externe

/// L'appareil quand l'image est sur l'écran externe : toute la surface est le
/// pavé tactile ; ce que l'on peut y faire, et rien d'autre.
private struct ExternalSurface: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        ZStack {
            KN.color(0x05070A).ignoresSafeArea()
            VStack(spacing: 12 * u) {
                KNIcon(.displays, side: 34 * u, color: kn.accent)
                KNText(String(localized: "L'image est sur l'écran externe"), .custom(19, weight: 640, width: 112, leading: 1.1), align: .center)
                KNText(String(localized: DeviceDisplay.isPad
                        ? "Tout l'iPad est le pavé tactile : un doigt déplace le pointeur, toucher clique, deux doigts pour le clic droit et la molette. Le trackpad et le clavier vont aussi à l'ordinateur."
                        : "Tout l'iPhone est le pavé tactile : un doigt déplace le pointeur, toucher clique, deux doigts pour le clic droit et la molette."),
                       .custom(15, leading: 1.4), color: SessionInk.quiet, align: .center)
                    .frame(maxWidth: 430 * u)
            }
            .padding(28 * u)
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - L'avis à montrer

extension SessionController {
    /// L'avis du moment ; nil : l'image seule. Un seul à la fois.
    var noticeShown: NoticeFacts? {
        guard streamingOrBack, shortcuts == nil, idle == nil else { return nil }
        if let copied, copied == t("share.linkCopied") { return NoticeFacts(id: "copied", icon: .ok, text: copied) }
        // Une minute pour répondre : elle passe devant les autres avis.
        if let nearNotice { return nearNotice }
        if let g = asks.first, !sharePanelOpen {
            return NoticeFacts(id: "ask." + g.id, icon: .sessionPartage, title: t("share.wantsToJoin", ["n": g.name]), text: ShareText.requestDetail(g), actions: [
                NoticeAction("no", t("common.decline")) { [weak self] in self?.answer(g, false) },
                NoticeAction("yes", t("common.accept"), primary: true) { [weak self] in self?.answer(g, true) },
            ])
        }
        // La carte du prêt passe devant : les autres avis attendent.
        if lendAsked != nil { return nil }
        if let w = weakNotice {
            var actions = [NoticeAction("why", t("weakNetwork.seeWhy")) { [weak self] in self?.seeWhy() }]
            if canLighten { actions.append(NoticeAction("lighten", t("weakNetwork.lightenThePicture"), primary: true) { [weak self] in self?.lighten() }) }
            return NoticeFacts(id: "weak", icon: .sessionStats, warns: true, title: t("weakNetwork.theNetworkIsSlowingDown"), text: t("weakNetwork.theBitrateWentFromTo", ["n": "\(w.from)", "m": "\(w.to)"]), actions: actions,
                               close: { [weak self] in self?.dismissWeak() })
        }
        if pyrowaveBanner {
            return NoticeFacts(id: "pyrowave", icon: .alerte, warns: true, title: pyrowaveBannerTitle, text: [PyroWaveText.bannerBody, loweredText].compactMap { $0 }.joined(separator: " "),
                               actions: isVisitor ? [] : [NoticeAction("hevc", PyroWaveText.switchToHEVC, primary: true) { [weak self] in self?.switchToHEVC() }],
                               close: { [weak self] in self?.closePyroWaveBanner() })
        }
        if autoNetworkBanner {
            return NoticeFacts(id: "auto", icon: .sessionStats, title: AutoText.otherNetwork, text: AutoText.otherNetworkText,
                               actions: isVisitor ? [] : [NoticeAction("again", AutoText.again, primary: true) { [weak self] in self?.runAutoTest() }],
                               close: { [weak self] in self?.closeAutoNetworkBanner() })
        }
        if let note = fallbackNote { return NoticeFacts(id: note, icon: .alerte, warns: true, text: note) }
        if let note = notice {
            var actions: [NoticeAction] = []
            if noticeOpensSettings {
                actions = [NoticeAction("settings", String(localized: "Ouvrir les Réglages")) {
                    if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
                }]
            } else if let offer = modeRestoreOffer {
                actions = [NoticeAction("restore", offer) { [weak self] in self?.restoreMode() }]
            }
            let warns = noticeIcon == "warning" || noticeIcon == "exclamationmark.triangle.fill"
            return NoticeFacts(id: note, icon: warns ? .alerte : noticeIcon == "game-controller" ? .pad : noticeIcon == "monitor" ? .displays : nil, warns: warns, text: note, actions: actions)
        }
        if let pad = GamepadBridge.shared.notice { return NoticeFacts(id: pad, icon: .pad, text: pad) }
        if let arrival { return arrival }
        return nil
    }

    private var streamingOrBack: Bool { phase == .streaming }
    /// Les demandes qui attendent ; un créneau qui commence n'en est pas une.
    private var asks: [ShareGuest] { isVisitor ? [] : share.requests.filter { !shareAnswered.contains($0.id) } }
    var lendAsked: LendRequest? { isVisitor || lendPanelOpen ? nil : lend.requests.first { !lendSeen.contains($0.id) } }

    /// Répondue, la demande ne reparaît pas le temps que l'ordinateur la retire de sa liste.
    private func answer(_ g: ShareGuest, _ yes: Bool) {
        shareAnswered.insert(g.id)
        Task {
            await share.answer(g, accept: yes)
            try? await Task.sleep(for: .seconds(4))
            shareAnswered.remove(g.id)
        }
    }
    /// `yes` nil : on a compris, le créneau suit son cours.
    func answerLend(_ q: LendRequest, _ yes: Bool?) {
        lendSeen.insert(q.id)
        if let yes { answerLoan(q, yes) }
    }

    /// À l'arrivée : où est le menu, les trois premières fois ; avec un clavier
    /// ou une manette, comment ouvrir la liste des raccourcis.
    private var arrival: NoticeFacts? {
        if let r = shortcutsReminder { return NoticeFacts(id: "arrival", icon: r.icon == .gamepad ? .pad : .sessionClavier, text: r.text) }
        if menuReminder { return NoticeFacts(id: "arrival", text: t("arrival.pullTheMenuInFrom")) }
        return nil
    }
}
