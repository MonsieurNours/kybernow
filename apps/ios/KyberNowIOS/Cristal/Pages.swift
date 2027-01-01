// Les pages à côté du bloc : les étapes de la connexion, un échec et quoi
// faire, un mot de passe changé, une Station réinstallée, l'accueil sans
// ordinateur (maquettes : `phone.connexion`, scène `ajouter`, `bienvenue.*.v0`).

import KyberKit
import SwiftUI

// MARK: - Le cadre d'un parcours

/// Un texte et ses boutons face au bloc. Au téléphone, les boutons sont en bas,
/// à portée de pouce, sur toute la largeur ; ailleurs, sous le texte. Quand le
/// texte ne tient pas, le bloc rapetisse d'abord ; la page ne défile qu'ensuite.
/// La place du texte : face au bloc, face au bloc plus petit, ou sans lui.
enum JourneyRoom { case full, small, alone }

struct Journey<Content: View, Actions: View, Foot: View>: View {
    let layout: TouchLayout
    let stage: StageDirector
    var room = JourneyRoom.full
    /// Le haut du texte, s'il n'est pas celui de sa place.
    var top: CGFloat?
    /// Ce que d'autres repères prennent en bas.
    var low: CGFloat = 0
    /// Sur iPad, tout au milieu (le viseur).
    var centered = false
    var back: (() -> Void)?
    @ViewBuilder let content: () -> Content
    @ViewBuilder let actions: () -> Actions
    @ViewBuilder let foot: () -> Foot
    @State private var needed: CGFloat = 0
    @State private var buttons: CGFloat = 0
    /// Le bloc a rapetissé. Le texte, plus large, tiendrait peut-être de nouveau : on ne revient pas, la page hésiterait.
    @State private var shrunk = false
    @State private var id = UUID()
    /// Le haut du clavier de l'écran, s'il est sorti.
    @State private var keyboard: CGFloat = .infinity
    @Environment(\.knUnit) private var u

    private func frame(small: Bool) -> CGRect {
        var r = away ? layout.alone(centered) : layout.journey(small: small || room == .small)
        if let top { let y = layout.point(0, top).y; r.size.height += r.minY - y; r.origin.y = y }
        r.size.height -= low * u
        r.size.height = min(r.height, max(0, keyboard - 10 * u - r.minY))
        return r
    }
    /// Au téléphone, une page un peu trop longue descend vers le trait d'accueil avant que le bloc rapetisse.
    private var spare: CGFloat { layout.isPhone && keyboard == .infinity ? max(0, min(20 * u, max(layout.insets.bottom, 16 * u) + low * u - (low > 0 ? 28 : 8) * u)) : 0 }
    /// En très grand texte, une page longue prend aussi la place du bloc.
    private var away: Bool { room == .alone || layout.isPhone && layout.large && needed > layout.journey(small: true).height }
    private var small: Bool { room == .small || room == .full && (shrunk || tooLong) }
    private var tooLong: Bool { needed > frame(small: false).height + spare + 1 }

