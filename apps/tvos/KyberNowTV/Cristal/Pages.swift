// Les pages à côté du bloc, à la télé : les étapes de la connexion, un échec et
// quoi faire, un mot de passe changé, une Station réinstallée, l'accueil sans
// ordinateur (maquettes : `tv.connexion`, scènes `ajouter` et `bienvenue`).

import KyberKit
import SwiftUI

// MARK: - Le cadre d'un parcours

/// Un titre, une phrase, des gestes : centrés en hauteur, face au bloc.
struct TVColumn<Content: View>: View {
    let layout: TVLayout
    let stage: StageDirector
    /// Le bloc plus petit, la colonne plus large.
    var small = false
    /// Le bouton qui a le focus à l'arrivée.
    let first: String
    /// Ce que visent les boutons, quand cela peut changer tout seul.
    var target = ""
    var back: (() -> Void)?
    /// « Retour », en haut. Faux : la page dit déjà comment en sortir ; la touche marche quand même.
    var hint = true
    /// Un QR code à la place du bloc : son lien, et ce qu'il ouvre.
    var card: (link: String, label: String)?
    let focus: FocusState<String?>.Binding
    @ViewBuilder let content: () -> Content
    @State private var tv = TVFocus()
    @State private var owner = UUID()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let x = TVLayout.column(u, small: small)
        ZStack(alignment: .topLeading) {
            if let card { TVQRCard(link: card.link, label: card.label).tvBesideText(x) }
            VStack(alignment: .leading, spacing: 0, content: content)
                .tvFits(960)
                .frame(width: 1810 - x, height: 960, alignment: .leading)
                .padding(.leading, x).padding(.top, 60)
            if back != nil, hint {
                HStack(spacing: 12 * u) {
                    TVKey(sign: .icon(.retour))
                    KNText(Ecran.link("start.common.back"), .body(26), color: kn.textSecond, maxLines: 1)
                }
                .padding(.leading, 90 * u).padding(.top, 58 * u)
                .accessibilityHidden(true)
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .environment(\.tvFocus, tv)
        .defaultFocus(focus, first)
        // Pendant qu'on lit, le focus ne part pas sur un autre bouton.
        .tvKeepsFocus(focus, first, once: true)
        .onChange(of: first + target) { _, _ in tv.settles() }
        .onExitCommand(perform: back)
        .onAppear {
            stage.pagePlace(card != nil ? layout.away : layout.block(small ? .small : .journey), owner: owner)
            // Un appui parti de la page d'avant ne choisit rien ici.
            tv.settles()
            #if DEBUG
            if TVVitrine.on { tv.shown = TVVitrineState.focus ?? first }
            #endif
        }
        #if DEBUG
        .onChange(of: first) { _, id in if TVVitrine.on { tv.shown = TVVitrineState.focus ?? id } }
        #endif
        .onChange(of: layout) { _, l in stage.pagePlace(card != nil ? l.away : l.block(small ? .small : .journey), owner: owner) }
        .onDisappear { stage.pagePlace(nil, owner: owner) }
    }
}

extension TVQRCard {
    /// À la place du bloc, à gauche du texte : plus petit quand le texte grandit.
    func tvBesideText(_ x: CGFloat) -> some View {
        let k = min(1, (x - 150) / 520), side = 520 * k
        return environment(\.knUnit, k).padding(.leading, min(180, x - 50 - side)).padding(.top, 280 + (520 - side) / 2)
    }
}

/// Une liste qui peut dépasser la page : elle défile avec le focus, à sa hauteur tant qu'elle tient.
struct TVRoll<Content: View>: View {
    @ViewBuilder let content: () -> Content
    @State private var tall: CGFloat?
    @Environment(\.knUnit) private var u
    var body: some View {
        ScrollView(.vertical) {
            content().padding(10 * u)
                .background { GeometryReader { g in Color.clear.onChange(of: g.size.height, initial: true) { _, h in tall = h } } }
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: tall)
        .padding(-10 * u)
    }
}

struct TVHeadline: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { ComputerName(text, size: 72, width: 960, leading: 1.04, tracking: -0.03, lines: 3) }
}

