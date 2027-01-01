// Ce qui se lit à côté du bloc dans la fenêtre d'une session, avant et après
// l'image : les étapes de la connexion, une attente qui dure, un échec et
// quoi faire, la fin (maquettes : `link.connexion`, `link.fin`, `ajouter`).

import KyberKit
import SwiftUI

// MARK: - Un échec, et quoi faire

struct SessionProblem {
    let name: String
    var dot: KNDot.State = .warning
    let title: String
    var lead: String?
    var checks: [String] = []
    var actions: [HomeAction] = []
    /// « Envoyer le journal », sous les boutons.
    var journal = false
    /// La vie du bloc ; nil : à demi éteint, comme pour un échec.
    var life: Double?
}

extension SessionProblem {
    private static func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.\(k)", v) }

    static func backHome(_ alone: Bool, _ close: @escaping () -> Void) -> HomeAction {
        HomeAction(id: "home", title: alone ? Ecran.link("end.home") : t("common.close"), run: close)
    }

    /// L'ordinateur n'a rien répondu.
    static func silent(_ name: String, again: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: Ecran.link("errors.silent.title"), lead: t("noAnswer.hasntSentAnythingBackFor", ["n": name]),
                       checks: [t("noAnswer.itsOnAndSignedIn"), t("noAnswer.theStationIconIsNext"), t("noAnswer.thisDeviceAndTheComputer")],
                       actions: [HomeAction(id: "again", title: Ecran.link("errors.silent.action"), kind: .primary, run: again), home], journal: true)
    }

    /// Éteint ou en veille, et l'on sait le réveiller.
    static func asleep(_ name: String, wake: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: Ecran.link("errors.asleep.title"), lead: Ecran.link("errors.asleep.text"),
                       actions: [HomeAction(id: "wake", title: t("asleep.wake"), icon: .power, kind: .primary, run: wake), home])
    }

    /// Il répond, mais l'image n'arrive pas.
    static func noPicture(_ name: String, again: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: t("noPicture.thePictureIsntComingThrough"), lead: t("noPicture.theStationRestartedButThat"),
                       checks: [t("noPicture.restartTheComputerIfYoure"), t("noPicture.checkThatItsGraphicsDriver")],
                       actions: [HomeAction(id: "again", title: Ecran.link("errors.noPicture.action"), kind: .primary, run: again), home], journal: true)
    }

    /// L'accès de cet appareil a été refusé : son mot de passe a changé.
    static func password(_ name: String, enter: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: Ecran.link("errors.password.title"), lead: t("passwordChanged.noLongerAcceptsTheOne", ["n": name]),
                       actions: [HomeAction(id: "password", title: Ecran.link("errors.password.action"), kind: .primary, run: enter), home])
    }

    static func reinstalled(_ name: String, check: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: t("reinstalled.thisDeviceNoLongerRecognises", ["n": name]), lead: t("reinstalled.thatsNormalIfYouReinstalled"),
                       actions: [HomeAction(id: "check", title: t("reinstalled.compareBeforeAndNow"), kind: .primary, run: check), home])
    }

    /// L'accès hors de chez vous est coupé dans Admin.
    static func remoteOff(_ name: String, home: HomeAction) -> SessionProblem {
        var only = home
        only.kind = .primary
        return SessionProblem(name: name, title: Ecran.link("errors.remoteOff.title"), lead: Ecran.link("errors.remoteOff.text"), actions: [only])
    }

    /// L'hôte a arrêté le partage : sa phrase, et comment revenir.
    static func shareStopped(_ name: String, sentence: String, join: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        ended(name, sentence: sentence, lead: t("shareStopped.askThemForANew"), actions: [HomeAction(id: "join", title: t("join.joinWithACode"), kind: .primary, run: join), home])
    }

    /// L'hôte a retiré cet invité.
    static func shareRemoved(_ name: String, sentence: String, home: HomeAction) -> SessionProblem {
        var only = home
        only.kind = .primary
        return ended(name, sentence: sentence, lead: t("removedFromShare.theShareGoesOnWithout"), actions: [only])
    }

    /// Un autre appareil a repris la session (fonction 7, « Continuer sur un autre appareil »).
    static func elsewhere(_ name: String, device: String, back: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        // Rien n'est perdu : le bloc reste presque allumé.
        var p = ended(name, sentence: t("takenOver.theSessionHasMoved"), lead: t("takenOver.tookOverNothingIsLost", ["appareil": device, "n": name]),
                      actions: [HomeAction(id: "back", title: t("takenOver.takeBackControl"), kind: .primary, run: back), home])
        p.life = 0.75
        return p
    }

    /// Son accès a été retiré dans Admin.
    static func revoked(_ name: String, ask: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: Ecran.link("errors.revoked.title"), lead: Ecran.link("errors.revoked.text"),
                       actions: [HomeAction(id: "ask", title: t("passwordChanged.askForAccessWithA"), kind: .primary, run: ask), home])
    }

    /// Hors de chez soi, sans compte : rien ne mène à l'ordinateur.
    static func away(_ name: String, signIn: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: Ecran.link("errors.away.title"), lead: Ecran.link("errors.away.text"),
                       actions: [HomeAction(id: "account", title: Ecran.link("errors.away.action"), kind: .primary, run: signIn), home])
    }

    /// Cet appareil n'a pas de réseau.
    static func offline(_ name: String, again: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: Ecran.link("errors.network.title"), lead: Ecran.link("errors.network.text"),
                       actions: [HomeAction(id: "again", title: Ecran.link("errors.network.action"), kind: .primary, run: again), home])
    }

    /// La session s'est arrêtée après l'image ; `reason` : ce que le cœur en dit.
    static func stopped(_ name: String, reason: String, again: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: t("sessionStopped.theSessionStopped"), lead: reason,
                       actions: [HomeAction(id: "again", title: t("sessionStopped.resume"), kind: .primary, run: again), home], journal: true)
    }

    /// La connexion a échoué pour une raison que le cœur dit lui-même.
    static func failed(_ name: String, reason: String, again: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        SessionProblem(name: name, title: String(localized: "La connexion a échoué"), lead: reason,
                       actions: [HomeAction(id: "again", title: Ecran.link("home.retry"), kind: .primary, run: again), home], journal: true)
    }

    /// L'hôte a arrêté le partage, ou repris l'ordinateur : sa phrase, seule.
    static func ended(_ name: String, sentence: String, lead: String?, actions: [HomeAction]) -> SessionProblem {
        SessionProblem(name: name, dot: .off, title: sentence.hasSuffix(".") ? String(sentence.dropLast()) : sentence, lead: lead, actions: actions)
    }
}

