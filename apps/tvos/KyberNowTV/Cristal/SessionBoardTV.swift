// Ce qui se pose sur l'image, à la télé : la barre du bas et son panneau, les
// avis, la coupure, « Vous êtes toujours là ? ». Rien n'est monté sans raison :
// menu fermé et sans avis, l'image est seule et va droit au téléviseur.
//
// Le focus : la barre l'a en s'ouvrant, sur « Reprendre ». De commande en
// commande, le panneau suit ; vers le haut, ou OK, on y entre ; vers le bas,
// on revient sur sa commande. Retour remonte d'un niveau, et le focus ne tombe
// jamais ailleurs quand ce qu'il tenait disparaît.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

extension TVBarPart {
    /// Le panneau que cette commande ouvre quand le focus y passe.
    var panel: SessionBarPart? {
        switch self {
        case .computer: .computer
        case .state: .state
        case .picture: .picture
        case .sound: .sound
        case .controls: .controls
        case .share: .share
        case .resume, .sleep, .recording, .giveBack, .end: nil
        }
    }

    init?(panel: SessionBarPart?) {
        guard let p = panel, let mine = Self.of[p] else { return nil }
        self = mine
    }
    private static let of: [SessionBarPart: TVBarPart] = [.computer: .computer, .state: .state, .picture: .picture, .sound: .sound, .controls: .controls, .share: .share, .end: .end]

    var focusID: String { "bar-\(rawValue)" }
    init?(focusID: String?) {
        guard let id = focusID, id.hasPrefix("bar-") else { return nil }
        self.init(rawValue: String(id.dropFirst(4)))
    }
}

struct TVSessionBoard: View {
    @ObservedObject var session: SessionController
    @ObservedObject var share: ShareHostModel
    @ObservedObject var lend: LendHostModel
    @EnvironmentObject private var pads: GamepadBridge
    @Environment(\.dynamicTypeSize) private var type
    /// Le menu se retire encore.
    @State private var menuLeaves = false
    /// Un bouton déjà parti vers le jeu ne répond pas à la question qui arrive : une demi-seconde sans rien prendre.
    @State private var gate = ListGate()

    var body: some View {
        let kn = KNPalette(dark: true, tint: session.host.crystal), scale = type.tvScale
        ZStack(alignment: .topLeading) {
            if session.menuOpen || menuLeaves { TVSessionMenu(session: session, share: share, lend: lend, meter: session.meter) }
            TVSessionNotices(session: session)
            if session.figuresPinned, session.phase == .streaming, !(session.menuOpen && session.panel == .state) { TVPinned(session: session, meter: session.meter) }
            if case .reconnecting = session.phase { dropped }
            if session.sheet == .shortcuts, let sheet = Shortcuts.sheet(session.shortcutsContext) { shortcuts(sheet) }
            if session.phase == .streaming, let idle = session.idle { TVIdle(session: session, idle: idle).id(idle.notice.id) }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .coordinateSpace(.named(SessionBoardSpace.name))
        .environment(\.kn, kn)
        .environment(\.knUnit, 26 / 15 * scale)
        .environment(\.sessionSizes, .tele(scale))
        .environment(\.colorScheme, .dark)
        .onChange(of: session.menuOpen) { _, open in
            menuLeaves = !open
            if !open { DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { menuLeaves = false } }
        }
    }

    /// La liste des raccourcis, au milieu de l'image ; Retour la ferme.
    private func shortcuts(_ sheet: ShortcutSheet) -> some View {
        KNSurface(shown: true, space: SessionBoardSpace.name, radius: 0) {
            ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: CGSize(width: 1920, height: 1080)) { session.sheet = nil }
        }
        .frame(width: 1920, height: 1080)
        .onExitCommand { session.sheet = nil }
    }

