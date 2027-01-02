// Ce que la session dit d'elle-même par-dessus l'image : les avis et leurs
// boutons, les témoins (enregistrement, caméra, micro), l'image coupée et sa
// fenêtre, la liste des raccourcis. Les mêmes vues servent l'app et la vitrine.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

// MARK: - Les avis

/// Un bouton d'un avis ou d'une fenêtre centrale.
struct NoticeAction: Identifiable {
    let id: String
    let title: String
    var primary = false
    let run: () -> Void
    init(_ id: String, _ title: String, primary: Bool = false, run: @escaping () -> Void) { (self.id, self.title, self.primary, self.run) = (id, title, primary, run) }
}

/// Un avis : une ligne, ou un titre et sa phrase, et ce qu'on peut y répondre.
struct SessionNotice: View {
    var icon: KN.Icon?
    var tint: Color?
    var title: String?
    /// Avant la combinaison : « Retour ou ».
    var lead: String?
    /// « L1 + R1 + Start + Select », dessinée devant le texte.
    var combo: String?
    let text: String
    var actions: [NoticeAction] = []
    /// La croix d'un avis qui se ferme à la main.
    var close: (() -> Void)?
    /// La largeur de l'image : l'avis en prend la moitié au plus.
    var room: CGFloat = 1280
    /// Une fenêtre étroite : toute la largeur, le premier bouton à droite du texte, l'autre dessous.
    var wraps = false
    /// À l'étroit, les boutons se suivent sous le texte : deux réponses à une même question.
    var paired = false
    @Environment(\.knUnit) private var u
    @Environment(\.sessionTouch) private var touch
    @Environment(\.sessionSizes) private var sizes
    /// Au doigt, seul le texte est plus grand : les coins et les hauteurs gardent leurs points.
    private var point: CGFloat { touch == nil ? u : 1 }

    private var spoken: String { [title, lead, combo, text].compactMap { $0 }.joined(separator: " ") }

    var body: some View {
        Group {
            if wraps {
                card { VStack(alignment: .leading, spacing: 9 * u) { line { buttons(actions.prefix(beside)) }; if actions.count > beside { Flow(spacing: 9 * u, line: 9 * u) { buttons(actions.dropFirst(beside)) } } } }.frame(width: room - 28)
            } else {
                NoticeWidth(most: min(690 * u, room - 28, max(room / 2, touch == nil ? 460 : actions.count > 1 ? 690 : 480))) {
                    card {
                        if many {
                            VStack(alignment: .trailing, spacing: 9 * u) { line {}; HStack(spacing: 9 * u) { buttons(actions[...]) } }.padding(.vertical, 4.5 * u)
                        } else { line { buttons(actions[...]) } }
                    }
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: spoken))
    }

    /// Les boutons à droite du texte ; les autres passent dessous.
    private var beside: Int { paired || many ? 0 : 1 }
    /// Trois réponses : le texte a toute la largeur, elles se suivent dessous.
    private var many: Bool { actions.count > 2 }

    private func buttons(_ some: ArraySlice<NoticeAction>) -> some View {
        ForEach(Array(some)) { a in PanelButton(title: a.title, kind: a.primary ? .primary : .outline, action: a.run) }
    }

    private func line(@ViewBuilder _ end: () -> some View) -> some View {
        HStack(spacing: 9 * u) {
            if let icon { KNIcon(icon, side: 22.11 * u, color: tint ?? SessionInk.quiet, filled: icon == .rec) }
            words.frame(maxWidth: .infinity, alignment: .leading).padding(.trailing, 6 * u)
            end()
            if let close { PanelIcon(icon: .non, label: t("common.close"), action: close).padding(.trailing, -12 * u) }
        }
    }

    private func card(@ViewBuilder _ content: () -> some View) -> some View {
        content()
            .padding(.leading, 15.75 * u)
            .padding(.trailing, 21 * u)
            .padding(.vertical, 7.5 * u)
            .frame(minHeight: sizes.tele ? sizes.head : 48 * point)
            .background { SessionGlass(shape: KNCutShape(radius: sizes.tele ? 12 : 8 * point, chamfer: sizes.tele ? 12 : 12 * point), density: sizes.tele ? 0.92 : 0.94) }
    }

    @ViewBuilder private var words: some View {
        if let title {
            VStack(alignment: .leading, spacing: 0) {
                KNText(title, .custom(15, weight: 620, leading: 1.3))
                KNText(text, .custom(14.25, leading: 19.5 / 14.25), color: SessionInk.quiet, wrap: wraps ? .plain : .pretty)
            }
        } else if let combo, wraps {
            // À l'étroit, la phrase suit les touches et passe à la ligne mot à mot.
            Flow(spacing: 4 * u, line: 0) {
                PadCombo(keys: combo, size: 12, plus: 400).padding(.leading, 2.25 * u)
                ForEach(Array(text.split(separator: " ", omittingEmptySubsequences: true).enumerated()), id: \.offset) { _, w in KNText(String(w), .custom(15, leading: 1.3), maxLines: 1).fixedSize() }
            }
        } else if let combo {
            HStack(spacing: 2.3 * u) {
                if let lead { KNText(lead, .custom(15, leading: 1.3), maxLines: 1).fixedSize().padding(.trailing, 0.8 * u) }
                PadCombo(keys: combo, size: 12, plus: 400).padding(.leading, 2.25 * u).padding(.trailing, lead == nil ? 0 : 1.45 * u); KNText(text, .custom(15, leading: 1.3), maxLines: 1).fixedSize() }
        } else {
            KNText(text, .custom(15, leading: 1.3), wrap: wraps ? .plain : .pretty)
        }
    }
}

/// La largeur de son contenu, au plus `most` ; au-delà le texte passe à la ligne.
private struct NoticeWidth: Layout {
    let most: CGFloat
    private func width(_ v: LayoutSubview) -> CGFloat { min((v.sizeThatFits(.unspecified).width * 2).rounded(.up) / 2, most) }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = width(subviews[0])
        return CGSize(width: w, height: subviews[0].sizeThatFits(.init(width: w, height: nil)).height)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews[0].place(at: b.origin, proposal: .init(width: width(subviews[0]), height: b.height))
    }
}