struct ProblemColumn: View {
    let problem: SessionProblem
    let layout: HomeLayout
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        JourneyColumn(layout: layout) {
            JourneyName(name: problem.name, dot: problem.dot)
            ComputerName(problem.title, size: 44, width: 651, leading: 1.04, tracking: -0.028)
            if let lead = problem.lead { Lead(lead) }
            if !problem.checks.isEmpty {
                VStack(alignment: .leading, spacing: 9 * u) {
                    KNText(Ecran.link("start.failed.thingsToCheck"), .body(16, weight: 600), maxLines: 1)
                    CheckList(items: problem.checks, color: kn.overPicture ? kn.text : kn.textSecond)
                }
                .padding(.top, 24 * u)
            }
            HStack(spacing: 10 * u) { ForEach(problem.actions) { HeroButton(action: $0) } }
                .padding(.top, 28 * u)
            if problem.journal { JournalLink().padding(.top, 18 * u) }
        }
        .accessibilityElement(children: .contain)
    }
}

/// « Envoyer le journal » : le lien vers la feuille d'envoi du système.
struct JournalLink: View {
    var size: CGFloat = 15.5
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: { (AppModel.shared as AppModel?)?.sendJournal() }) { s in
            KNText(Ecran.link("start.common.sendTheLog"), .custom(size, weight: 600), color: kn.accent, maxLines: 1)
                .overlay(alignment: .bottom) { if s.hover { Rectangle().fill(kn.accent).frame(height: 1).padding(.bottom, 2 * u) } }
                .frame(minHeight: 44 * u)
        }
        .fixedSize()
        .accessibilityLabel(Text(verbatim: Ecran.link("start.common.sendTheLog")))
        .accessibilityAddTraits(.isLink)
    }
}

// MARK: - Les étapes

struct ConnectionSteps {
    enum Source {
        case live(CrystalSteps)
        /// Un instant choisi : ce que la vitrine photographie.
        case still(CrystalSteps.Moment)
    }

    let title: String
    /// Le titre lancé, ou « Invité sur… » : une seconde ligne.
    var detail: String?
    let source: Source
    /// Les mots de la première étape, avec plusieurs écrans ou un ordinateur prêté.
    var first: String?
    /// On attend une personne : jamais « Plus long que d'habitude ».
    var patient = false
    /// Mac : l'écran n'affichait plus rien, la fenêtre est sortie du plein écran. `back` : y revenir.
    struct LeftFullScreen { let text: String; var back: (() -> Void)? }
    var left: LeftFullScreen?
    let cancel: () -> Void