    var body: some View {
        let full = frame(small: small), r = CGRect(origin: full.origin, size: CGSize(width: full.width, height: needed <= full.height + spare ? max(full.height, needed) : full.height))
        ZStack(alignment: .topLeading) {
            // Couché, la place est comptée : à deux points près, un bouton serait déjà entamé.
            let over = needed > r.height + (layout.form == .lying ? -3 : 1)
            // Les boutons restent à l'écran, entiers : c'est le texte qui défile. Le clavier sorti, le champ passe avant.
            let pinned = over && buttons > 1 && r.height - buttons > (keyboard == .infinity ? 48 : 110) * u
            let side: HorizontalAlignment = !layout.isPhone && centered ? .center : .leading
            VStack(alignment: side, spacing: 10 * u) {
                ScrollView(.vertical) {
                    VStack(alignment: side, spacing: 0) {
                        VStack(alignment: side, spacing: 0, content: content)
                        if !pinned {
                            if layout.isPhone { Spacer(minLength: 14 * u) }
                            row
                        }
                        foot()
                    }
                    .frame(minHeight: pinned ? 0 : r.height, alignment: layout.isPhone || layout.form == .tabletUp ? .topLeading : .leading)
                    .frame(width: r.width, alignment: .leading)
                }
                .knPlainEdges()
                .scrollBounceBehavior(.basedOnSize)
                .modifier(ScrollHint(on: over))
                if pinned { row }
            }
            .background(alignment: .topLeading) { measure.frame(width: r.width, alignment: .leading) }
            .frame(width: r.width, height: r.height, alignment: .topLeading)
            .offset(x: r.minX, y: r.minY)
            if let back {
                KNButton(Ecran.link("start.common.back"), icon: .retour, kind: .bare, padding: 12, iconScale: 0.9, action: back)
                    .fixedSize()
                    .keyboardShortcut(.cancelAction)
                    .padding(.leading, layout.isPhone ? (layout.size.width - layout.width) / 2 + 8 * u : layout.point(26, 0).x)
                    .padding(.top, layout.isPhone ? layout.origin.y + 48 * u : max(layout.insets.top - 2, layout.point(0, layout.form == .tabletUp ? 56 : 24).y))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .onChange(of: PlaceKey(layout: layout, small: small, away: away), initial: true) { _, k in stage.pagePlace(k.away ? k.layout.away : k.layout.block(k.small ? .small : .journey), owner: id) }
        .onDisappear { stage.pagePlace(nil, owner: id) }
        .onChange(of: layout) { shrunk = false }
        .onChange(of: tooLong) { _, on in if on, keyboard == .infinity { shrunk = true } }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { n in
            guard let f = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
            withAnimation(.easeOut(duration: 0.25)) { keyboard = f.minY >= layout.size.height || f.height < 80 ? .infinity : f.minY }
        }
    }

    @ViewBuilder private var row: some View {
        if layout.flat { KNShareRow(spacing: 8 * u, wraps: true, line: 8 * u) { actions() } } else if layout.isPhone { VStack(spacing: 8 * u, content: actions) } else {
            // Trop larges côte à côte, l'un sous l'autre.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: (layout.form == .lying ? 8 : 10) * u, content: actions)
                VStack(alignment: centered ? .center : .leading, spacing: 8 * u, content: actions)
            }
            .padding(.top, (layout.form == .lying ? 14 : 28) * u)
        }
    }

    /// La page entière, cachée : la hauteur dont elle a besoin, et celle de ses boutons.
    private var measure: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 0, content: content)
            if layout.isPhone { Color.clear.frame(height: 14 * u) }
            row.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { buttons = $0 }
            foot()
        }
        .fixedSize(horizontal: false, vertical: true)
        .hidden()
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { needed = $0 }
        .environment(\.knDefaultKeys, false)
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }
}

/// Une page qui défile le montre : son bas s'estompe tant qu'il reste à lire, et la barre de défilement passe à l'arrivée.
struct ScrollHint: ViewModifier {
    let on: Bool
    @State private var more = false
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        content
            .scrollIndicators(on ? .visible : .hidden)
            .scrollClipDisabled(!on)
            .scrollIndicatorsFlash(trigger: on)
            .onScrollGeometryChange(for: Bool.self) { $0.contentSize.height - $0.containerSize.height - $0.contentOffset.y > 4 } action: { _, m in more = m }
            .mask {
                VStack(spacing: 0) {
                    Color.black
                    LinearGradient(colors: [.black, .black.opacity(on && more ? 0 : 1)], startPoint: .top, endPoint: .bottom).frame(height: 30 * u)
                }
                // Rien n'est coupé sur les côtés.
                .padding(.horizontal, -40 * u)
            }
    }
}

