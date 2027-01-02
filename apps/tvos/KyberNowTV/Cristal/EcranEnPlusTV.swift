// Les appareils proches sur l'Apple TV (docs/ecran-en-plus.md, docs/envoyer.md ; maquettes :
// `tv.ecran*`, `tv.demande.ecran`, `session.tele.etat.ecran*`). Tant que l'app est
// au premier plan, elle se présente à ses ordinateurs et montre leurs demandes ;
// acceptée, ou proposée d'ici, elle devient un de leurs écrans, ou continue la
// session d'un autre appareil. En session, « Ajouter un écran » et
// « Continuer sur… » le demandent à un autre appareil.
//
// À la télécommande, comme sur les autres télés : une touche montre « Arrêter »,
// OK arrête, Retour cache. Ni son, ni manette, ni HDR sur cet écran.

import Combine
import KyberKit
import SwiftUI
import UIKit

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("titles.\(key)", values) }

extension NearDesk {
    func attach(_ app: AppModel) {
        guard Available.extraDisplay else { return }
        screen = { let tv = TVDisplay.native; return .init(width: tv.width, height: tv.height, refresh: tv.refresh) }
        free = { [weak app] in app?.inSession == false || app?.session?.hasLeft == true }
        // L'accueil relit ses boutons ; la session, son panneau. Partie, il n'en reste que la page : une demande s'y pose.
        objectWillChange.sink { [weak app] _ in
            guard let app else { return }
            if let s = app.session, !s.hasLeft { if !s.isVisitor { s.objectWillChange.send() } } else { app.objectWillChange.send() }
        }.store(in: &watchers)
        center.onOpen = { [weak app] in app?.open($0) }
        center.onLeaving = { [weak app] id in if app?.session?.near?.computerID == id { app?.session?.withdraw() } }
        center.onEnd = { [weak app] id in if app?.session?.near?.computerID == id { app?.session?.end() } }
        // Une demande de passer la session n'a pas abouti : dit là où l'on est.
        ended = { [weak app] id, text in
            if let s = app?.session, !s.isVisitor, s.phase == .streaming, s.host.id.uuidString == id { s.show(notice: text, for: 6) } else { app?.show(text, warning: true) }
        }
        center.sessionChanges.receive(on: DispatchQueue.main).sink { [weak app] _ in app?.session?.movedChanged() }.store(in: &watchers)
        // L'appareil demandé vient d'accepter : un écran de plus, ou la suite de la session (l'avis le dit).
        center.$asked.map { all in Set(all.flatMap { id, list in list.filter { ($0.what == .screen || $0.what == .session) && $0.stage == .open }.map { [id, $0.id, $0.what == .screen ? $0.name : ""] } }) }
            .removeDuplicates().scan((Set<[String]>(), Set<[String]>())) { ($0.1, $1) }.map { $1.subtracting($0) }
            .sink { [weak app] new in
                guard let s = app?.session, !s.isVisitor, let n = new.first(where: { $0[0] == s.host.id.uuidString }) else { return }
                // La session reste ici jusqu'à l'image de là-bas : on la retrouve entière, avec l'avis.
                guard !n[2].isEmpty else { return s.addingDisplay ? s.closeMenu() : () }
                s.setAddingDisplay(false)
                s.nearHint(Ecran.session("displays.isNowADisplayOf", ["n": n[2]]))
            }.store(in: &watchers)
        // « Toujours » : confirmé une fois arrivé, avec l'ordinateur et l'appareil qui demandait.
        center.onKept = { [weak app] r in
            let text = t("request.acquis", ["n": r.from.map { "\(r.computer) (\($0.name))" } ?? r.computer])
            if let s = app?.session, !s.isVisitor, s.phase == .streaming { s.nearHint(text) } else { app?.show(text) }
        }
        center.$problem.compactMap { $0 }.sink { [weak app] in app?.show($0, warning: true) }.store(in: &watchers)
        let note = NotificationCenter.default
        // En arrière-plan, la télé ne se propose plus, et un écran en cours s'arrête.
        note.publisher(for: UIApplication.didEnterBackgroundNotification).sink { [weak self, weak app] _ in
            self?.leave(true)
            if app?.session?.near != nil { app?.session?.end() }
        }.store(in: &watchers)
        note.publisher(for: UIApplication.willEnterForegroundNotification).sink { [weak self] _ in self?.leave(false) }.store(in: &watchers)
        #if DEBUG
        // Une démonstration ne se présente à personne : ce qu'elle montre est posé.
        if app.store.demo { 
            center.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
            return app.store.objectWillChange.debounce(for: .milliseconds(300), scheduler: DispatchQueue.main).sink { [weak self] _ in self?.forgetRemoved() }.store(in: &watchers)
        }
        #endif
        begin([app.$session.map { _ in () }.eraseToAnyPublisher(), app.$consoleSession.map { _ in () }.eraseToAnyPublisher()])
    }