    /// L'image coupée : elle se fend, et l'on attend ou l'on part.
    private var dropped: some View {
        ZStack {
            SessionCut()
            KNSurface(shown: true, space: SessionBoardSpace.name, radius: 0) {
                SessionDialog(title: t("connectionLost.theConnectionDropped"), text: session.near == nil ? t("connectionLost.yourComputerKeepsRunningThe") : NearText.lost(session.host.name), status: t("connectionLost.reconnecting"), actions: [
                    NoticeAction("leave", session.near != nil ? Ecran.link("titles.useAsDisplay.stop") : session.isWatching ? Share.watchWord(.stop) : session.isGuest ? t("leave.leave") : t("common.disconnect"), primary: session.isVisitor) { gate.run { session.end() } },
                    NoticeAction("again", t("connectionLost.tryAgain"), primary: true) { gate.run { session.connectAgain() } },
                ].filter { $0.id != "again" || !session.isVisitor })
            }
        }
        .frame(width: 1920, height: 1080)
        .onAppear { gate.show(["coupée"]) }
        .onDisappear { gate.show([]) }
    }
}

// MARK: - La barre et son panneau

private struct TVSessionMenu: View {
    @ObservedObject var session: SessionController
    @ObservedObject var share: ShareHostModel
    @ObservedObject var lend: LendHostModel
    @ObservedObject var meter: SessionMeter
    /// La commande par où l'on rentre dans le panneau, une page refermée.
    @State private var back: TVMenuReturn?

    var body: some View {
        TVMenuFrame(now: { [session] in (session.menuOpen, session.panel) }, covered: session.sheet != nil, notice: session.noticeShown?.id, combo: session.prefs.menuCombo ? SessionController.combo : nil, returns: back,
                    show: { if let p = $0 { session.openPanel(p) } else { session.panel = nil } }, left: { session.leavingFor = nil }, deeper: leaveAdding, usable: usable, first: first) { m in
            TimelineView(.animation(minimumInterval: 1, paused: !session.recordingActive && !session.isBorrower)) { time in
                TVSessionBar(facts: session.barFacts(at: time.date), computerOpens: usable(.computer), giveBack: session.isBorrower ? t("leave.giveBackTheComputer") : nil,
                             recordingStops: !session.isGuest, open: TVBarPart(panel: session.panel), reach: m.reach, focus: m.focus) { press($0, m) }
            }
        } content: { part, m in content(part, m) }
        // Une page refermée : le focus revient sur la commande qui l'a ouverte.
        .onChange(of: session.sheet) { old, now in
            guard now == nil, let old, session.menuOpen, session.panel != nil else { return }
            back = TVMenuReturn(name: old == .shortcuts ? t("common.shortcuts") : old == .typing ? t("tvMouse.typeText") : old == .pads ? session.controlsFacts.padPage : t("common.allSettings"))
        }
        .background { SoundOutputPicker().frame(width: 62, height: 62).allowsHitTesting(false).accessibilityHidden(true) }
        .continuityDevicePicker(isPresented: $session.cameraPicking) { device in
            // L'appareil choisi, pas la première caméra que la découverte voit.
            if let device { session.toggleCamera(chosen: device.videoDevices.first?.uniqueID) }
        }
    }

    /// « Ajouter un écran » : Retour rend le panneau de l'ordinateur.
    private func leaveAdding() -> Bool {
        guard session.addingDisplay else { return false }
        session.setAddingDisplay(false)
        return true
    }

    /// Un panneau qui ne fait que dire (l'image d'un emprunt sans HDR) se lit depuis la barre : rien à y choisir.
    private func enters(_ part: SessionBarPart) -> Bool {
        guard part == .picture, session.isVisitor else { return true }
        let f = session.visitorPictureFacts
        return f.quality != nil || f.displays != nil || f.hdr != nil
    }