/// La plus grande hauteur vue ; un autre écran ou un autre texte la remesure.
struct Tallest: ViewModifier {
    @Binding var height: CGFloat
    let layout: TouchLayout
    var words = ""
    private struct Seen: Equatable { let height: CGFloat, layout: TouchLayout, words: String }
    func body(content: Content) -> some View {
        content.onGeometryChange(for: Seen.self) { Seen(height: $0.size.height, layout: layout, words: words) } action: { old, new in
            height = old.layout == new.layout && old.words == new.words ? max(height, new.height) : new.height
        }
    }
}

private struct PlaceKey: Equatable { let layout: TouchLayout, small: Bool, away: Bool }

/// Le grand titre d'un parcours, à la taille de l'écran.
struct JourneyTitle: View {
    let text: String
    let layout: TouchLayout
    var large: CGFloat?
    init(_ text: String, _ layout: TouchLayout, size: CGFloat? = nil) { self.text = text; self.layout = layout; large = size }
    @Environment(\.knUnit) private var u
    var body: some View {
        let (usual, leading): (CGFloat, CGFloat) = switch layout.form { case .phone: (29, 1.08); case .lying: (28, 1.04); default: (44, 1.04) }
        let size = large ?? usual
        ComputerName(text, size: size, width: layout.journey(small: false).width / u - (layout.isPhone ? 3 : 0), leading: leading, tracking: -0.028, lines: 9)
            .padding(.leading, layout.isPhone ? 0.03 * size * u : 0)
    }
}

/// La phrase sous le titre.
struct JourneyLead: View {
    let text: String
    let layout: TouchLayout
    var color: Color?
    var size: CGFloat?
    @Environment(\.knUnit) private var u
    var body: some View {
        let (usual, top): (CGFloat, CGFloat) = switch layout.form { case .phone: (16, 10); case .lying: (15.5, 8); default: (17.5, 14) }
        let size = self.size ?? usual
        KNText(text, .body(size), color: color)
            .frame(maxWidth: 56 * KNText.width("0", .body(size)) * u, alignment: .leading)
            .padding(.top, top * u)
    }
}

/// Un grand bouton d'un parcours : toute la largeur au téléphone.
struct JourneyButton: View {
    let action: HomeAction
    let layout: TouchLayout
    /// Entrée le choisit, s'il est le premier.
    var keys = true
    @Environment(\.listGate) private var gate
    @Environment(\.knUnit) private var u
    var body: some View {
        let phone = layout.isPhone, lying = layout.form == .lying
        KNButton(action.title, icon: action.icon, kind: action.kind == .primary ? .primary : action.kind == .bare ? .bare : .outline, size: lying || action.kind == .bare ? .regular : .large,
                 padding: phone ? 14 : lying ? 16 : nil, height: phone ? (action.kind == .bare ? 46 : 52) : lying ? 44 : nil, wide: phone) { gate.run(action.run) }
            .fixedSize(horizontal: !phone, vertical: true)
            .disabled(!action.enabled)
            .modifier(DefaultKey(on: keys && action.kind == .primary))
    }
}

// MARK: - Pendant une connexion

/// Ce que dit l'écran d'une session tant que l'image n'est pas là, ou plus là.
struct SessionPage: View {
    @ObservedObject var session: SessionController
    let layout: TouchLayout
    let stage: StageDirector

    var body: some View { StagePageView(page: session.stagePage, titles: session.stageTitles, layout: layout, stage: stage) }
}

struct ConsolePage: View {
    @ObservedObject var session: PlayStationSession
    let layout: TouchLayout
    let stage: StageDirector
    var body: some View { StagePageView(page: session.stagePage, titles: false, layout: layout, stage: stage) }
}

struct StagePageView: View {
    let page: StagePage
    let titles: Bool
    let layout: TouchLayout
    let stage: StageDirector

    var body: some View {
        ZStack(alignment: .topLeading) {
            switch page {
            case let .steps(steps): TouchSteps(steps: steps, layout: layout, stage: stage, titles: titles).transition(.opacity)
            case let .problem(problem): TouchProblem(problem: problem, layout: layout, stage: stage).transition(.opacity)
            case let .lend(facts): TouchLendPage(facts: facts, layout: layout, stage: stage).transition(.opacity)
            case let .farewell(facts, picture): TouchFarewell(facts: facts, picture: picture, layout: layout).transition(.opacity)
            case .none, .ended: Color.clear.allowsHitTesting(false)
            }
        }
        .animation(.linear(duration: 0.18), value: page.id)
    }
}