struct TVLead: View {
    let text: String
    var color: Color?
    init(_ text: String, color: Color? = nil) { (self.text, self.color) = (text, color) }
    @Environment(\.knUnit) private var u
    /// 52 caractères de large au plus (`max-width: 52ch`).
    private static let width = 52 * KNText.width("0", .body(31))
    var body: some View {
        KNText(text, .body(31), color: color).frame(maxWidth: Self.width * u, alignment: .leading).padding(.top, 22 * u)
    }
}

struct TVWho: View {
    let name: String
    var dot = KNDot.State.warning
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 16 * u) {
            KNDot(state: dot, text: 28 * u)
            KNText(name, .body(28, weight: 600), maxLines: 1)
        }
        .padding(.bottom, 18 * u)
        .accessibilityElement(children: .combine)
    }
}

/// Une autre façon de faire : un picto, un titre, une phrase, une flèche.
struct TVOption: View {
    let id: String
    let focus: FocusState<String?>.Binding
    let icon: KN.Icon
    let title: String
    let text: String
    var waiting = false
    var height: CGFloat = 112
    var trailing = KN.Icon.suite
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        TVPress(id: id, focus: focus, action: action) { on in
            let ink = on ? KN.color(0x05070A) : kn.text, soft = on ? KN.color(0x3E4B55) : kn.overPicture ? kn.muted : kn.solid.muted, r = RoundedRectangle(cornerRadius: 18 * u, style: .circular)
            HStack(spacing: 26 * u) {
                KNIcon(icon, side: KNIcon.side(for: 32) * u, color: on ? KN.color(0x5340E6) : kn.accent)
                VStack(alignment: .leading, spacing: 4 * u) {
                    KNText(title, .custom(30, weight: 620, leading: 1.25), color: ink, maxLines: 1)
                    HStack(spacing: 13 * u) {
                        if waiting { KNDot(state: .waiting, text: 25 * u) }
                        KNText(text, .body(25, leading: 1.3), color: soft, maxLines: 1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNIcon(trailing, side: KNIcon.side(for: 22) * u, color: soft)
            }
            .padding(.leading, 28 * u).padding(.trailing, 32 * u)
            .frame(minHeight: height * u)
            .background { on ? r.fill(KN.color(0xE3EDF0)) : r.fill(kn.surface.opacity(0.62)) }
            .overlay { if !on { r.strokeBorder(kn.overPicture ? kn.line : kn.solid.line, lineWidth: 1) } }
            .environment(\.knTextShadowOff, true)
        }
        .accessibilityLabel(Text(verbatim: title))
        .accessibilityHint(Text(verbatim: text))
    }
}

// MARK: - Pendant une connexion

/// Ce que dit l'écran d'une session tant que l'image n'est pas là, ou plus là.
struct TVSessionPage: View {
    @ObservedObject var session: SessionController
    let layout: TVLayout
    let stage: StageDirector
    var body: some View { TVStagePage(page: session.stagePage, titles: session.stageTitles, edge: session.near?.place, layout: layout, stage: stage) }
}

struct TVStagePage: View {
    let page: StagePage
    /// L'accueil d'où l'on part avait sa rangée de titres : le bloc est en haut à gauche.
    let titles: Bool
    /// Au bout d'un ajout : au milieu du parcours.
    var journey = false
    /// À côté d'une stèle.
    var console = false
    /// Le bloc se tient au bord de l'écran, de ce côté de l'ordinateur.
    var edge: NearPlace?
    let layout: TVLayout
    let stage: StageDirector

    var body: some View {
        ZStack(alignment: .topLeading) {
            switch page {
            case let .steps(steps):
                if journey { TVJourneySteps(steps: steps, layout: layout, stage: stage).transition(.opacity) }
                else if stage.fromShelf { TVStartSteps(steps: steps).environment(\.knUnit, 1).transition(.opacity) }
                else { TVSteps(steps: steps, titles: titles, lead: edge == .left ? 200 : console ? 760 : titles ? 706 : 830).transition(.opacity) }
            case let .problem(p): TVProblem(problem: p, layout: layout, stage: stage).transition(.opacity)
            case let .lend(f): TVLendPage(facts: f, layout: layout, stage: stage).transition(.opacity)
            case let .farewell(f, picture): TVFarewell(facts: f, picture: picture, layout: layout, stage: stage).transition(.opacity)
            case .none, .ended: Color.clear.allowsHitTesting(false)
            }
        }
        .animation(.linear(duration: 0.18), value: page.id)
    }
}

/// Le nom, les trois étapes et « Annuler ». Chaque ligne garde sa hauteur, avec
/// ou sans précision : « Annuler » ne bouge jamais.
private struct TVSteps: View {
    let steps: ConnectionSteps
    let titles: Bool
    let lead: CGFloat
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ComputerName(steps.title, size: 84, width: min(titles ? 1118 : 994, 1824 / u - lead), leading: 1, tracking: -0.032).padding(.top, 14 * u)
            if let d = steps.detail { KNText(d, .body(30), color: kn.textSecond, maxLines: 1).padding(.top, 14 * u) }
            TVStepList(steps: steps).padding(.top, 34 * u).padding(.bottom, 26 * u)
            TVPress(id: "annuler", focus: $focus, action: steps.cancel) { on in
                HStack(spacing: 12 * u) {
                    TVKey(sign: .icon(.retour))
                    KNText(Ecran.link("connection.cancel"), .body(26), color: kn.textSecond, maxLines: 1).fixedSize()
                }
                .padding(.leading, 14 * u).padding(.trailing, 24 * u)
                .frame(height: 68 * u)
                .knFocusRing(on, radius: 12 * u)
            }
            .accessibilityLabel(Text(verbatim: Ecran.link("connection.cancel")))
            .padding(.leading, -14 * u)
        }
        .padding(.leading, lead * u).padding(.top, (titles ? 190 : 300) * u)
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, "annuler")
        .tvKeepsFocus($focus, "annuler")
        .onExitCommand(perform: steps.cancel)
        .onAppear {
            // Le second appui d'un double appui sur « Se connecter » n'annule rien.
            tv.settles()
            #if DEBUG
            if TVVitrine.on { tv.shown = "annuler" }
            #endif
        }
    }
}