    /// Le choix en place de ce panneau ; nil : tvOS prend le plus proche.
    private func first(_ part: SessionBarPart) -> String? {
        switch part {
        case .computer:
            if session.addingDisplay { TVAddDisplay.first(session.addDisplayFacts) }
            // Un seul écran : pas de choix d'écran, la première commande qui a un nom à elle.
            else if session.computerFacts.displays.isEmpty { session.computerFacts.offers.first?.title ?? t("displays.yourComputer") }
            else { session.computerFacts.shown.map { "écran/\($0)" } }
        case .state: t("statistics.keepOnScreen")
        case .picture:
            if session.isGuest { "qualité/\(ShareQuality.allCases.firstIndex(of: session.shareQuality) ?? 0)" }
            else if session.isBorrower { t("common.hdr") }
            else { session.pictureOffers.isEmpty ? "profil/\(session.pictureFacts.profile ?? 0)" : session.pictureOffers[0].title }
        case .sound: session.isVisitor ? t("common.muteHere") : "\(t("common.sound"))/\(t("channels.\(["auto", "stereo", "51", "71", "onTheComputer"][AudioChoice.allCases.firstIndex(of: session.host.settings.audio) ?? 0])"))"
        case .controls: session.controlsFacts.keys.first.map { "touche/\($0.id)" } ?? session.controlsFacts.padPage ?? t("common.shortcuts")
        case .share: "\(t("group.share"))/\(t(session.sharingTab == .share ? "sharePages.share" : session.sharingTab == .lend ? "sharePages.lend" : "sharePages.record"))"
        default: nil
        }
    }

    private func usable(_ p: TVBarPart) -> Bool { p == .computer ? !session.isVisitor : true }

    private func press(_ p: TVBarPart, _ m: TVMenuHand) {
        switch p {
        case .resume: session.closeMenu()
        case .recording: session.toggleRecording()
        // Rendre ou se déconnecter ne font pas la même chose : le panneau le dit avant.
        case .giveBack: session.openPanel(.end)
        case .end: session.leave()
        case .sleep: break
        case .computer, .state, .picture, .sound, .controls, .share:
            guard usable(p), let part = p.panel else { return }
            if session.panel != part { session.openPanel(part) }
            if enters(part) { m.enter() }
        }
    }

    @ViewBuilder private func content(_ part: SessionBarPart, _ m: TVMenuHand) -> some View {
        let close = m.leave, high = m.high
        switch part {
        case .computer where session.addingDisplay: TVAddDisplay(facts: session.addDisplayFacts, maxHeight: high, close: close) { session.change($0) }
        case .computer: ComputerPanel(facts: session.computerFacts, maxHeight: high, close: close) { session.change($0) }
        case .state: FiguresPanel(facts: session.figureFacts, maxHeight: high, close: close) { session.change($0) }
        case .picture:
            if session.isVisitor { VisitorPicturePanel(facts: session.visitorPictureFacts, maxHeight: high, close: close) { session.change($0) } }
            else { PicturePanel(facts: picture, maxHeight: high, close: close) { session.change($0) } }
        case .sound: SoundPanel(facts: session.soundFacts, maxHeight: high, close: close) { session.change($0) }
        case .controls: ControlsPanel(facts: session.controlsFacts, maxHeight: high, close: close) { session.change($0) }
        case .share:
            TimelineView(.periodic(from: .now, by: session.recordingActive ? 1 : 20)) { _ in
                SharingPanel(facts: session.sharingFacts, maxHeight: high, close: close) { session.change($0) }
            }
        case .end: if let f = session.leaveFacts { LeavePanel(facts: f, close: close) { leave in m.gate.run { if leave || session.isBorrower { session.answerLeave(leave) } else { m.leave() } } } }
        default: EmptyView()
        }
    }

    private var picture: PictureFacts {
        var f = session.pictureFacts
        f.offers = session.pictureOffers
        return f
    }
}

/// Par où le focus rentre dans le panneau : une valeur neuve à chaque retour.
struct TVMenuReturn: Equatable {
    var name: String?
    let id = UUID()
}

/// Ce que la barre et le panneau peuvent demander au menu.
struct TVMenuHand {
    let focus: FocusState<String?>.Binding
    /// Où le focus peut aller dans la barre.
    let reach: (TVBarPart) -> Bool
    /// Le focus entre dans le panneau.
    let enter: () -> Void
    /// Le panneau se ferme, sa commande reprend le focus.
    let leave: () -> Void
    /// La hauteur d'un panneau, au plus.
    let high: CGFloat
    /// La question du départ vient d'arriver : le second appui d'un double appui n'y répond pas.
    let gate: ListGate
}