    /// « Écran », à l'accueil : un ordinateur en ligne sait en recevoir un.
    var usable: Bool { Available.extraDisplay && !computers.isEmpty }
}

// MARK: - Les fenêtres

/// La demande d'un ordinateur, ailleurs que sur l'accueil (les réglages).
struct NearPresenter: ViewModifier {
    @ObservedObject var app: AppModel
    @ObservedObject var auto: AutoTestModel
    @ObservedObject private var busy = TVBusy.shared
    /// Une page couvre l'accueil ; sur lui, la demande est une de ses fenêtres (`friendSheet`).
    let away: Bool
    @Environment(\.dynamicTypeSize) private var type
    func body(content: Content) -> some View {
        // « La session continue sur… » ne tient plus l'appareil : une demande s'y pose aussi.
        let shown = app.session?.hasLeft == true || away && !app.inSession && app.screen != .hdrCalibration && app.screen != .gamepads
        content.fullScreenCover(isPresented: Binding(get: { shown && (app.near.center.opening != nil || app.near.center.request != nil && app.roomForRequest && busy.open.isEmpty) }, set: { _ in })) {
            TVNearSheet(app: app, near: app.near).environment(\.knUnit, type.tvScale).knTheme(.spectre, alwaysDark: true).presentationBackground(.clear)
        }
    }
}

/// Une seule fenêtre : se proposer, répondre, puis attendre l'écran.
struct TVNearSheet: View {
    let app: AppModel
    @ObservedObject var near: NearDesk
    private enum Page { case offer, asked(NearRequest), waits(String) }
    /// Ce qu'elle montrait reste pendant qu'elle se referme.
    @State private var last: Page?

    private var now: Page? {
        if near.center.opening != nil { return .waits(near.center.openingName) }
        if near.offering { return .offer }
        return near.center.request.map { .asked($0) }
    }

    var body: some View {
        ZStack {
            switch now ?? last {
            case .offer?: TVUseAsDisplay(app: app, near: near)
            case let .asked(r)?: TVNearRequest(near: near, request: r).id(r.id)
            case let .waits(name)?: TVNearWaiting(name: name) { near.center.abandon() }
            case nil: Color.clear
            }
        }
        .onChange(of: near.center.opening ?? near.center.request?.id ?? "\(near.offering)", initial: true) { _, _ in if let now { last = now } }
    }
}

/// L'ordinateur prépare l'écran : on le voit, et l'on peut renoncer.
private struct TVNearWaiting: View {
    let name: String
    let cancel: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        TVDialog(first: "annuler", look: .display, cancel: cancel) { focus in
            KNText(name, .title(50, leading: 1.06, tracking: -0.018), wrap: .balance).accessibilityAddTraits(.isHeader)
            TVWaiting(Ecran.link("connection.steps.display.text")).padding(.top, 24 * u)
            TVActions(actions: [.init(id: "annuler", title: t("useAsDisplay.annuler"), run: cancel)], focus: focus, top: 40)
        }
    }
}

/// « PC du bureau veut utiliser cet écran », « Continuer la session ici ? ».
struct TVNearRequest: View {
    @ObservedObject var near: NearDesk
    let request: NearRequest
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// À cette demande, pas à celle qui l'aurait remplacée.
    private func answer(_ a: NearCenter.Answer) { near.answer(a, for: request.id) }