/// Les touches d'une manette, dessinées : L1 et R1 coupées à leur épaule, Start et Select en gélules.
struct PadCombo: View {
    let keys: String
    let size: CGFloat
    var plus: CGFloat = 500
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// « L1 + R1 + Start + Select (tenus) » : ses touches, sans la parenthèse.
    static func parts(_ keys: String) -> [String]? {
        let p = (keys.components(separatedBy: " (").first ?? keys).components(separatedBy: " + ")
        return p.count == 4 && p[0].hasPrefix("L") ? p : nil
    }

    var body: some View {
        let e = size * u
        HStack(spacing: 0.35 * e) {
            ForEach(Array((Self.parts(keys) ?? [keys]).enumerated()), id: \.offset) { i, name in
                if i > 0 { KNText("+", .custom(size * 1.0625, weight: plus, leading: 1), color: plus == 400 ? kn.text : kn.textSecond, maxLines: 1).fixedSize().opacity(0.6) }
                KNText(name, .custom(size, weight: 600, leading: 1), maxLines: 1).fixedSize()
                    .padding(.horizontal, 0.617 * e)
                    .frame(height: 1.945 * e)
                    .background { shape(i, e).fill(KN.color(KN.Fixed.sessionLine, 0.13)) }
                    .overlay { shape(i, e).strokeBorder(KN.color(KN.Fixed.sessionLine, 0.42), lineWidth: u) }
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: keys))
    }

    private func shape(_ i: Int, _ e: CGFloat) -> UnevenRoundedRectangle {
        UnevenRoundedRectangle(topLeadingRadius: (i == 0 ? 1 : i == 1 ? 0.3 : 0.95) * e, bottomLeadingRadius: (i < 2 ? 0.3 : 0.95) * e,
                                               bottomTrailingRadius: (i < 2 ? 0.3 : 0.95) * e, topTrailingRadius: (i == 0 ? 0.3 : i == 1 ? 1 : 0.95) * e)
    }
}

// MARK: - Les témoins

struct SignalFacts: Equatable {
    /// Le temps de l'enregistrement ; "" : la personne ne le connaît pas.
    var recording: String?
    var camera = false
    var microphone = false
    /// Ceux qui regardent cette session de leur accueil.
    var watchers: String?
    var any: Bool { recording != nil || camera || microphone || watchers != nil }
    var spoken: String {
        [recording.map { _ in t("recording.recording") }, camera ? t("common.camera") : nil, microphone ? t("micro.microphoneSentToTheComputer") : nil,
         watchers.map { Near.word("watches").replacingOccurrences(of: "{device}", with: $0) }].compactMap { $0 }.joined(separator: ", ")
    }
}