    func label(_ row: CrystalSteps.Row, restarting: Bool) -> String {
        if row.id == 0, !restarting, let first { return first }
        return Ecran.named(row.labelKey)
    }

    /// Ce que dit le lecteur d'écran quand l'étape change.
    @MainActor static func spoken(_ m: CrystalSteps.Moment, first: String?) -> String {
        guard m.rows.indices.contains(m.current) else { return "" }
        let row = m.rows[m.current], words = !m.restarting && row.id == 0 ? first ?? Ecran.named(row.labelKey) : Ecran.named(row.labelKey)
        return m.restarting ? words : Ecran.named(CrystalSteps.spokenKey, ["i": "\(m.current + 1)", "n": "\(m.rows.count)", "t": words])
    }
}

/// La colonne de la connexion. `journey` : au milieu d'un parcours d'ajout, en
/// plus grand ; sinon, celle de l'accueil. Chaque ligne garde sa hauteur, avec
/// ou sans précision : « Annuler » ne bouge jamais.
struct StepsColumn: View {
    let steps: ConnectionSteps
    let layout: HomeLayout
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if layout.kind == .journey { journey } else { home }
    }

    private var home: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(steps.title, .custom(30, weight: 640, width: 125, tracking: -0.02), wrap: .balance, maxLines: 2).accessibilityAddTraits(.isHeader)
            if let d = steps.detail { KNText(d, .body(), color: kn.muted, maxLines: 1).padding(.top, 4 * u) }
            list.padding(.top, 20 * u).padding(.bottom, 16 * u)
            buttons(.regular)
        }
        .modifier(Column(layout: layout, top: layout.steps))
    }

    private var journey: some View {
        JourneyColumn(layout: layout) {
            ComputerName(steps.title, size: 44, width: 650, leading: 1.04, tracking: -0.028)
            list.padding(.top, 20 * u).padding(.bottom, 12 * u)
            buttons(.large)
        }
    }

    /// « Annuler » garde sa place ; le reste vient à côté et dessous.
    private func buttons(_ size: KNButton.Size) -> some View {
        VStack(alignment: .leading, spacing: 12 * u) {
            HStack(spacing: 10 * u) {
                KNButton(Ecran.link("connection.cancel"), size: size, action: steps.cancel).fixedSize().keyboardShortcut(.cancelAction)
                if let back = steps.left?.back { KNButton(Ecran.session("common.fullScreen"), size: size, action: back).fixedSize() }
            }
            if let text = steps.left?.text { KNText(text, .body(15), color: kn.overPicture ? kn.text : kn.textSecond).frame(maxWidth: 440 * u, alignment: .leading) }
        }
    }

    @ViewBuilder private var list: some View {
        switch steps.source {
        case let .live(s): CrystalStepsReader(s) { StepList(moment: $0, steps: steps) }
        case let .still(m): StepList(moment: m, steps: steps)
        }
    }
}

/// Les trois lignes : la marque, l'étape, et ce que l'on en sait si elle dure.
struct StepList: View {
    let moment: CrystalSteps.Moment
    let steps: ConnectionSteps
    /// Taille du texte, hauteur d'une ligne et largeur de la liste, en parts du texte.
    var text: CGFloat = 18
    var row: CGFloat = 2.85
    var width: CGFloat = 25
    /// La place manque : un nom d'étape passe à la ligne, et sa ligne grandit.
    var grows = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let t = text
        VStack(alignment: .leading, spacing: 0) {
            ForEach(moment.rows) { row in
                HStack(alignment: .top, spacing: 0.85 * t * u) {
                    KNStepMark(row, side: KN.StepMark.size * t * u)
                        .padding(.top, 0.06 * t * u)
                        .frame(width: 1.3 * t * u, alignment: .leading)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(steps.label(row, restarting: moment.restarting && row.id == moment.current),
                               .custom(t, weight: row.state == .now ? 660 : 480, leading: 1.35), color: KNStepMark.ink(row, kn), maxLines: grows ? nil : 1)
                        if row.noteAlpha > 0, !steps.patient {
                            KNText(Ecran.named(row.noteKey), .custom(0.87 * t, leading: 1.3), color: KN.color(kn.dark ? KN.StepMark.doneDark : KN.StepMark.doneLight), maxLines: grows ? nil : self.row > 3 ? 2 : 1)
                                .opacity(row.noteAlpha)
                        }
                    }
                }
                .frame(minHeight: self.row * t * u, maxHeight: grows ? nil : self.row * t * u, alignment: .top)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(row.state == .now ? [.isSelected, .updatesFrequently] : [])
            }
        }
        .frame(width: width * t * u, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(alignment: .topLeading) { StepVeil(em: t * u, rows: row * CGFloat(moment.rows.count), blur: 10 * u).equatable() }
    }

}

