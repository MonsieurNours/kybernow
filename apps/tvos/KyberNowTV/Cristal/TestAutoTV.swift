// Le test du profil Auto, à la télé (docs/link-ui.md, « Profil Auto et débit
// adaptatif » ; maquettes : manettes.auto, autos, autoe) : les cinq étapes à
// gauche, chacune avec sa mesure, puis les réglages proposés à droite. Rien ne
// change avant « Appliquer ». Le modèle et les textes sont communs aux apps Apple.

import KyberKit
import SwiftUI

private func g(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.games("autoTest." + key, values) }

/// Présente la page du test. Depuis les réglages d'un ordinateur, les mesures se suivent sur place ; la page vient
/// avec les réglages proposés, ou avec l'échec, et reste jusqu'à la réponse.
struct AutoTestPresenter: ViewModifier {
    @ObservedObject var model: AutoTestModel
    /// Les dernières étapes vues, pour la page qui n'arrive qu'à la fin.
    @State private var steps: [AutoTestStep] = []
    /// La page est venue des réglages : « Refaire le test » s'y suit aussi.
    @State private var full = false

    private var panel: AutoTestModel.Panel? {
        guard let p = model.panel, p.origin == .settings, !full else { return model.panel }
        if case .running = model.phase { return nil }
        return p
    }

    private var show: TVAutoTest.Show {
        switch model.phase {
        case let .running(s): .running(s)
        case let .done(_, c): .done(c)
        case let .failed(t): .failed(t)
        }
    }

    func body(content: Content) -> some View {
        content.onChange(of: model.phase) { _, p in
            if case let .running(s) = p { steps = s } else if model.panel != nil { full = true }
        }
        .onChange(of: model.panel == nil) { _, none in if none { full = false } }
        .fullScreenCover(item: Binding(get: { panel }, set: { if $0 == nil, model.panel != nil { model.cancel() } })) { _ in
            TVAutoTest(show: show, before: steps, apply: { model.apply() }, again: { model.start() }, cancel: { model.cancel() })
                .knTheme(model.host?.crystal ?? .spectre, alwaysDark: true)
        }
    }
}

struct TVAutoTest: View {
    enum Show: Equatable { case running([AutoTestStep]), done([AutoTestChoice]), failed(String) }
    let show: Show
    /// Vitrine : les étapes d'avant les réglages proposés.
    var before: [AutoTestStep] = []
    let apply: () -> Void
    let again: () -> Void
    let cancel: () -> Void
    /// Les étapes finies, gardées à gauche des réglages proposés.
    @State private var steps: [AutoTestStep] = []
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    private var first: String { switch show { case .running: "annuler"; case .done: "appliquer"; case .failed: "refaire" } }

    var body: some View {
        ZStack(alignment: .topLeading) {
            kn.background
            switch show {
            case let .failed(text): failed(text)
            case let .running(now): left(now, running: true)
            case let .done(choices):
                left(steps.isEmpty ? before : steps, running: false)
                proposed(choices).padding(.leading, 950).padding(.top, 84).transition(.opacity.combined(with: .offset(y: reduce ? 0 : 18)))
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        .animation(.easeOut(duration: 0.3), value: first)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, first)
        .tvKeepsFocus($focus, first)
        .onExitCommand(perform: cancel)
        .onChange(of: show, initial: true) { old, now in
            if case let .running(s) = now { steps = s }
            // Le test vient de finir : un appui sur « Annuler » déjà parti n'applique rien.
            switch (old, now) { case (.running, .running): break; default: tv.settles() }
        }
        .onAppear {
            #if DEBUG
            if TVVitrine.on { tv.shown = first }
            #endif
        }
        .accessibilityAddTraits(.isModal)
    }

    // MARK: Les étapes

    private func left(_ steps: [AutoTestStep], running: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(g("autoProfile"), .title(64, tracking: -0.03), maxLines: 1).accessibilityAddTraits(.isHeader)
            KNText(g("kybernowMeasuresYourNetworkAnd"), .body(27), color: kn.muted).padding(.top, 14).padding(.bottom, 30)
            ForEach(Array(steps.enumerated()), id: \.element.id) { i, s in row(s, i, running) }
            if running { TVItem(title: Ecran.link("connection.cancel"), id: "annuler", focus: $focus, action: cancel).padding(.top, 34).focusSection() }
        }
        .frame(width: 760, alignment: .leading)
        .padding(.leading, 90).padding(.top, 84)
    }