/// Le nom de l'ordinateur, les trois étapes et « Annuler ». Chaque ligne garde
/// sa hauteur, avec ou sans précision : « Annuler » ne bouge jamais.
struct TouchSteps: View {
    let steps: ConnectionSteps
    let layout: TouchLayout
    let stage: StageDirector
    /// L'accueil d'où l'on part avait sa rangée de titres : le bloc est plus haut.
    var titles = false
    /// La plus grande hauteur vue : une précision qui paraît ne fait pas redescendre la page ensuite.
    @State private var said: CGFloat = 0
    @State private var button: CGFloat = 0
    @State private var id = UUID()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        switch layout.form {
        case .phone: page(top: titles ? 350 : 424, size: 28, text: 17, row: 3.9, width: 300 / 17).padding(.horizontal, 24 * u)
        case .tabletUp: page(top: titles ? 480 : 590, size: 34, text: 19, row: 2.85, width: 21)
        case .lying, .tablet:
            // Couché, le bloc de l'accueil rejoint le milieu, face aux étapes.
            let small = layout.form == .lying
            Journey(layout: layout, stage: stage) {
                JourneyTitle(steps.title, layout)
                if let d = steps.detail { KNText(d, .body(), color: kn.muted, maxLines: 1).padding(.top, 2 * u) }
                list(text: small ? 15.5 : 19, row: small ? 2.7 : 2.85, width: small ? 26 : 25).padding(.top, (small ? 14 : 20) * u).padding(.bottom, small ? 0 : -16 * u)
            } actions: {
                JourneyButton(action: HomeAction(id: "cancel", title: Ecran.link("connection.cancel"), run: steps.cancel), layout: layout)
            } foot: { EmptyView() }
        }
    }

    private func page(top: CGFloat, size: CGFloat, text: CGFloat, row: CGFloat, width: CGFloat) -> some View {
        let from = layout.point(0, top).y, above = layout.insets.top + 12 * u, bottom = layout.size.height - max(layout.insets.bottom, 16 * u)
        let at = layout.lifted(stage.home, top: from, needs: said + button, above: above, bottom: bottom), room = max(0, bottom - at.top)
        // Un écran court : la page remonte, le bloc rapetisse ; puis les étapes défilent. « Annuler » reste toujours là, entier.
        return VStack(spacing: 0) {
            if said + button > room + 1 {
                ScrollView(.vertical) { words(size: size, text: text, row: row, width: width) }.knPlainEdges().modifier(ScrollHint(on: true))
                cancel.padding(.top, 8 * u)
            } else {
                words(size: size, text: text, row: row, width: width)
                cancel
            }
        }
        .frame(maxWidth: .infinity, maxHeight: said + button > room + 1 ? room : nil)
        .padding(.top, at.top)
        .onChange(of: at.top, initial: true) { _, y in if y < from { stage.pagePlace(at.place, owner: id) } else { stage.pagePlace(nil, owner: id) } }
        .onDisappear { stage.pagePlace(nil, owner: id) }
    }

    private func words(size: CGFloat, text: CGFloat, row: CGFloat, width: CGFloat) -> some View {
        VStack(spacing: 0) {
            CenteredName(name: steps.title, size: size, leading: 1.45, tracking: -0.018)
            if let d = steps.detail { KNText(d, .body(), color: kn.muted, maxLines: 1, align: .center).padding(.top, 4 * u) }
            list(text: text, row: row, width: width).padding(.top, 20 * u).padding(.bottom, 12 * u)
        }
        .frame(maxWidth: .infinity)
        .modifier(Tallest(height: $said, layout: layout))
    }

    private var cancel: some View {
        KNButton(Ecran.link("connection.cancel"), action: steps.cancel).fixedSize().keyboardShortcut(.cancelAction)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { button = $0 }
    }

    @ViewBuilder private func list(text: CGFloat, row: CGFloat, width: CGFloat) -> some View {
        let least = layout.isPhone ? min(width, (layout.width / u - 48) / text) : width, narrow = least < width
        switch steps.source {
        case let .live(s): CrystalStepsReader(s) { StepList(moment: $0, steps: steps, text: text, row: row, width: least, grows: narrow) }
        case let .still(m): StepList(moment: m, steps: steps, text: text, row: row, width: least, grows: narrow)
        }
    }
}