    var body: some View {
        TVDialog(first: "une", look: .display, cancel: { answer(.no) }) { focus in
            // À droite, le dessin commence au premier écran de l'ordinateur.
            if request.what != .screen { passing } else { KNNearDrawing(place: request.place, here: t("useAsDisplay.ici"), height: 150).offset(x: request.place == .right ? -151 * u : 0).frame(height: 150 * u, alignment: .top).padding(.bottom, 34 * u) }
            KNText(request.title, .title(50, leading: 1.06, tracking: -0.018), wrap: .balance).accessibilityAddTraits(.isHeader)
            KNText(request.text, .body(28), color: kn.textSecond).padding(.top, 9.2 * u)
            ForEach(request.stops, id: \.self) { KNText($0, .body(28), color: kn.warn).padding(.top, 4 * u) }
            KNText(request.origin, .body(28), color: kn.muted).padding(.top, 4 * u)
            Flow(spacing: 18 * u, line: 18 * u) {
                TVItem(title: t("request.une"), id: "une", focus: focus, look: .primary, pad: 38) { answer(.once) }
                TVItem(title: t("request.toujours"), id: "toujours", focus: focus, pad: 38) { answer(.always) }
                TVItem(title: t("request.non"), id: "non", focus: focus, pad: 38) { answer(.no) }
            }
            .padding(.top, 40.8 * u).focusSection()
            VStack(alignment: .leading, spacing: 0) {
                KNText(t("request.toujoursT", ["n": request.computer]), .body(25), color: kn.muted)
                // Seul le nombre change.
                TimelineView(.periodic(from: .now, by: 1)) { now in
                    KNText(t("request.delai", ["s": "\(max(0, Int(request.until.timeIntervalSince(now.date).rounded(.up))))"]), .body(25), color: kn.muted)
                }
                .accessibilityHidden(true)
            }
            .padding(.top, 26 * u).frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .top) { kn.line.frame(height: 1) }
            .overlay(alignment: .bottomTrailing) { TVItem(title: Near.word("never"), id: "jamais", focus: focus, look: .bar) { answer(.never) }.offset(x: 24 * u, y: 14 * u) }
            .focusSection()
            .padding(.top, 34 * u)
        }
    }
}

private extension TVNearRequest {
    /// L'image qui passe d'un appareil à l'autre.
    var passing: some View {
        HStack(spacing: 26 * u) {
            KNMiniBlock(side: 136 * u)
            Rectangle().fill(kn.beam).frame(width: 130 * u, height: 3 * u).shadow(color: kn.sheath, radius: 8 * u)
            KNIcon(.ecran, side: 116 * u, weight: 1.1)
        }
        .frame(height: 142 * u).padding(.bottom, 30 * u).accessibilityHidden(true)
    }
}

/// « Utiliser cet appareil comme écran » : l'ordinateur, et le côté où l'on pose la télé.
struct TVUseAsDisplay: View {
    let app: AppModel
    @ObservedObject var near: NearDesk
    @State private var picked: UUID?
    @AppStorage("near.place") private var side = NearPlace.right.rawValue
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var place: NearPlace { NearPlace(rawValue: side) ?? .right }
    private var current: UUID? { let all = near.computers.map(\.id); return [picked, app.selected].compactMap { $0 }.first(where: all.contains) ?? all.first }

    var body: some View {
        TVDialog(first: current.map { "eo-\($0.uuidString)" } ?? "annuler", look: .display, target: near.computers.map(\.id.uuidString).joined(), cancel: close) { focus in
            KNText(t("useAsDisplay.titre"), .title(50, leading: 1.06, tracking: -0.018), wrap: .balance).accessibilityAddTraits(.isHeader)
            KNText(t("useAsDisplay.texte"), .body(28), color: kn.textSecond).padding(.top, 9.2 * u)
            head(t("useAsDisplay.ordi")).padding(.top, 34.8 * u)
            Flow(spacing: 16 * u, line: 16 * u) { ForEach(near.computers) { computer($0, focus) } }.padding(.top, 14 * u).focusSection()
                .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: t("useAsDisplay.ordi")))
            head(t("useAsDisplay.place")).padding(.top, 34 * u)
            HStack(spacing: 46 * u) {
                KNNearDrawing(place: place, here: t("useAsDisplay.ici"), height: 120).frame(height: 120 * u, alignment: .top)
                HStack(spacing: 16 * u) {
                    ForEach(NearPlace.allCases, id: \.self) { p in
                        TVItem(title: t("useAsDisplay.cotes.\(p == .left ? 0 : 1)"), id: "ep-\(p.rawValue)", focus: focus, look: .choice(on: place == p), accented: true) { side = p.rawValue }
                    }
                }
            }
            .padding(.top, 14 * u).frame(maxWidth: .infinity, alignment: .leading).focusSection()
            .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: t("useAsDisplay.place")))
            TVActions(actions: [.init(id: "ajoute", title: t("useAsDisplay.add"), kind: .primary, enabled: current != nil, run: go), .init(id: "annuler", title: t("useAsDisplay.annuler"), run: close)], focus: focus, top: 40)
        }
        // Le dernier ordinateur s'en va : plus rien à proposer.
        .onChange(of: near.computers.isEmpty) { _, none in if none { close() } }
    }

    private func close() { near.offering = false }
    private func go() {
        guard let id = current else { return }
        #if DEBUG
        // `-demoWait 6` : l'ordinateur met ce temps à préparer l'écran.
        if app.store.demo, let h = app.store.host(id), let o = NearOpened(demo: "1", computer: id.uuidString, name: h.name, place: place) { near.center.pose(opening: o, after: UserDefaults.standard.double(forKey: "demoWait")) }
        #endif
        near.center.offer(id.uuidString, place: place)
        // La même fenêtre montre l'attente.
        close()
    }

    private func head(_ text: String) -> some View { KNText(text, .custom(28, weight: 600, leading: 1.06), color: kn.textSecond, maxLines: 1).accessibilityAddTraits(.isHeader) }

    private func computer(_ h: Host, _ focus: FocusState<String?>.Binding) -> some View {
        let taken = h.id == current
        return TVPress(id: "eo-\(h.id.uuidString)", focus: focus, action: { picked = h.id }) { on in
            let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
            HStack(spacing: 14 * u) {
                KNMiniBlock(side: 72 * u).knTheme(h.crystal)
                KNText(h.name, .custom(30, weight: 620), color: on ? KN.color(0x05070A) : kn.text, maxLines: 1)
            }
            .padding(.leading, 20 * u).padding(.trailing, 34 * u)
            .frame(height: 104 * u)
            .background { if on { r.fill(KN.color(0xE3EDF0)) } }
            .overlay { r.strokeBorder(taken ? kn.accent : kn.lineStrong, lineWidth: (taken ? on ? 4 : 3 : 2) * u) }
        }
        .accessibilityLabel(Text(verbatim: h.name))
        .accessibilityAddTraits(taken ? .isSelected : [])
    }
}