    private func row(_ s: AutoTestStep, _ i: Int, _ running: Bool) -> some View {
        let skipped = if case .skipped = s.state { true } else { false }
        // La dernière étape finit avec le test : son « en cours » n'a plus lieu d'être.
        let over = !running && (s.state == .running || s.state == .waiting)
        let waits = s.state == .waiting && running
        let text: String = switch s.state { case .waiting: over ? "" : g("waiting"); case .running: over ? "" : g("running"); default: s.detail ?? (skipped ? g("stepSkipped") : "") }
        return HStack(spacing: 26) {
            TVStepBox(state: over ? .done("") : s.state)
            VStack(alignment: .leading, spacing: 0) {
                KNText(Ecran.known("games", "autoTest.\(i)") ?? s.title, .custom(30, weight: 600), color: waits ? kn.muted : kn.text, maxLines: 1)
                if !text.isEmpty { KNText(text, .body(25, leading: 1.3), color: skipped ? kn.warn : kn.muted, maxLines: 2) }
            }
        }
        .frame(maxWidth: .infinity, minHeight: 104, alignment: .leading)
        .overlay(alignment: .top) { kn.line.frame(height: 2) }
        .accessibilityElement(children: .combine)
    }

    // MARK: Les réglages proposés

    private func proposed(_ choices: [AutoTestChoice]) -> some View {
        let skipped = (steps.isEmpty ? before : steps).filter { if case .skipped = $0.state { true } else { false } }.count == 2
        return VStack(alignment: .leading, spacing: 0) {
            KNText(g("suggestedSettings"), .title(46), maxLines: 1).accessibilityAddTraits(.isHeader)
            KNText(g(skipped ? "twoStepsWereSkippedThe" : "nothingChangesUntilYouAgree"), .body(27), color: kn.muted, maxLines: 2).padding(.top, 14).padding(.bottom, 30)
            ForEach(choices) { c in
                HStack(alignment: .top, spacing: 20) {
                    KNText(c.title, .body(26), color: kn.textSecond, maxLines: 2).frame(width: 270, alignment: .leading)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(c.value, .custom(32, weight: 620, leading: 1.45), maxLines: 1)
                        KNText(c.reason, .body(25, leading: 1.624), color: kn.muted, maxLines: 2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.vertical, choices.count > 4 ? 12 : 22)
                .padding(.top, 2)
                .overlay(alignment: .top) { kn.line.frame(height: 2) }
                .accessibilityElement(children: .combine)
            }
            HStack(spacing: 18) {
                TVItem(title: g("apply"), id: "appliquer", focus: $focus, look: .primary, action: apply)
                TVItem(title: g("runTheTestAgain"), id: "refaire", focus: $focus, action: again)
            }
            .padding(.top, 34)
            .focusSection()
        }
        .frame(width: 880, alignment: .leading)
    }

    private func failed(_ text: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(text, .title(64, tracking: -0.03), maxLines: 3).accessibilityAddTraits(.isHeader)
            KNText(g("yourSettingsHaventChangedCheck"), .body(32), color: kn.textSecond).padding(.top, 24).padding(.bottom, 44)
            HStack(spacing: 18) {
                TVItem(title: AutoText.retry, id: "refaire", focus: $focus, look: .primary, action: again)
                TVItem(title: Ecran.link("connection.cancel"), id: "annuler", focus: $focus, action: cancel)
            }
            .focusSection()
        }
        .frame(width: 1050, alignment: .leading)
        .padding(.leading, 90).padding(.top, 300)
    }
}

/// La case d'une étape : vide, à moitié pleine pendant la mesure, cochée, ou passée.
private struct TVStepBox: View {
    let state: AutoTestStep.State
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var low = false
    var body: some View {
        let r = RoundedRectangle(cornerRadius: 8, style: .circular)
        ZStack {
            switch state {
            case .waiting: r.strokeBorder(kn.lineStrong, lineWidth: 2.5)
            case .running:
                Path { $0.move(to: .zero); $0.addLine(to: CGPoint(x: 44, y: 0)); $0.addLine(to: CGPoint(x: 0, y: 44)); $0.closeSubpath() }.fill(kn.accent).clipShape(r)
                    .opacity(low ? 0.35 : 1)
                    .onAppear { if !reduce { withAnimation(.easeInOut(duration: 0.7).repeatForever()) { low = true } } }
                r.strokeBorder(kn.accent, lineWidth: 2.5)
            case .done: r.fill(kn.ok); KNIcon(.ok, side: 29, color: KN.color(0x05070A))
            case .skipped: r.strokeBorder(kn.warn, lineWidth: 2.5); KNIcon(.suite, side: 29, color: kn.warn)
            }
        }
        .frame(width: 44, height: 44)
        .accessibilityHidden(true)
    }
}