struct TouchProblem: View {
    let problem: SessionProblem
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @State private var gate = ListGate()

    var body: some View {
        Journey(layout: layout, stage: stage) {
            JourneyName(name: problem.name, dot: problem.dot)
            JourneyTitle(problem.title, layout)
            if let lead = problem.lead { JourneyLead(text: lead, layout: layout) }
            if !problem.checks.isEmpty {
                VStack(alignment: .leading, spacing: 9 * u) {
                    KNText(Ecran.link("start.failed.thingsToCheck"), .body(16, weight: 600), maxLines: 1)
                    CheckList(items: problem.checks, wrap: .plain, color: kn.overPicture ? kn.text : kn.textSecond)
                }
                .padding(.top, (layout.isPhone ? 18 : layout.form == .lying ? 12 : 24) * u)
            }
        } actions: {
            ForEach(problem.actions) { JourneyButton(action: $0, layout: layout) }
        } foot: {
            if problem.journal { JournalLink(size: layout.isPhone ? 14.5 : 15.5).padding(.top, (layout.isPhone ? 10 : 18) * u).frame(maxWidth: layout.isPhone ? .infinity : nil) }
        }
        // Elle arrive pendant qu'on joue : ses boutons attendent une demi-seconde.
        .environment(\.listGate, gate)
        .onChange(of: problem.title, initial: true) { _, t in gate.show([t]) }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }
}

// MARK: - Mot de passe changé, Station réinstallée

struct TouchPassword: View {
    let host: Host
    let app: AppModel
    let layout: TouchLayout
    let stage: StageDirector
    @State private var password = ""
    @State private var visible = false
    @State private var checking = false
    @State private var refused = false
    @State private var asked = AskTurn()
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.\(k)", v) }

    var body: some View {
        Journey(layout: layout, stage: stage, back: { app.homePage = .home }) {
            JourneyName(name: host.name)
            JourneyTitle(t("passwordChanged.thePasswordHasChanged"), layout)
            JourneyLead(text: t("passwordChanged.noLongerAcceptsTheOne", ["n": host.name]), layout: layout)
            VStack(alignment: .leading, spacing: 0) {
                KNText(t("passwordChanged.newPassword"), .custom(14.5, weight: 600)).padding(.bottom, 7 * u).accessibilityHidden(true)
                field
                KNText(refused ? t("credentials.passwordRefusedCheckTheCapital") : t("credentials.thisDeviceKeepsItIn"), .body(14.5), color: refused ? kn.bad : kn.muted)
                    .padding(.top, 7 * u)
            }
            .frame(maxWidth: layout.isPhone ? .infinity : 420 * u, alignment: .leading)
            .padding(.top, (layout.isPhone ? 18 : 24) * u)
        } actions: {
            JourneyButton(action: HomeAction(id: "connect", title: Ecran.link("home.connect"), kind: .primary, enabled: !password.isEmpty && !checking, run: save), layout: layout)
            JourneyButton(action: HomeAction(id: "code", title: t("passwordChanged.askForAccessWithA")) {
                app.homePage = .home
                app.askWithCode(Candidate(name: host.name, address: host.address, port: host.consolePort, expected: host.consoleFingerprint))
            }, layout: layout)
        } foot: { EmptyView() }
        .onDisappear { asked.leave() }
    }