/// La connexion demandée depuis le Top Shelf, l'app fermée : le bloc reste où le système l'a montré, les étapes dessous.
private struct TVStartSteps: View {
    let steps: ConnectionSteps
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                KNText(steps.title, .custom(47.5, weight: 660, width: 112, leading: 1.15, tracking: -0.02), maxLines: 1).frame(maxWidth: 1500)
                TVStepList(steps: steps, text: 29.45, row: 2, width: 11.9).padding(.top, 20 * u)
            }
            .frame(width: 1920).padding(.top, 839 * u)
            TVPress(id: "annuler", focus: $focus, action: steps.cancel) { on in
                HStack(spacing: 12 * u) {
                    TVKey(sign: .icon(.retour))
                    KNText(Ecran.link("connection.cancel"), .body(26), color: kn.textSecond, maxLines: 1).fixedSize()
                }
                .padding(.leading, 14 * u).padding(.trailing, 24 * u)
                .frame(height: 68 * u)
                .knFocusRing(on, radius: 12 * u)
            }
            .accessibilityLabel(Text(verbatim: Ecran.link("connection.cancel")))
            .padding(.leading, 76 * u).padding(.top, 44 * u)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, "annuler")
        .tvKeepsFocus($focus, "annuler")
        .onExitCommand(perform: steps.cancel)
        .onAppear { tv.settles() }
    }
}