/// Le menu d'une session ou d'une partie : la barre, le panneau de la commande qui a le focus, et le
/// passage de l'une à l'autre.
struct TVMenuFrame<Bar: View, Content: View>: View {
    /// Ouvert ou non, et son panneau : lus au moment où l'on en a besoin, le focus répond plus tard qu'on ne dessine.
    let now: () -> (open: Bool, panel: SessionBarPart?)
    private var open: Bool { now().open }
    private var panel: SessionBarPart? { now().panel }
    /// Une page est ouverte devant.
    let covered: Bool
    /// L'avis au-dessus de l'image : parti avec le focus, il le rend à « Reprendre ».
    var notice: String?
    let combo: String?
    let returns: TVMenuReturn?
    /// Ouvre ce panneau ; nil : le ferme.
    let show: (SessionBarPart?) -> Void
    var left: () -> Void = {}
    /// Le panneau est sur une page plus profonde : Retour en sort d'abord (vrai : c'est fait).
    var deeper: () -> Bool = { false }
    let usable: (TVBarPart) -> Bool
    /// La commande d'un panneau où le focus entre.
    let first: (SessionBarPart) -> String?
    @ViewBuilder let bar: (TVMenuHand) -> Bar
    @ViewBuilder let content: (SessionBarPart, TVMenuHand) -> Content
    @State private var frames: [TVBarPart: CGRect] = [:]
    @State private var spy = KNFocusSpy()
    /// Le focus est dans le panneau.
    @State private var inside = false
    /// On entre dans le panneau : la barre se retire du focus le temps qu'il y arrive.
    @State private var entering = false
    /// La commande du panneau ouvert, ou de celui qu'on vient de fermer.
    @State private var home: TVBarPart?
    /// Le panneau montré : gardé pendant qu'il se referme.
    @State private var shown: SessionBarPart?
    @State private var back = false
    /// Le panneau de cette commande vient d'être fermé par Retour : le focus qui y revient ne le rouvre pas.
    @State private var closed: TVBarPart?
    @State private var follow: Task<Void, Never>?
    /// La commande du panneau où le focus doit entrer : le choix pris, sinon la première.
    @State private var wanted: String?
    @State private var returning = false
    /// La question du départ vient d'arriver : le second appui d'un double appui n'y répond pas.
    @State private var gate = ListGate()
    @FocusState private var focus: String?
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    private var unit: CGFloat { u * 15 / 26 }

    var body: some View {
        ZStack(alignment: .topLeading) {
            VStack(spacing: 19.1 * unit) {
                KNSurface(shown: open, from: CGRect(x: 64, y: 988, width: 1, height: 1), space: SessionBoardSpace.name, radius: 0) { bar(hand) }
                TVBarHelp(deep: panel != nil, combo: combo).opacity(open ? 1 : 0)
            }
            .frame(width: 1920, height: 1080 - 26 - TVPanelPlace.floor(unit), alignment: .bottom)
            // Les deux zones du focus ne se recouvrent pas : le panneau au-dessus, la barre dessous.
            .focusSection()
            // Tout en bas du panneau, même de biais, on revient sur sa commande.
            .defaultFocus($focus, (inside ? home : nil)?.focusID ?? TVBarPart.resume.focusID, priority: .userInitiated)
            .padding(.top, TVPanelPlace.floor(unit))
            // La barre compte en points de la télé, les panneaux à la taille de texte de 15.
            .environment(\.knUnit, unit)
            board
        }
        .onPreferenceChange(TVBarFrames.self) { new in if !new.isEmpty { frames = new } }
        .disabled(!open || covered)
        .defaultFocus($focus, TVBarPart.resume.focusID)
        .task(id: open) {
            guard open, panel == nil else { return }
            for _ in 0 ..< 12 where focus != TVBarPart.resume.focusID {
                focus = TVBarPart.resume.focusID
                do { try await Task.sleep(for: .milliseconds(80)) } catch { return }
            }
        }
        .onAppear {
            spy.changed = moved
            // La barre s'ouvre avec un panneau déjà demandé : on y entre, comme s'il s'ouvrait ensuite.
            guard let p = panel else { return }
            (shown, home) = (p, TVBarPart(panel: p))
            if p == .end { gate.show(["départ"]) }
            enter()
        }
        .onDisappear { follow?.cancel() }
        .onChange(of: focus) { _, id in followed(TVBarPart(focusID: id)) }
        .onChange(of: notice) { old, _ in
            guard old != nil, focus == nil, !inside, !entering, open, !covered else { return }
            Task { for _ in 0 ..< 8 where open && focus != TVBarPart.resume.focusID { focus = TVBarPart.resume.focusID; try? await Task.sleep(for: .milliseconds(80)) } }
        }
        .onChange(of: returns) { _, r in if let r { enter(r.name) } }
        .onChange(of: panel) { old, p in
            spy.forget()
            gate.show(p == .end ? ["départ"] : [])
            guard let p else { return }
            if let old { back = p.tvRank < old.tvRank }
            (shown, home, closed) = (p, TVBarPart(panel: p), nil)
            // Ouvert par autre chose que le focus (un avis, la question du départ) : on y entre.
            if TVBarPart(focusID: focus)?.panel != p { enter() }
        }
    }