/// En haut à gauche, barre fermée : ce qui part de cet appareil ou s'enregistre.
struct SessionSignals: View {
    let facts: SignalFacts
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.sessionTouch) private var touch
    private var point: CGFloat { touch == nil ? u : 1 }

    var body: some View {
        HStack(spacing: 6 * u) {
            if let time = facts.recording {
                chip {
                    dot
                    KNText(t("recording.recording"), .custom(13.5, weight: 560, leading: 1.35), maxLines: 1).fixedSize()
                    if !time.isEmpty { KNText(time, .custom(11.34, weight: 500, leading: 1.35, tracking: -0.035, mono: true), maxLines: 1).fixedSize() }
                }
            }
            if facts.camera { chip { dot; KNText(t("common.camera"), .custom(13.5, weight: 560, leading: 1.35), maxLines: 1).fixedSize() } }
            if let who = facts.watchers { chip { KNIcon(.oeil, side: 18.09 * u, color: kn.text); KNText(who, .custom(13.5, weight: 560, leading: 1.35), maxLines: 1).fixedSize() } }
            if facts.microphone { chip { KNIcon(.micro, side: 18.09 * u, color: kn.text) }.accessibilityLabel(Text(verbatim: t("micro.microphoneSentToTheComputer"))) }
        }
        .allowsHitTesting(false)
    }

    private var dot: some View { KNIcon(.rond, side: 15.38 * u, color: KN.color(0xFF6B6B), filled: true) }

    private func chip(@ViewBuilder _ content: () -> some View) -> some View {
        HStack(spacing: 6.075 * u, content: content)
            .padding(.horizontal, 9.45 * u)
            .frame(minHeight: 32 * point)
            .background { RoundedRectangle(cornerRadius: 6 * point).fill(KN.color(KN.Fixed.sessionGlass, 0.88)) }
            .accessibilityElement(children: .combine)
    }
}

// MARK: - L'image coupée, la fenêtre centrale

/// L'image se fend sur la diagonale et s'assombrit.
struct SessionCut: View {
    /// Fendue ; sinon seulement assombrie (l'image se relance).
    var split = true
    /// Déjà ouverte (vitrine).
    var still = false
    @Environment(\.knUnit) private var u
    @Environment(\.sessionSizes) private var sizes
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.knPainted) private var painted
    @State private var open = false

    var body: some View {
        GeometryReader { g in
            ZStack {
                KN.color(0x05070A, split ? 0.6 : 0.4).opacity(open ? 1 : 0)
                if split {
                    let line = sizes.tele ? 1.5 : 1.5 * u
                    let edge = KN.color(KN.Fixed.sessionLine, 0.4).frame(height: line)
                    KN.color(0x05070A)
                        .frame(width: g.size.width * 2, height: open ? (sizes.tele ? 56 : 34 * u) : 0)
                        .overlay(alignment: .top) { edge.offset(y: -line) }
                        .overlay(alignment: .bottom) { edge.offset(y: line) }
                        .rotationEffect(.degrees(-45))
                        .opacity(open ? 1 : 0)
                }
            }
            .frame(width: g.size.width, height: g.size.height)
            .clipped()
        }
        .onAppear { if still || painted { open = true } else { withAnimation(reduce ? .linear(duration: 0.12) : .timingCurve(0.2, 0.9, 0.1, 1, duration: 0.42)) { open = true } } }
        .accessibilityHidden(true)
    }
}

/// Une fenêtre au milieu de l'image : ce qui s'est passé, et ce qu'on peut faire.
struct SessionDialog: View {
    let title: String
    let text: String
    /// Ce qui se fait en ce moment : « Reconnexion… ».
    var status: String?
    /// Un compte à rebours, sous le texte.
    var extra: AnyView?
    /// Entrée et Échap répondent ; pas quand l'image garde le clavier.
    var keys = true
    let actions: [NoticeAction]
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// Son coin est plus coupé que celui d'un panneau.
    static let chamfer: CGFloat = 22
    @Environment(\.sessionSizes) private var sizes
    private var cut: CGFloat { sizes.tele ? 40 : Self.chamfer }
    private var shape: KNCutShape { KNCutShape(radius: sizes.tele ? 14 : 10, chamfer: cut) }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(title, .custom(23.25, weight: 640, width: 112, leading: 1.06, tracking: -0.02), wrap: .balance).accessibilityAddTraits(.isHeader)
            if !text.isEmpty { KNText(text, .custom(15, leading: 1.35), color: SessionInk.quiet).padding(.top, (sizes.tele ? 9.5 : 9) * u) }
            if let status { KNText(status, .custom(15, weight: 560, leading: 1.35)).padding(.top, 9 * u).accessibilityAddTraits(.updatesFrequently) }
            if let extra { extra }
            Flow(spacing: 7.5 * u, line: 7.5 * u) {
                ForEach(actions) { a in
                    PanelButton(title: a.title, kind: a.primary ? .primary : .outline, ringed: a.primary, action: a.run)
                        .keyboardShortcut(!keys ? nil : a.primary ? .defaultAction : .cancelAction)
                        // À la manette, on part du choix principal, jamais de celui qui quitte.
                        .environment(\.knDeckAside, !a.primary && actions.contains(where: \.primary))
                        .environment(\.knFocusHere, a.primary)
                }
            }
            .padding(.top, 19.5 * u)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(25.5 * u)
        .padding(.bottom, -1.5 * u)
        .frame(maxWidth: 450 * u)
        .background { SessionGlass(shape: shape, density: sizes.tele ? 0.95 : 0.97) }
        .overlay { shape.strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
        .overlay { SessionCutEdge(chamfer: cut) }
        .clipShape(shape)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: title))
        .accessibilityAddTraits(keys ? .isModal : [])
    }
}