private struct TVStepList: View {
    let steps: ConnectionSteps
    var text: CGFloat = 30
    var row: CGFloat = 2.85
    var width: CGFloat = 25
    var body: some View {
        switch steps.source {
        case let .live(s): CrystalStepsReader(s) { StepList(moment: $0, steps: steps, text: text, row: row, width: width) }
        case let .still(m): StepList(moment: m, steps: steps, text: text, row: row, width: width)
        }
    }
}

private struct TVJourneySteps: View {
    let steps: ConnectionSteps
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @Environment(\.knUnit) private var u
    var body: some View {
        TVColumn(layout: layout, stage: stage, first: "annuler", focus: $focus) {
            TVHeadline(steps.title)
            TVStepList(steps: steps).padding(.top, 34 * u).padding(.bottom, 12 * u)
            TVItem(title: Ecran.link("connection.cancel"), id: "annuler", focus: $focus, action: steps.cancel)
        }
        .onExitCommand(perform: steps.cancel)
    }
}

struct TVProblem: View {
    let problem: SessionProblem
    let layout: TVLayout
    let stage: StageDirector
    @State private var gate = ListGate()
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        // « Reprendre ici » devient « Reprendre la main » au même endroit : un appui déjà parti ne change pas de sens.
        TVColumn(layout: layout, stage: stage, first: problem.actions.first?.id ?? "home", target: problem.actions.first?.title ?? "", focus: $focus) {
            TVWho(name: problem.name, dot: problem.dot)
            TVHeadline(problem.title)
            if let lead = problem.lead { TVLead(lead) }
            if !problem.checks.isEmpty {
                VStack(alignment: .leading, spacing: 14 * u) {
                    KNText(Ecran.link("start.failed.thingsToCheck"), .body(28, weight: 600), maxLines: 1)
                    TVCheckList(items: problem.checks, color: kn.text)
                }
                .padding(.top, 34 * u)
            }
            TVActions(actions: problem.actions, focus: $focus)
        }
        .id(problem.title)
        // Parti du jeu au moment de la coupure, Retour ne ferme pas ce qu'on n'a pas lu.
        .onExitCommand { gate.run { problem.actions.first { $0.id == "home" }?.run() } }
        .onAppear { gate.show([problem.title]) }
        .accessibilityAddTraits(.isModal)
    }
}

/// Les gestes d'une page, côte à côte.
struct TVActions: View {
    let actions: [HomeAction]
    let focus: FocusState<String?>.Binding
    var top: CGFloat = 44
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 18 * u) {
            ForEach(actions) { TVActionItem(item: $0, focus: focus) }
        }
        .padding(.top, top * u)
        // Sur toute la largeur : on y descend aussi d'un champ à droite.
        .frame(maxWidth: .infinity, alignment: .leading)
        .focusSection()
    }
}

// MARK: - Mot de passe changé, Station réinstallée

struct TVPassword: View {
    let host: Host
    let app: AppModel
    let layout: TVLayout
    let stage: StageDirector
    #if DEBUG
    @State private var password = UserDefaults.standard.string(forKey: "demoPassword") ?? ""
    #else
    @State private var password = ""
    #endif
    @State private var checking = false
    @State private var refused = false
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.\(k)", v) }