/// Un voile doux, sans bord : le texte se lit sur n'importe quelle dernière image. À part des lignes : il ne se
/// redessine pas quand elles avancent.
private struct StepVeil: View, Equatable {
    let em: CGFloat, rows: CGFloat, blur: CGFloat

    var body: some View {
        let ground = KN.Colors.background.color
        return Ellipse()
            .fill(EllipticalGradient(stops: [.init(color: ground.opacity(0.72), location: 0.3), .init(color: ground.opacity(0), location: 1)],
                                     center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5))
            .frame(width: 27 * em, height: (rows + 3.9) * em)
            .blur(radius: blur)
            .offset(x: -6 * em, y: -2.4 * em)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

// MARK: - Dans la fenêtre de session

#if os(macOS)
/// La page que la vue vient de dessiner, pour qui la trace dans l'image (`StagePage.id`, ou `cut`).
struct StagePageKey: PreferenceKey {
    static let defaultValue = 0
    /// L'image coupée, plein cadre (`SessionDialogs`).
    static let cut = 9
    static func reduce(value: inout Int, nextValue: () -> Int) { value = max(value, nextValue()) }
}

/// Ce que dit la fenêtre d'une session tant que l'image n'est pas là, ou plus là.
struct ConnectionStage: View {
    @ObservedObject var session: SessionController

    var body: some View {
        StageContent(page: session.stagePage, kind: session.stageKind, tint: session.host.crystal, overPicture: session.stageHasPicture,
                     title: session.isFirst && !session.isFullScreen,
                     end: SessionEnd(host: session.host.id, name: session.host.name, restored: session.closing.displayRestored, reason: session.stopReason))
            // Le thème de l'accueil : la connexion en est la suite. La barre et les
            // panneaux posés sur l'image, eux, restent sombres.
            .environment(\.colorScheme, session.stageDark ? .dark : .light)
            .preference(key: StagePageKey.self, value: session.stagePage.id)
            #if DEBUG
            // `-demoCalm YES` : le mouvement réduit, sans toucher aux réglages du Mac.
            .transformEnvironment(\._accessibilityReduceMotion) { if UserDefaults.standard.bool(forKey: "demoCalm") { $0 = true } }
            #endif
    }
}
#endif

/// La même, sans session : ce que la vitrine photographie.
struct StageContent: View {
    let page: StagePage
    let kind: HomeLayout.Kind
    let tint: KN.Tint
    let overPicture: Bool
    /// Le nom de l'app dans la barre de titre, comme sur l'accueil.
    var title = true
    var end: SessionEnd?
    /// Tracée dans l'image (Mac) : le fondu d'une page à l'autre se fait là-bas.
    @Environment(\.knPainted) private var painted

    var body: some View {
        GeometryReader { geo in
            let layout = HomeLayout(size: geo.size, kind: kind)
            ZStack(alignment: .topLeading) {
                if title, page.id != 0, page.id != 5 { TitleText().frame(maxWidth: .infinity).accessibilityHidden(true).transition(.opacity) }
                switch page {
                case .none: EmptyView()
                case let .lend(facts): LendColumn(facts: facts).modifier(Column(layout: layout, top: layout.column.y)).transition(.opacity)
                case let .farewell(facts, picture): LendFarewellView(facts: facts, picture: picture).transition(.opacity)
                case let .steps(steps):
                    StepsColumn(steps: steps, layout: layout).transition(.opacity)
                case let .problem(problem):
                    ProblemColumn(problem: problem, layout: layout).transition(.opacity)
                case .ended:
                    if let end {
                        EndColumn(end: end, title: layout.endTitle) {} home: {}
                            .modifier(Column(layout: layout, top: layout.end))
                            .allowsHitTesting(false)
                            .transition(.opacity)
                    }
                }
            }
            .environment(\.knUnit, layout.unit)
            .knTheme(tint, overPicture: overPicture)
            .animation(painted ? nil : .linear(duration: 0.18), value: page.id)
        }
        .ignoresSafeArea()
    }
}

/// La page de `ConnectionStage`.
enum StagePage {
    case none
    case steps(ConnectionSteps)
    case problem(SessionProblem)
    case ended
    /// L'emprunt : on attend l'hôte, ou il a répondu non.
    case lend(LendFacts)
    /// La fin d'un emprunt, plein cadre sur la dernière image.
    case farewell(LendFarewell, CGImage?)

    var id: Int { switch self { case .none: 0; case .steps: 1; case .problem: 2; case .ended: 3; case .lend: 4; case .farewell: 5 } }
}