    private var field: some View {
        Group {
            if visible { TextField("", text: $password).autocorrectionDisabled().textInputAutocapitalization(.never) } else { SecureField("", text: $password) }
        }
        .textFieldStyle(.plain)
        .textContentType(.password)
        .submitLabel(.go)
        .onSubmit(save)
        .font(Font(KNStyle.body(17).scaled(u).font()))
        .foregroundStyle(kn.text)
        .focused($focused)
        .padding(.leading, 16 * u).padding(.trailing, 104 * u)
        .frame(height: 50 * u)
        .background {
            let r = RoundedRectangle(cornerRadius: 10 * u, style: .circular)
            r.fill(kn.band.opacity(kn.overPicture ? 0.82 : 1)).overlay { r.strokeBorder(refused ? kn.bad : kn.lineStrong, lineWidth: refused ? 1.5 : 1) }
        }
        .contentShape(Rectangle())
        .onTapGesture { focused = true }
        .overlay(alignment: .trailing) {
            KNPressable(action: { visible.toggle() }, radius: 8 * u) { _ in
                KNText(t(visible ? "common.hide" : "common.show"), .custom(14.5, weight: 600), color: kn.textSecond, maxLines: 1)
                    .padding(.horizontal, 14 * u).frame(height: 44 * u)
            }
            .fixedSize()
            .padding(.trailing, 4 * u)
        }
        .knFocusRing(focused && !password.isEmpty, radius: 10 * u, gap: 1)
        .accessibilityLabel(Text(verbatim: t("passwordChanged.newPassword")))
    }

    private func save() {
        guard !password.isEmpty, !checking else { return }
        checking = true
        refused = false
        let asked = asked, mine = asked.ask()
        Task {
            await app.store.replacePassword(password, for: host)
            checking = false // Toujours : au retour, « Se connecter » répond.
            // Revenu en arrière pendant la vérification : la réponse n'ouvre plus rien.
            guard asked.current(mine), app.homePage == .password(host.id), app.journey.page == nil else { return }
            if app.store.status[host.id]?.problem == .passwordRefused { refused = true; return }
            focused = false
            app.homePage = .home
            if app.store.status[host.id]?.online == true, app.store.status[host.id]?.problem == nil, let h = app.store.host(host.id) { app.connect(h) }
        }
    }
}

struct TouchReinstalled: View {
    let host: Host
    let app: AppModel
    let layout: TouchLayout
    let stage: StageDirector
    @State private var compare = false
    @State private var presented: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.reinstalled.\(k)", v) }

    var body: some View {
        Journey(layout: layout, stage: stage, back: { app.homePage = .home }) {
            JourneyName(name: host.name)
            JourneyTitle(t("thisDeviceNoLongerRecognises", ["n": host.name]), layout)
            JourneyLead(text: t("thatsNormalIfYouReinstalled"), layout: layout)
            VStack(alignment: .leading, spacing: 0) {
                KNPressable(action: { compare.toggle() }) { _ in
                    HStack(spacing: 10 * u) {
                        KNText(t("compareBeforeAndNow"), .body(16, weight: 600))
                        KNIcon(.bas, side: KNIcon.side(for: 13) * u).rotationEffect(.degrees(compare ? 180 : 0)).animation(.easeInOut(duration: 0.2), value: compare)
                    }
                    .frame(minHeight: 44 * u)
                }
                .fixedSize(horizontal: !layout.large, vertical: true)
                .accessibilityLabel(Text(verbatim: t("compareBeforeAndNow")))
                KNExpand(open: compare) {
                    VStack(alignment: .leading, spacing: 10 * u) {
                        row(t("before"), host.consoleFingerprint)
                        row(t("now"), presented)
                    }
                    .padding(.top, 8 * u).padding(.bottom, 2 * u)
                }
            }
            .padding(.top, (layout.isPhone ? 18 : 24) * u)
        } actions: {
            JourneyButton(action: HomeAction(id: "trust", title: t("iReinstalledIt"), kind: .primary, enabled: presented != nil) {
                guard let presented else { return }
                app.store.trust(fingerprint: presented, for: host)
                app.homePage = .home
            }, layout: layout, keys: false)
            JourneyButton(action: HomeAction(id: "no", title: t("dontConnect")) { app.homePage = .home }, layout: layout)
        } foot: { EmptyView() }
        .task { presented = await app.store.presentedFingerprint(of: host) }
    }