    var body: some View {
        TVColumn(layout: layout, stage: stage, first: "mdp", back: { app.homePage = .home }, focus: $focus) {
            TVWho(name: host.name)
            TVHeadline(t("passwordChanged.thePasswordHasChanged"))
            TVLead(t("passwordChanged.noLongerAcceptsTheOne", ["n": host.name]))
            VStack(alignment: .leading, spacing: 12 * u) {
                KNText(t("passwordChanged.newPassword"), .custom(26, weight: 600), maxLines: 1)
                TVField(prompt: "", text: $password, id: "mdp", focus: $focus, ground: KN.color(0x090D12, 0.82), secure: true, bad: refused, submit: save)
                    .accessibilityLabel(Text(verbatim: t("passwordChanged.newPassword")))
                KNText(refused ? t("credentials.passwordRefusedCheckTheCapital") : t("credentials.thisDeviceKeepsItIn"), .body(25), color: refused ? kn.bad : kn.muted)
            }
            .padding(.top, 34 * u)
            TVActions(actions: [HomeAction(id: "connect", title: Ecran.link("home.connect"), kind: .primary, enabled: !password.isEmpty && !checking, run: save),
                                HomeAction(id: "code", title: t("passwordChanged.askForAccessWithA")) { app.homePage = .home; app.add(link: .init(name: host.name, address: host.address, port: host.consolePort, expected: nil)) }], focus: $focus)
        }
        .onChange(of: password) { _, _ in refused = false }
    }

    private func save() {
        guard !password.isEmpty, !checking else { return }
        checking = true
        refused = false
        Task {
            await app.store.replacePassword(password, for: host)
            #if DEBUG
            if app.store.demo { try? await Task.sleep(for: .seconds(3)) }
            #endif
            checking = false
            // Retour pendant la vérification : le mot de passe est gardé, mais la session ne s'ouvre pas.
            guard app.homePage == .password(host.id) else { return }
            if app.store.status[host.id]?.problem == .passwordRefused { refused = true; return }
            app.homePage = .home
            if app.store.status[host.id]?.online == true, app.store.status[host.id]?.problem == nil, let h = app.store.host(host.id) { app.connect(h) }
        }
    }
}

struct TVReinstalled: View {
    let host: Host
    let app: AppModel
    let layout: TVLayout
    let stage: StageDirector
    @State private var compare = false
    #if DEBUG
    @State private var presented: String? = TVVitrine.on ? "vitrine" : nil
    #else
    @State private var presented: String?
    #endif
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.reinstalled.\(k)", v) }

    var body: some View {
        TVColumn(layout: layout, stage: stage, first: "no", back: { app.homePage = .home }, focus: $focus) {
            TVWho(name: host.name)
            TVHeadline(t("thisDeviceNoLongerRecognises", ["n": host.name]))
            TVLead(t("thatsNormalIfYouReinstalled"))
            VStack(alignment: .leading, spacing: 0) {
                TVPress(id: "compare", focus: $focus, action: { compare.toggle() }) { on in
                    HStack(spacing: 18 * u) {
                        KNText(t("compareBeforeAndNow"), .body(28, weight: 600), color: on ? KN.color(0x05070A) : kn.text, maxLines: 1).environment(\.knTextShadowOff, on)
                        KNIcon(.bas, side: KNIcon.side(for: 22) * u, color: on ? KN.color(0x05070A) : kn.text).rotationEffect(.degrees(compare ? 180 : 0))
                    }
                    .padding(.horizontal, 22 * u)
                    .frame(height: 72 * u)
                    .background { if on { RoundedRectangle(cornerRadius: 12 * u, style: .circular).fill(KN.color(0xE3EDF0)) } }
                }
                .padding(.leading, -22 * u)
                .accessibilityLabel(Text(verbatim: t("compareBeforeAndNow")))
                KNExpand(open: compare) {
                    VStack(alignment: .leading, spacing: 10 * u) {
                        row(t("before"), host.consoleFingerprint)
                        row(t("now"), presented)
                    }
                    .padding(.top, 8 * u)
                }
            }
            .padding(.top, 34 * u)
            TVActions(actions: [HomeAction(id: "trust", title: t("iReinstalledIt"), kind: .primary, enabled: presented != nil) {
                guard let presented else { return }
                app.store.trust(fingerprint: presented, for: host)
                app.homePage = .home
            }, HomeAction(id: "no", title: t("dontConnect")) { app.homePage = .home }], focus: $focus)
        }
        .task {
            #if DEBUG
            if TVVitrine.on { return }
            #endif
            presented = await app.store.presentedFingerprint(of: host)
        }
    }