// MARK: - Pendant que l'Apple TV est un écran

/// « Écran de droite de PC du bureau », et « Arrêter », en haut de l'image.
struct TVAsDisplay: View {
    let name: String
    let place: NearPlace
    let shown: Bool
    /// Une session commence sur l'ordinateur : l'écran l'annonce, puis se retire.
    var leaving = false
    var gone: () -> Void = {}
    let stop: () -> Void
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @Environment(\.knUnit) private var u

    var body: some View {
        KNSurface(shown: shown || leaving, space: SessionBoardSpace.name, radius: 22 * u, gone: gone) {
            HStack(spacing: 36 * u) {
                HStack(spacing: 11 * u) {
                    KNDot(state: .on, text: 28 * u)
                    KNText(leaving ? Near.word("leaving") : t("useAsDisplay.shown.\(place == .left ? 0 : 1)", ["n": name]), .custom(28, weight: 550), color: KN.color(0xE3EDF0), maxLines: 1).fixedSize()
                }
                if !leaving {
                    TVPress(id: "stop", focus: $focus, action: stop) { on in
                        let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
                        KNText(t("useAsDisplay.stop"), .custom(27, weight: 600), color: on ? KN.color(0x05070A) : KN.color(0xE3EDF0), maxLines: 1).fixedSize()
                            .padding(.horizontal, 34 * u).frame(height: 72 * u)
                            .background { if on { r.fill(KN.color(0xE3EDF0)) } else { r.strokeBorder(KN.color(0xE3EDF0, 0.3), lineWidth: 2 * u) } }
                    }
                    .accessibilityLabel(Text(verbatim: t("useAsDisplay.stop")))
                }
            }
            .padding(.leading, 36 * u).padding(.trailing, (leaving ? 36 : 14) * u)
            .frame(height: 100 * u)
            .background { RoundedRectangle(cornerRadius: 22 * u, style: .circular).fill(KN.color(0x0E141A)).overlay { RoundedRectangle(cornerRadius: 22 * u, style: .circular).strokeBorder(KN.color(0x2B3742), lineWidth: 1) } }
        }
        .frame(width: 1920).padding(.top, 44)
        .frame(width: 1920, height: 1080, alignment: .top)
        .coordinateSpace(.named(SessionBoardSpace.name))
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, "stop")
        .tvKeepsFocus($focus, shown && !leaving ? "stop" : nil)
        // L'appui qui le fait venir n'arrête rien.
        .onChange(of: shown, initial: true) { _, on in
            if on { tv.settles() }
            #if DEBUG
            if TVVitrine.on { tv.shown = "stop" }
            #endif
        }
        .environment(\.colorScheme, .dark)
    }
}

