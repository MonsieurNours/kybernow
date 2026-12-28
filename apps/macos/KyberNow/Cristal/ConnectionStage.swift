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
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: { AppModel.shared.sendJournal() }) { s in
            KNText(Ecran.link("start.common.sendTheLog"), .custom(15.5, weight: 600), color: kn.accent, maxLines: 1)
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
    let title: String
    /// Le titre lancé, ou « Invité sur… » : une seconde ligne.
    var detail: String?
    let step: String
    /// Une attente qui dure : ce que l'on en sait.
    var slow: (String, String)?
    /// La Station redémarre : une barre qui va et vient, et l'explication.
    var restarting: String?
    let cancel: () -> Void
}

/// La colonne de la connexion. `journey` : au milieu d'un parcours d'ajout, en
/// plus grand ; sinon, celle de l'accueil.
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
            KNText(steps.step, .body(18), color: kn.muted).padding(.top, 6 * u).padding(.bottom, 22 * u)
                .accessibilityAddTraits(.updatesFrequently)
            more(padding: 22)
            KNButton(Ecran.link("connection.cancel"), action: steps.cancel).fixedSize().keyboardShortcut(.cancelAction)
        }
        .modifier(Column(layout: layout, top: layout.steps))
    }

    private var journey: some View {
        JourneyColumn(layout: layout) {
            ComputerName(steps.title, size: 44, width: 650, leading: 1.04, tracking: -0.028)
            Lead(steps.step)
            if steps.slow != nil || steps.restarting != nil { more(padding: 0).padding(.top, 24 * u) }
            KNButton(Ecran.link("connection.cancel"), size: .large, action: steps.cancel).fixedSize().keyboardShortcut(.cancelAction)
                .padding(.top, 28 * u)
        }
    }

    @ViewBuilder private func more(padding: CGFloat) -> some View {
        if let text = steps.restarting {
            VStack(alignment: .leading, spacing: 16 * u) {
                Shuttle()
                KNText(text, .body(15.5), color: kn.muted).frame(maxWidth: 56 * KNText.width("0", .body(15.5)) * u, alignment: .leading)
            }
            .padding(.bottom, padding * u)
        } else if let slow = steps.slow {
            VStack(alignment: .leading, spacing: 3 * u) {
                KNText(slow.0, .body(16, weight: 600))
                KNText(slow.1, .body(15.5), color: kn.muted)
            }
            .padding(.bottom, padding * u)
            .accessibilityElement(children: .combine)
        }
    }
}

/// Une barre dont une part va et vient : on attend, sans savoir combien.
struct Shuttle: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.knFrozen) private var frozen
    @State private var there = false

    var body: some View {
        RoundedRectangle(cornerRadius: 2 * u, style: .circular).fill(kn.line)
            .frame(width: 320 * u, height: 4 * u)
            .overlay(alignment: .leading) {
                Rectangle().fill(kn.fill).opacity(reduce ? 0.6 : 1)
                    .frame(width: (reduce ? 320 : 115.2) * u, height: 4 * u)
                    .offset(x: reduce ? 0 : frozen != nil ? 133.3 * u : there ? 205 * u : 0)
            }
            .clipShape(RoundedRectangle(cornerRadius: 2 * u, style: .circular))
            .onAppear {
                guard !reduce, frozen == nil else { return }
                withAnimation(.timingCurve(0.6, 0, 0.4, 1, duration: 1.6).repeatForever(autoreverses: true)) { there = true }
            }
            .accessibilityHidden(true)
    }
}

// MARK: - Dans la fenêtre de session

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
    }
}

/// La même, sans session : ce que la vitrine photographie.
struct StageContent: View {
    let page: StagePage
    let kind: HomeLayout.Kind
    let tint: KN.Tint
    let overPicture: Bool
    /// Le nom de l'app dans la barre de titre, comme sur l'accueil.
    var title = true
    var end: SessionEnd?

    var body: some View {
        GeometryReader { geo in
            let layout = HomeLayout(size: geo.size, kind: kind)
            ZStack(alignment: .topLeading) {
                if title, page.id != 0 { TitleText().frame(maxWidth: .infinity).accessibilityHidden(true).transition(.opacity) }
                switch page {
                case .none: EmptyView()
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
            .animation(.linear(duration: 0.18), value: page.id)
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

    var id: Int { switch self { case .none: 0; case .steps: 1; case .problem: 2; case .ended: 3 } }
}