    // MARK: Le focus

    /// Le focus passe sur une commande de la barre : son panneau suit, un court instant plus tard pour ne
    /// pas en construire six pendant qu'on traverse la barre.
    private func followed(_ part: TVBarPart?) {
        guard let part, !entering else { return }
        if closed == part { return }
        closed = nil
        follow?.cancel()
        let next = usable(part) ? part.panel : nil
        guard next != panel else { return }
        follow = Task {
            do { try await Task.sleep(for: .milliseconds(90)) } catch { return }
            guard open, focus == part.focusID else { return }
            if let next { show(next) } else { show(nil) }
        }
    }

    /// Le focus entre dans le panneau, ou en sort.
    private func moved(_ on: Bool) {
        inside = on
        if on {
            entering = false
            // Une page refermée : le système pose d'abord le focus où il veut, puis il va sur la commande d'où l'on vient.
            if !returning { wanted = nil }
            return
        }
        // Ce qu'il tenait a disparu (un code créé, un invité retiré) : il reste dans le panneau.
        if spy.lost, panel != nil, open { enter() }
    }

    private func enter(_ name: String? = nil) {
        (entering, returning) = (true, name != nil)
        wanted = name ?? panel.flatMap(first)
        let mine = wanted
        DispatchQueue.main.asyncAfter(deadline: .now() + (name == nil ? 0.9 : 1.2)) {
            guard wanted == mine else { return }
            (entering, returning, wanted) = (false, false, nil)
        }
    }

    /// Retour, dans le panneau : il se ferme, sa commande reprend le focus.
    private func leavePanel() {
        if deeper() { return enter() }
        closed = home
        show(nil)
        left()
        if let home { focus = home.focusID }
    }

    private func reach(_ p: TVBarPart) -> Bool {
        if entering { return false }
        return inside ? p == home : true
    }

    private var hand: TVMenuHand { TVMenuHand(focus: $focus, reach: reach, enter: { enter() }, leave: leavePanel, high: TVPanelPlace.floor(unit) - 42, gate: gate) }

    // MARK: Le panneau

    @ViewBuilder private var board: some View {
        if let part = panel ?? shown, let place = TVBarPart(panel: part), let from = frames[place] {
            TVPanelPlace(from: from, right: part == .picture) {
                KNSurface(shown: panel != nil, from: from, space: SessionBoardSpace.name, radius: 0, gone: { if panel == nil { shown = nil } }) {
                    KNPage(id: part, back: back) { content($0, hand) }
                        .environment(\.panelBare, true)
                        .modifier(TVPanelGlass())
                }
            }
            .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: KN.Motion.swapDuration / 1000), value: part)
            .frame(width: 1920, height: TVPanelPlace.floor(unit))
            .focusSection()
            .environment(\.knFocusSpy, spy)
            .environment(\.knWanted, wanted)
            .onExitCommand(perform: leavePanel)
            .disabled(panel == nil || covered)
        }
    }
}