// MARK: - « Ajouter un écran » et « Continuer sur… », en session

struct TVAddDisplay: View {
    let facts: AddDisplayFacts
    let maxHeight: CGFloat
    let close: () -> Void
    let act: (AddDisplayAction) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private static func s(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

    /// Où le focus entre : le premier appareil libre, « Annuler » pendant l'attente, sinon la place.
    static func first(_ f: AddDisplayFacts) -> String {
        if f.waiting != nil { return s("addDisplay.cancel") }
        if f.continues, f.devices.allSatisfy(\.busy) { return s("addDisplay.cancel") }
        return f.devices.first { !$0.busy }.map { "appareil/\($0.id)" } ?? "\(s("common.itsPlace"))/\(s(f.place == .left ? "side.left" : "side.right"))"
    }

    var body: some View {
        SessionPanel(title: Self.s(facts.continues ? "continueOn.continueOn" : "displays.addADisplay"), maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) { if let w = facts.waiting { waiting(w) } else { choice } }
        }
    }

    @ViewBuilder private var choice: some View {
        KNText(facts.continues ? Near.word("continue_help") : Self.s("addDisplay.anotherDeviceBecomesADisplay", ["n": facts.computer]), .custom(15, leading: 1.35), color: SessionInk.quiet)
        KNText(Self.s("addDisplay.whichDevice"), .part).padding(.top, 10 * u).accessibilityAddTraits(.isHeader)
        if let problem = facts.problem { KNText(problem, .custom(13.8, leading: 1.4), color: kn.warn).padding(.top, 6 * u) }
        if facts.devices.isEmpty { KNText(Near.word(facts.continues ? "nobody_session" : "nobody"), .custom(13.8, leading: 1.4), color: SessionInk.quiet).padding(.top, 7 * u) } else {
            VStack(spacing: 0) { ForEach(Array(facts.devices.enumerated()), id: \.element.id) { i, d in row(d, ruled: i > 0) } }.padding(.top, 4.5 * u)
        }
        if facts.continues { PanelButton(title: Self.s("addDisplay.cancel")) { act(.back) }.padding(.top, 14 * u).knRow() } else { PanelRow(name: Self.s("common.itsPlace")) {
            PanelChoice(label: Self.s("common.itsPlace"), options: [.init(id: NearPlace.left, title: Self.s("side.left")), .init(id: .right, title: Self.s("side.right"))], selection: facts.place) { act(.place($0)) }.fixedSize()
        }
        .padding(.top, 4.5 * u) }
    }

    private func row(_ d: AddDisplayFacts.Device, ruled: Bool) -> some View {
        KNPressable(action: { if !d.busy { act(.ask(d.id)) } }, radius: 8, focusGap: -2) { st in
            let ink = st.lit ? SessionInk.onLit : d.busy ? SessionInk.quiet : kn.text
            HStack(spacing: 13.5 * u) {
                KNIcon(d.icon, side: 22.1 * u, color: st.lit ? SessionInk.onLit : kn.textSecond)
                KNText(d.name, .custom(15, weight: 560, leading: 1.35), color: ink, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                if d.busy { KNText(Near.word("busy"), .custom(13.8), color: st.lit ? SessionInk.onLit : SessionInk.quiet, maxLines: 1).fixedSize() } else { KNIcon(.suite, side: 18 * u, color: st.lit ? SessionInk.onLit : SessionInk.quiet) }
            }
            .padding(.horizontal, 9 * u).frame(minHeight: 48.46 * u)
            .background(st.lit ? SessionInk.lit : .clear, in: RoundedRectangle(cornerRadius: 8))
        }
        .knNamed("appareil/\(d.id)")
        .padding(.horizontal, -9 * u).padding(.top, ruled ? 1 : 0)
        .overlay(alignment: .top) { if ruled { PanelHair(ink: SessionInk.hair) } }
        .accessibilityLabel(Text(verbatim: d.busy ? "\(d.name), \(Near.word("busy"))" : d.name))
    }

    private func waiting(_ d: AddDisplayFacts.Device) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            LendWorking().frame(height: 2)
            KNIcon(d.icon, side: 40.2 * u, color: kn.text, weight: 1.2).padding(.top, 11 * u)
            KNText(Self.s("addDisplay.requestSentTo", ["n": d.name]), .custom(16.5, weight: 620, leading: 1.35)).padding(.top, 9.8 * u)
            KNText(Self.s("addDisplay.acceptItOnThatDevice"), .custom(15, leading: 1.35), color: SessionInk.quiet).padding(.top, 5.6 * u)
            PanelButton(title: Self.s("addDisplay.cancel")) { act(.cancel) }.padding(.top, 17.9 * u).padding(.bottom, 1.7 * u)
        }
        .accessibilityElement(children: .contain)
    }
}

