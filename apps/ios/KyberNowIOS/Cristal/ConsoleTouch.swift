// Une partie sur une console PlayStation, au doigt (maquettes :
// `session.debout.console`, `session.tablette.console`) : la poignée, le tiroir
// et les panneaux d'une session d'ordinateur, avec ce qui a du sens pour une
// console. La connexion et la fin sont sur la scène de l'app (Pages.swift).

import GameController
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct ConsoleSessionView: View {
    let session: PlayStationSession
    let size: CGSize
    let insets: EdgeInsets

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black
            // Aucun effet SwiftUI sur la vue Metal : il la figerait.
            StreamStage(view: session.streamView)
            ConsoleBoard(session: session, store: AppModel.shared?.playstation ?? PlayStationStore(demo: true), size: size, insets: insets)
        }
        .frame(width: size.width, height: size.height)
        .environment(\.colorScheme, .dark)
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
        .defersSystemGestures(on: .all)
    }
}

/// Ce qui se pose sur l'image : rien d'autre que la poignée tant qu'on joue.
private struct ConsoleBoard: View {
    @ObservedObject var session: PlayStationSession
    @ObservedObject var store: PlayStationStore
    let size: CGSize
    let insets: EdgeInsets
    @State private var back = false
    @State private var last: ConsoleNote?
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.dynamicTypeSize) private var type

    private static let space = "kn.console"
    private var form: DrawerForm { DrawerForm(size) }
    private var u: CGFloat { 16 / 15 * min(1.4, type.knScale) }
    private var streaming: Bool { session.phase == .streaming }

    var body: some View {
        ZStack(alignment: .topLeading) {
            if streaming, session.screenPad {
                ScreenPadOverlay(layout: session.screenPadLayout, size: .medium, opacity: 0.6, haptics: PadHaptics.available ? .medium : .off, playstation: true) { session.toggleScreenPadLayout() }
                    .allowsHitTesting(!session.barOpen).transition(.opacity)
            }
            if streaming, !session.barOpen, session.shortcuts == nil, !session.consoleKeyboard { handle }
            notices
            if session.pinned, streaming, !(session.barOpen && session.panel == .state) {
                PinnedFigures(items: session.pinnedItems).environment(\.sessionFlat, true)
                    .padding(EdgeInsets(top: 0, leading: 0, bottom: max(12, insets.bottom), trailing: 12))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing).allowsHitTesting(false)
            }
            drawer
            if session.consoleKeyboard { ConsoleTyping(session: session).frame(maxWidth: 560).padding(16).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom).modifier(AboveKeyboard(size: size)) }
            if let sheet = session.shortcuts { shortcuts(sheet) }
        }
        .frame(width: size.width, height: size.height)
        .coordinateSpace(.named(Self.space))
        .environment(\.kn, KNPalette(dark: true, tint: .rubis))
        .environment(\.knUnit, u)
        .environment(\.sessionTouch, SessionTouch())
        .environment(\.knDeck, session.padMode ? session.deck : nil)
        .onChange(of: session.panel) { old, p in back = p == nil && old != nil }
    }

    // MARK: La poignée, le tiroir

    private var place: CGRect {
        let h = SessionHandle.size, y = session.screenPad ? 12 : (form == .sheet ? 0.58 : 0.5) * size.height - h.height / 2
        return CGRect(x: size.width - h.width, y: max(0, y), width: h.width, height: h.height)
    }

    private var handle: some View {
        SessionHandle(keyboard: nil, pad: session.screenPad, console: true, open: { session.setBar(true) }, toggle: { session.toggleScreenPad() })
            .position(x: place.midX, y: place.midY).transition(.opacity)
    }

    private var drawer: some View {
        let width = form == .sheet ? size.width : min(size.width, (form == .card ? 390 : 360) * u)
        let high = form == .sheet ? 0.76 * size.height : form == .card ? size.height - 40 : size.height
        let below = form == .sheet ? max(16, insets.bottom) : form == .side ? insets.bottom : 0
        return KNSurface(shown: session.barOpen, from: place, space: Self.space, radius: 0, gone: { session.drawerGone() }) {
            KNPage(id: session.panel, back: back) { part in
                Group { if let part { panel(part, high - below) } else { root } }
                    .environment(\.sessionTouch, SessionTouch(short: form == .side && size.height < 480, back: { session.panel = nil }))
                    .environment(\.panelBare, true)
                    .environment(\.knDeckLayer, 1)
            }
            .padding(.bottom, below)
            .frame(width: width, alignment: .topLeading)
            .frame(maxHeight: form == .side ? .infinity : high, alignment: .top)
            .fixedSize(horizontal: false, vertical: form != .side)
            .modifier(DrawerGlass())
            // Un flou serait refait à chaque image du flux.
            .environment(\.sessionFlat, session.panel == .state)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: form == .sheet ? .bottom : form == .card ? .trailing : .topTrailing)
        .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: KN.Motion.swapDuration / 1000), value: session.panel)
        .accessibilityAction(.escape) { session.panel == nil ? session.setBar(false) : (session.panel = nil) }
    }

    private var root: some View {
        SessionDrawer(facts: DrawerFacts(bar: session.barFacts(custom: store.isCustom(session.console)), pad: session.screenPad, rest: t("playstation.putTheConsoleInRest")), form: form, fills: form == .side) { session.act($0) }
            .frame(maxHeight: form == .side ? .infinity : nil, alignment: .top)
    }

    @ViewBuilder private func panel(_ part: SessionBarPart, _ high: CGFloat) -> some View {
        let close = { session.setBar(false) }
        switch part {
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

    // MARK: Les avis

    private struct ConsoleNote: Equatable { var icon: KN.Icon?, text: String, warns = false }

    private var note: ConsoleNote? {
        guard streaming, session.shortcuts == nil else { return nil }
        if session.cantDisplay { return ConsoleNote(icon: .oeilnon, text: t("playstation.theConsoleCantStreamWhat"), warns: true) }
        if session.consoleKeyboard { return nil }
        if session.upscaleCut { return ConsoleNote(icon: .ecran, text: UpscaleRule.cutNotice) }
        if let r = session.shortcutsReminder { return ConsoleNote(icon: r.icon == .gamepad ? .pad : .sessionClavier, text: r.text) }
        if let pad = GamepadBridge.shared.notice { return ConsoleNote(icon: .pad, text: pad) }
        return nil
    }

    private var notices: some View {
        let now = note
        return ZStack {
            if let n = now ?? last {
                KNSurface(shown: now != nil, space: Self.space, radius: 8, chamfer: 12, gone: { last = nil }) {
                    SessionNotice(icon: n.icon, tint: n.warns ? KNPalette(dark: true, tint: .rubis).warn : nil, text: n.text, room: size.width - 2 * (form == .side ? insets.trailing : 0), wraps: form == .sheet)
                }
                .id(n.text)
            }
        }
        .padding(.top, max(form == .sheet ? 54 : 14, insets.top + (form == .sheet ? 7 : 0)))
        .frame(width: size.width, height: size.height, alignment: .top)
        .allowsHitTesting(false)
        .onChange(of: now, initial: true) { _, n in
            guard let n else { return }
            last = n
            UIAccessibility.post(notification: .announcement, argument: n.text)
        }
    }

    private func shortcuts(_ sheet: ShortcutSheet) -> some View {
        ZStack {
            Color.black.opacity(0.001).onTapGesture { session.closeShortcuts() }
            KNSurface(shown: true, space: Self.space, radius: 10, chamfer: SessionDialog.chamfer) {
                ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: CGSize(width: size.width - insets.leading - insets.trailing, height: size.height - insets.top - insets.bottom)) { session.closeShortcuts() }
            }
            .environment(\.sessionTouch, nil)
            .environment(\.knDeckLayer, 2)
        }
        .frame(width: size.width, height: size.height)
        .accessibilityAction(.escape) { session.closeShortcuts() }
    }
}