extension SessionBarPart {
    /// L'ordre de la barre : vers la droite, la page arrive de la droite.
    fileprivate var tvRank: Int { [SessionBarPart.computer, .state, .picture, .sound, .controls, .share, .end].firstIndex(of: self) ?? 0 }
}

/// Au-dessus de la barre, centré sur sa commande ; l'image, contre le bord droit.
struct TVPanelPlace: Layout {
    let from: CGRect
    var right = false
    static let margin: CGFloat = 64
    /// Le bas des panneaux, seize points au-dessus de la barre et de son aide, qui grandissent avec le texte.
    static func floor(_ unit: CGFloat) -> CGFloat { 1080 - 42 - 208 * unit }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }

    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let v = subviews.first else { return }
        let size = v.sizeThatFits(.unspecified), m = Self.margin
        let x = right ? b.width - size.width - m : min(max(from.midX - size.width / 2, m), max(m, b.width - size.width - m))
        v.place(at: CGPoint(x: b.minX + x, y: b.minY + b.height - size.height), proposal: .unspecified)
    }
}

/// Le verre d'un panneau de la télé : quatre coins ronds, celui du haut à gauche coupé.
struct TVPanelShape: InsettableShape {
    var radius: CGFloat = 14
    var cut: CGFloat = 34
    var inset: CGFloat = 0
    func inset(by a: CGFloat) -> TVPanelShape { var s = self; s.inset += a; return s }
    func path(in rect: CGRect) -> Path {
        let b = rect.insetBy(dx: inset, dy: inset), r = max(0, radius - inset), c = max(0, cut - inset * (2 - 2.squareRoot()))
        var p = Path()
        p.move(to: CGPoint(x: b.minX + c, y: b.minY))
        p.addArc(tangent1End: CGPoint(x: b.maxX, y: b.minY), tangent2End: CGPoint(x: b.maxX, y: b.maxY), radius: r)
        p.addArc(tangent1End: CGPoint(x: b.maxX, y: b.maxY), tangent2End: CGPoint(x: b.minX, y: b.maxY), radius: r)
        p.addArc(tangent1End: CGPoint(x: b.minX, y: b.maxY), tangent2End: CGPoint(x: b.minX, y: b.minY), radius: r)
        p.addLine(to: CGPoint(x: b.minX, y: b.minY + c))
        p.closeSubpath()
        return p
    }
}

struct TVPanelGlass: ViewModifier {
    var density = 0.88
    func body(content: Content) -> some View {
        let shape = TVPanelShape()
        content
            .background { SessionGlass(shape: shape, density: density) }
            .overlay { shape.strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
            .overlay {
                Canvas { ctx, _ in
                    ctx.stroke(Path { $0.move(to: CGPoint(x: 0, y: shape.cut)); $0.addLine(to: CGPoint(x: shape.cut, y: 0)) }, with: .color(KN.color(KN.Fixed.sessionLine, 0.3)), lineWidth: 2)
                }
                .allowsHitTesting(false)
            }
            .clipShape(shape)
    }
}

// MARK: - Les avis, les mesures gardées

private struct TVSessionNotices: View {
    @ObservedObject var session: SessionController
    @EnvironmentObject private var pads: GamepadBridge
    /// Le dernier avis montré : il reste dessiné pendant qu'il se retire.
    @State private var last: NoticeFacts?
    @State private var gate = ListGate()
    @Environment(\.kn) private var kn