#if DEBUG
// MARK: - Démonstration : une session passe d'un appareil à l'autre

extension NearDesk {
    /// `-demoPassage`, avec `-demoNearby YES` : `asked`, un Mac l'envoie ici ; `here` ou `late`, il est en session, tout de
    /// suite ou après quatre secondes ; `bring`, il la demande à cette télé, en session ; `moved`, elle part ; `failed`, elle
    /// n'arrive pas ; `alone`, personne à qui l'envoyer. Ce que l'ordinateur ferait se joue ici : `-demoAnswer no`, l'autre refuse. `-demoThen gone|asked`, sur la
    /// page d'un départ : l'autre ne répond plus, ou demande à continuer ici.
    func plays(_ scene: String, on h: Host, devices: [String: [NearDevice]], app: AppModel) {
        let id = h.id.uuidString, mac = NearWho(id: "7", name: "Mac de Léa"), there = [id: NearSession(device: mac.name)], center = center
        let refuses = UserDefaults.standard.string(forKey: "demoAnswer") == "no", then = UserDefaults.standard.string(forKey: "demoThen")
        func after(_ s: Double, _ run: @escaping @MainActor () -> Void) { DispatchQueue.main.asyncAfter(deadline: .now() + s) { MainActor.assumeIsolated(run) } }
        func asks(_ what: NearWhat) -> NearRequest { NearRequest(id: "d-\(what)", what: what, place: .right, from: mac, computerID: id, computer: h.name, until: Date().addingTimeInterval(60), stops: ["share", "recording"]) }
        func ask(_ what: String, _ state: String, _ end: String? = nil) -> [[String: Any]] {
            [["id": "m", "what": what, "to": what == "bring" ? "" : "1", "to_name": what == "bring" ? "" : "Tablette de la cuisine", "state": state].merging(end.map { ["end": $0] } ?? [:]) { a, _ in a }]
        }
        func opens(_ what: NearWhat) { if let o = NearOpened(demo: "m", computer: id, name: h.name, place: .right, what: what) { center.onOpen?(o) } }
        func leaves(_ to: NearWho) {
            center.pose(asked: [], on: id)
            center.show(devices: devices, sessions: there)
            app.session?.demoMoved(to: to)
            if then == "gone" { after(5) { center.show(devices: devices) } }
            if then == "asked" { after(5) { center.show(request: asks(.session), devices: devices, sessions: there) } }
        }
        var asked = 0
        center.plays = { _, f in
            asked += 1
            let mine = asked
            if f["stop"] != nil { return center.pose(asked: [], on: id) }
            if let a = f["answer"] {
                guard a == "once" || a == "always" else { return }
                if f["what"] == "session" { after(1) { opens(.session) } }
                if f["what"] == "bring" {
                    center.pose(asked: [], leaving: mac.name, on: id)
                    after(6) { if asked == mine { leaves(mac) } }
                }
                return
            }
            guard let what = f["what"], what != "screen" else { return }
            center.pose(asked: ask(what, "waiting"), on: id)
            after(5) { [weak self] in
                guard asked == mine else { return }
                if refuses {
                    center.pose(asked: ask(what, "ended", "refused"), on: id)
                    self?.ended(id, center.asked[id]?.last?.ending(h.name) ?? "")
                } else if what == "bring" {
                    center.pose(asked: [], on: id)
                    opens(.bring)
                } else {
                    center.pose(asked: ask(what, "open"), leaving: "Tablette de la cuisine", on: id)
                    after(6) { if asked == mine { leaves(NearWho(id: "1", name: "Tablette de la cuisine")) } }
                }
            }
        }
        switch scene {
        case "asked": after(4) { center.show(request: asks(.session), devices: devices) }
        case "here": center.show(devices: devices, sessions: there)
        case "late": after(4) { center.show(devices: devices, sessions: there) }
        case "alone": center.show()
        case "bring": after(6) { center.show(request: asks(.bring), devices: devices) }
        case "moved": after(6) { leaves(mac) }
        case "failed": after(4) { app.session?.demoNotPassed(Near.word("take_failed_here", ["computer": h.name, "from": mac.name])) }
        default: break
        }
    }
}
#endif