/// Le clavier de l'appareil passe par-dessus la scène : ce champ remonte au-dessus.
private struct AboveKeyboard: ViewModifier {
    let size: CGSize
    @State private var up: CGFloat = 0
    func body(content: Content) -> some View {
        content.padding(.bottom, up)
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { n in
                guard let f = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
                withAnimation(.easeOut(duration: 0.25)) { up = f.height < 80 ? 0 : max(0, size.height - f.minY) }
            }
    }
}

/// La console a ouvert son clavier : le texte s'écrit ici et part à chaque
/// lettre ; Entrée valide, « Annuler » ou Échap refuse.
private struct ConsoleTyping: View {
    @ObservedObject var session: PlayStationSession
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 8 * u) {
            KNText(GCKeyboard.coalesced != nil ? PSText.consoleKeyboard : PSText.typeYourText, .custom(15, weight: 600, leading: 1.3))
            HStack(spacing: 9 * u) {
                TextField("", text: $session.consoleText)
                    .font(Font(KNStyle.custom(15, leading: 1.3).scaled(u).font())).foregroundStyle(kn.text)
                    .textInputAutocapitalization(.never).autocorrectionDisabled().submitLabel(.done)
                    .focused($focused)
                    .onSubmit { session.consoleKeyboardAccept() }
                    .onChange(of: session.consoleText) { session.consoleTextChanged() }
                    .onKeyPress(.escape) { session.consoleKeyboardReject(); return .handled }
                    .padding(.horizontal, 12).frame(height: 44)
                    .background(SessionInk.well, in: RoundedRectangle(cornerRadius: 7))
                    .overlay { RoundedRectangle(cornerRadius: 7).strokeBorder(focused ? kn.accent : SessionInk.edge, lineWidth: focused ? 2 : 1) }
                    .accessibilityLabel(Text(verbatim: PSText.typeYourText))
                PanelButton(title: PSText.cancel) { session.consoleKeyboardReject() }
            }
        }
        .padding(15 * u)
        .background { SessionGlass(shape: KNCutShape(radius: 8, chamfer: 12), density: 0.94) }
        .onAppear { focused = true }
    }
}