    var body: some View {
        let now = session.noticeShown
        ZStack {
            if let n = now ?? last {
                KNSurface(shown: now != nil, space: SessionBoardSpace.name, radius: 0, gone: { last = nil }) {
                    SessionNotice(facts: n, warn: kn.warn, room: 1920) { a in gate.run(a) }
                }
                .id(n.id)
            }
        }
        // Toute la largeur, et rien de plus haut : « haut » y mène de n'importe quelle commande de la barre.
        .frame(width: 1920)
        .focusSection()
        .padding(.top, 44)
        .frame(width: 1920, height: 1080, alignment: .top)
        .disabled(now?.actions.isEmpty != false || !session.menuOpen)
        .onChange(of: now?.id, initial: true) { _, _ in
            guard let now else { return }
            last = now
            gate.show([now.id])
            UIAccessibility.post(notification: .announcement, argument: [now.title, now.lead, now.combo, now.text].compactMap { $0 }.joined(separator: " "))
        }
    }
}

extension SessionNotice {
    init(facts n: NoticeFacts, warn: Color, room: CGFloat, run: @escaping (() -> Void) -> Void = { $0() }) {
        self.init(icon: n.icon, tint: n.warns ? warn : nil, title: n.title, lead: n.lead, combo: n.combo, text: n.text,
                  actions: n.actions.map { a in NoticeAction(a.id, a.title, primary: a.primary) { run(a.run) } }, close: nil, room: room)
    }
}

private struct TVPinned: View {
    @ObservedObject var session: SessionController
    @ObservedObject var meter: SessionMeter
    var body: some View {
        PinnedFigures(items: session.pinnedItems).environment(\.sessionFlat, true)
            .padding(44)
            .frame(width: 1920, height: 1080, alignment: session.menuOpen ? .topTrailing : .bottomTrailing)
            .allowsHitTesting(false)
    }
}

// MARK: - « Vous êtes toujours là ? »

private struct TVIdle: View {
    @ObservedObject var session: SessionController
    let idle: IdleShown

    var body: some View {
        let n = idle.notice, rec = session.recordingActive ? session.recording : nil
        KNSurface(shown: true, space: SessionBoardSpace.name, radius: 0) {
            SessionDialog(title: n.title, text: n.text, extra: AnyView(IdleCount(ends: idle.ends, recording: rec?.active == true ? { rec?.clock(at: $0) ?? "" } : nil)), keys: false,
                          actions: session.idleActions(stay: n.stay, held: idle.ends == nil))
        }
        .frame(width: 1920, height: 1080)
        // Il répond tout de suite, sans la demi-seconde des autres pages : il ne vient que si personne ne joue.
        .onAppear { session.idleDisplayed(n.id) }
    }
}

// MARK: - Taper du texte

/// Le texte part tel quel, là où se trouve le curseur sur l'ordinateur.
struct TVTyping: View {
    let name: String
    let send: (String) -> Void
    let close: () -> Void
    @State private var text = ""
    @FocusState private var focus: String?
    @Environment(\.dynamicTypeSize) private var type

    var body: some View {
        let scale = type.tvScale
        ZStack {
            Color.black.opacity(0.62)
            VStack(alignment: .leading, spacing: 0) {
                KNText(String(localized: "Taper du texte sur \(name)"), .custom(40, weight: 640, width: 112, leading: 1.06, tracking: -0.02), wrap: .balance).accessibilityAddTraits(.isHeader)
                KNText(String(localized: "Le texte part tel quel, à l'endroit où se trouve le curseur sur l'ordinateur."), .custom(26, leading: 1.35), color: SessionInk.quiet).padding(.top, 14 * scale)
                TVField(prompt: String(localized: "Texte à envoyer"), text: $text, id: "field", focus: $focus, width: 860, submit: done).padding(.top, 34 * scale)
                HStack(spacing: 18 * scale) {
                    TVItem(title: String(localized: "Envoyer"), id: "send", focus: $focus, look: .primary, enabled: !text.isEmpty, action: done)
                    TVItem(title: String(localized: "Annuler"), id: "cancel", focus: $focus, action: close)
                }
                .padding(.top, 34 * scale)
                .focusSection()
            }
            .padding(48 * scale)
            .modifier(TVPanelGlass(density: 0.97))
        }
        .frame(width: 1920, height: 1080)
        .ignoresSafeArea()
        .environment(\.knUnit, scale)
        .environment(\.sessionFlat, true)
        .tvArrives($focus, "field")
        .onExitCommand(perform: close)
    }

    private func done() {
        guard !text.isEmpty else { return }
        send(text)
    }
}