// MARK: - Les raccourcis

struct ShortcutBoardFacts {
    struct Row { let keys: String; let action: String; var when: String? }
    struct Group { let title: String; var note: String?; let rows: [Row] }
    let title: String
    let close: String
    let groups: [Group]
}

extension ShortcutBoardFacts {
    init(_ s: ShortcutSheet) {
        self.init(title: s.title, close: s.close, groups: s.sections.map { .init(title: $0.title, note: $0.note, rows: $0.rows.map { .init(keys: $0.keys, action: $0.action, when: $0.when) }) })
    }
}

#if os(tvOS)
private struct ScrollStop: ViewModifier {
    @Environment(\.panelScrolls) private var scrolls
    func body(content: Content) -> some View { content.focusable(scrolls) }
}
#endif

/// La liste des raccourcis : le clavier à gauche, le reste à droite ; une colonne dans une fenêtre étroite.
struct ShortcutBoard: View {
    let facts: ShortcutBoardFacts
    var size = CGSize(width: 1280, height: 800)
    let close: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.sessionTouch) private var touch
    @Environment(\.sessionSizes) private var sizes

    var body: some View {
        let two = size.width > 900
        SessionPanel(title: facts.title, width: min(855 * u, size.width - 24), maxHeight: size.height - 28, density: sizes.tele ? 0.95 : 0.97, ringed: true, chamfer: sizes.tele ? 40 : SessionDialog.chamfer, free: true, close: close) {
            Group {
                if two, facts.groups.count > 1 {
                    HStack(alignment: .top, spacing: 36 * u) { column([facts.groups[0]]); column(Array(facts.groups.dropFirst())) }
                } else { column(facts.groups) }
            }
            .padding(.top, touch == nil && !sizes.tele ? 3 * u : 0)
        }
        .accessibilityAddTraits(.isModal)
    }

    private func column(_ groups: [ShortcutBoardFacts.Group]) -> some View {
        VStack(alignment: .leading, spacing: 19.5 * u) {
            ForEach(Array(groups.enumerated()), id: \.offset) { _, g in
                VStack(alignment: .leading, spacing: 0) {
                    KNText(g.title, .custom(15, weight: 620, width: 112, leading: 1.06)).accessibilityAddTraits(.isHeader)
                    if let note = g.note { KNText(note, .custom(13.5, leading: 1.35), color: SessionInk.quiet).padding(.top, 1.35 * u).padding(.bottom, 5.4 * u) }
                    ForEach(Array(g.rows.enumerated()), id: \.offset) { i, r in row(r, first: i == 0) }
                }
                #if os(tvOS)
                // Plus longue que l'écran, la liste défile de partie en partie.
                .modifier(ScrollStop())
                #endif
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
    }

    private func row(_ r: ShortcutBoardFacts.Row, first: Bool) -> some View {
        HStack(spacing: 13.5 * u) {
            if PadCombo.parts(r.keys) != nil { PadCombo(keys: r.keys, size: 10.08).padding(.horizontal, 1.9 * u) } else {
                KNText(r.keys, .custom(12.6, weight: 500, leading: 1), maxLines: 1).fixedSize()
                    .padding(.horizontal, 8.19 * u).padding(.vertical, 6.3 * u)
                    .overlay { RoundedRectangle(cornerRadius: 5).strokeBorder(KN.color(KN.Fixed.sessionLine, 0.3), lineWidth: 1) }
            }
            VStack(alignment: .leading, spacing: 0) {
                KNText(r.action, .custom(15, leading: 1.25), color: kn.textSecond, wrap: .plain)
                if let when = r.when { KNText(when, .custom(13.2, leading: 1.25), color: SessionInk.quiet) }
            }
        }
        .frame(maxWidth: .infinity, minHeight: sizes.tele ? (first ? 62 : 61) : first ? 38 : 37, alignment: .leading)
        .padding(.top, first ? 0 : 1)
        .overlay(alignment: .top) { if !first { KN.color(KN.Fixed.sessionLine, 0.08).frame(height: 1) } }
        .accessibilityElement(children: .combine)
    }
}