    private func row(_ label: String, _ fingerprint: String?) -> some View {
        HStack(spacing: 0) {
            KNText(label, .body(28), color: kn.muted, maxLines: 1).frame(width: 200 * u, alignment: .leading)
            FingerprintGroups(fingerprint: fingerprint, size: 30)
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Sans aucun ordinateur

struct TVEmpty: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    let found: FoundComputers.Item?
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.emptyHome.\(k)", v) }

    var body: some View {
        TVColumn(layout: layout, stage: stage, first: found == nil ? "account" : "add", target: found?.id ?? "", focus: $focus) {
            if let found {
                TVHeadline(t("isNearby", ["n": found.name]))
                TVLead(t("kybernowStationIsInstalledOn"), color: kn.textSecond)
                TVActions(actions: [HomeAction(id: "add", title: t("add", ["n": found.name]), kind: .primary) { app.add(link: found.candidate) },
                                    HomeAction(id: "join", title: Ecran.link("home.join")) { app.join() }], focus: $focus)
                separated {
                    TVOption(id: "account", focus: $focus, icon: .accounts, title: accounts.signInTitle, text: Ecran.link("start.add.yourComputersArriveByThemselves")) { app.journey.signIn() }
                }
            } else {
                TVHeadline(t("findYourComputers"))
                TVLead(t("withAKybernowAccountYour"), color: kn.textSecond)
                TVActions(actions: [HomeAction(id: "account", title: accounts.signInTitle, kind: .primary) { app.journey.signIn() }], focus: $focus)
                separated {
                    KNText(t("orWithoutAnAccount"), .body(27), color: kn.solid.muted, maxLines: 1).padding(.bottom, 16 * u)
                    TVOption(id: "add", focus: $focus, icon: .plus, title: t("addAComputer"), text: t("searchingThisNetwork"), waiting: true, height: 102) { app.add() }
                    TVOption(id: "join", focus: $focus, icon: .code, title: t("joinWithACode"), text: Ecran.link("start.add.someoneIsSharingOrLending"), height: 102) { app.join() }.padding(.top, 14 * u)
                }
            }
        }
        .overlay(alignment: .topTrailing) {
            // Les réglages de l'app restent à portée : langue, raccourcis, journal.
            if showsSettings {
                TVItem(title: Ecran.link("tv.home.settings"), id: "settings-app", focus: $focus, icon: .reglages, look: .bar) { app.screen = .appSettings }
                    .padding(.trailing, 86 * u).padding(.top, 46 * u)
                    .focusSection()
            }
        }
        .onAppear { app.welcome.showIfNeeded() }
    }

    private var showsSettings: Bool {
        #if DEBUG
        !TVVitrine.on
        #else
        true
        #endif
    }

    private func separated<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(kn.solid.line).frame(height: 1)
            VStack(alignment: .leading, spacing: 0, content: content).padding(.top, 34 * u)
        }
        .padding(.top, 44 * u)
        .focusSection()
    }
}

// MARK: - Avis

/// Un mot bref en bas de l'écran.
struct TVNotice: View {
    let text: String
    let icon: KN.Icon
    let warning: Bool
    @Environment(\.kn) private var kn
    var body: some View {
        HStack(spacing: 20) {
            KNIcon(icon, side: KNIcon.side(for: 28), color: warning ? kn.warn : kn.accent)
            KNText(text, .body(28, weight: 550))
        }
        .padding(EdgeInsets(top: 16, leading: 28, bottom: 16, trailing: 36))
        .frame(minHeight: 84)
        .background {
            let r = RoundedRectangle(cornerRadius: 20, style: .circular)
            r.fill(kn.surface).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) }
        }
        .frame(maxWidth: 1500)
        .fixedSize(horizontal: true, vertical: false)
        .accessibilityElement(children: .combine)
    }
}