    @ViewBuilder private func row(_ label: String, _ fingerprint: String?) -> some View {
        let name = KNText(label, .body(), color: kn.muted, maxLines: 1), groups = FingerprintGroups(fingerprint: fingerprint, size: 17)
        Group {
            if layout.isPhone { VStack(alignment: .leading, spacing: 6 * u) { name; groups } }
            else { HStack(spacing: 0) { name.frame(width: 110 * u, alignment: .leading); groups } }
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Sans aucun ordinateur

struct TouchEmpty: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    let found: FoundComputers.Item?
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.emptyHome.\(k)", v) }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Journey(layout: layout, stage: stage) {
                if let found {
                    JourneyTitle(t("isNearby", ["n": found.name]), layout)
                    if layout.form != .lying { JourneyLead(text: t("kybernowStationIsInstalledOn"), layout: layout, color: kn.textSecond) }
                } else {
                    JourneyTitle(t("findYourComputers"), layout)
                    if layout.form != .lying { JourneyLead(text: t("withAKybernowAccountYour"), layout: layout, color: kn.textSecond) }
                }
            } actions: {
                if let found {
                    JourneyButton(action: HomeAction(id: "add", title: t("add", ["n": found.name]), kind: .primary) { app.add(link: found.candidate) }, layout: layout)
                    JourneyButton(action: HomeAction(id: "join", title: Ecran.link("home.join")) { app.join() }, layout: layout)
                } else {
                    JourneyButton(action: HomeAction(id: "account", title: accounts.signingIn ? Ecran.link("start.account.signingIn") : accounts.signInTitle, kind: .primary, enabled: !accounts.signingIn) { accounts.signInMain() }, layout: layout)
                    JourneyButton(action: HomeAction(id: "create", title: Ecran.link("start.account.createAnAccount")) { app.welcome.createAccount() }, layout: layout)
                }
            } foot: { others }
            RoundButton(icon: .reglages, label: Ecran.link("home.settings")) { app.openSettings() }
                .padding(.top, layout.isPhone ? layout.origin.y + 48 * u : max(layout.insets.top, layout.point(0, 14).y))
                .padding(.trailing, max(layout.insets.trailing, 12 * u))
                .frame(maxWidth: .infinity, alignment: .topTrailing)
        }
    }

    private var others: some View {
        VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(kn.line).frame(height: 1)
            if found != nil {
                OptionRow(icon: .accounts, title: accounts.signInTitle, text: Ecran.link("start.add.yourComputersArriveByThemselves"), low: layout.isPhone) { accounts.signInMain() }
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 14 * u)
            } else {
                if layout.form != .lying { KNText(t("orWithoutAnAccount"), .body(15), color: kn.muted).padding(.top, (layout.isPhone ? 14 : 20) * u).padding(.bottom, 10 * u) }
                let rows = layout.isPhone ? AnyLayout(VStackLayout(spacing: 8 * u)) : AnyLayout(HStackLayout(spacing: 8 * u))
                rows {
                    OptionRow(icon: .plus, paired: !layout.isPhone, title: t("addAComputer"), text: t("searchingThisNetwork"), waiting: true, low: layout.isPhone, terse: layout.form == .lying) { app.add() }
                    OptionRow(icon: .code, paired: !layout.isPhone, title: t("joinWithACode"), text: Ecran.link("start.add.someoneIsSharingOrLending"), low: layout.isPhone, terse: layout.form == .lying) { app.join() }
                }
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, layout.form == .lying ? 12 * u : 0)
            }
        }
        .padding(.top, (layout.isPhone ? 14 : layout.form == .lying ? 12 : 28) * u)
    }
}
