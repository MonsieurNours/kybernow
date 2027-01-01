// Les pièces des panneaux de session (docs/refonte-0.90/SESSION.md) : la même
// matière que la barre, du verre d'encre. Les cotes sont celles des maquettes,
// en points, à la taille de texte de 15.

import KyberKit
import SwiftUI

extension KNStyle {
    /// Titre d'un panneau, titre d'une partie, nom d'une rangée, son aide.
    static let panel = KNStyle.custom(18, weight: 640, width: 112, leading: 1.06, tracking: -0.018)
    static let part = KNStyle.custom(15, weight: 620, width: 112, leading: 1.06)
    static let rowName = KNStyle.custom(15, weight: 560, leading: 1.35)
    static let rowHelp = KNStyle.custom(13.5, leading: 1.32)
    static let panelText = KNStyle.custom(15, leading: 1.35)
    static func figure(_ size: CGFloat) -> KNStyle { .custom(size, leading: 1.35, tracking: -0.035, mono: true) }
}

extension SessionInk {
    static let hair = KN.color(KN.Fixed.sessionLine, 0.09)
    static let chosen = KN.color(KN.Fixed.sessionLine, 0.17)
    static let well = Color.black.opacity(0.34)
    static let edge = KN.color(KN.Fixed.sessionLine, 0.28)
    static let refused = KN.color(0x7C8A94)
}

/// Au doigt (iPhone, iPad) : un tiroir au lieu d'une barre, les commandes sur
/// toute la largeur. nil : à la souris.
struct SessionTouch {
    /// Un téléphone couché : l'aide des rangées laisse la place aux réglages.
    var short = false
    /// Revenir au tiroir.
    var back: () -> Void = {}
}

extension EnvironmentValues {
    @Entry var sessionTouch: SessionTouch? = nil
    /// Les rangées serrées du panneau de l'image, sur un téléphone couché.
    @Entry var sessionTight = false
    /// La hauteur du tiroir, quand la page ne la reçoit pas.
    @Entry var panelHeight: CGFloat? = nil
}

// MARK: - Le panneau

/// Un panneau : son titre, « Fermer », et ce qu'il contient, qui défile au besoin.
struct SessionPanel<Extra: View, Content: View>: View {
    let title: String
    /// Sous le titre, dans une fenêtre étroite : ce que l'on reçoit.
    var under: String?
    var back: (() -> Void)?
    var width: CGFloat = 420
    /// La hauteur où il tient sans défiler.
    var maxHeight: CGFloat = 722
    var density = 0.9
    var ringed = false
    var chamfer = KN.Chamfer.session
    /// Au doigt, hors du tiroir : son propre verre, et rien où revenir.
    var free = false
    let close: () -> Void
    @ViewBuilder var extra: Extra
    @ViewBuilder let content: Content
    @State private var full: CGFloat = 0
    @Environment(\.kn) private var kn

    @Environment(\.panelBare) private var bare
    @Environment(\.knUnit) private var u
    @Environment(\.sessionTouch) private var touch
    @Environment(\.sessionTight) private var tight
    @Environment(\.panelHeight) private var given

    var body: some View {
        if let touch {
            if free { drawer(touch).frame(width: width).modifier(PanelGlass(density: density, chamfer: chamfer)) } else { drawer(touch) }
        } else { panel }
    }

    /// Dans le tiroir : revenir, le titre, fermer, un filet, puis le contenu.
    private func drawer(_ touch: SessionTouch) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6 * u) {
                if !free { PanelIcon(icon: .retour, label: Ecran.session("common.back"), action: back ?? touch.back).knPiece() }
                VStack(alignment: .leading, spacing: 1.8 * u) {
                    // Une question longue tient sur deux lignes, jamais coupée.
                    KNText(title, .panel, wrap: .balance, maxLines: 2).accessibilityAddTraits(.isHeader)
                        // En grand texte, un long titre garde la taille ordinaire : l'en-tête n'a que deux lignes.
                        .environment(\.knUnit, title.count > 20 ? min(u, 16 / 15) : u)
                    if let under { KNText(under, .custom(12, weight: 450, width: 84, leading: 1.3), maxLines: 1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .layoutPriority(1)
                .knPiece()
                extra.knPiece()
                PanelIcon(icon: .non, label: Ecran.session("common.close"), ringed: ringed, action: close).knPiece()
            }
            .padding(EdgeInsets(top: 3 * u, leading: 7.5 * u, bottom: 3 * u + 1, trailing: 6 * u))
            .frame(minHeight: 56)
            .overlay(alignment: .bottom) { PanelHair(ink: SessionInk.line) }
            PanelScroll(maxHeight: (given ?? maxHeight) - 56) {
                content.padding(EdgeInsets(top: (free ? 9 : tight ? 8.25 : 13.5) * u, leading: 16.5 * u, bottom: 21 * u, trailing: 16.5 * u))
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: title))
    }

    private var panel: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6 * u) {
                if let back { PanelIcon(icon: .retour, label: Ecran.session("common.back"), action: back).environment(\.knDeckAside, true).knPiece() }
                VStack(alignment: .leading, spacing: 1.8 * u) {
                    KNText(title, .panel, maxLines: 1).accessibilityAddTraits(.isHeader)
                    if let under { KNText(under, .custom(12, weight: 450, width: 84, leading: 1.3), maxLines: 1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .layoutPriority(1)
                .knPiece()
                extra.knPiece()
                PanelIcon(icon: .non, label: Ecran.session("common.close"), ringed: ringed, action: close).environment(\.knDeckAside, true).knPiece()
            }
            .padding(.leading, (back == nil ? 20.25 : 6) * u)
            .padding(.trailing, 6 * u)
            .frame(minHeight: 56)
            PanelScroll(maxHeight: maxHeight - 56) {
                content.padding(.horizontal, 20.25 * u).padding(.bottom, 20.25 * u)
            }
        }
        .frame(width: width, alignment: .leading)
        .modifier(PanelGlass(density: density, chamfer: chamfer, on: !bare))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: title))
    }
}

extension EnvironmentValues {
    /// Le verre est autour, pas dans le panneau : on passe d'un panneau à l'autre dans la même surface.
    @Entry var panelBare = false
}

/// Le verre d'un panneau, son bord et son coin coupé.
struct PanelGlass: ViewModifier {
    var density = 0.9
    var chamfer = KN.Chamfer.session
    var on = true
    func body(content: Content) -> some View {
        let shape = KNCutShape(radius: 10, chamfer: chamfer)
        if on {
            content
                .background { SessionGlass(shape: shape, density: density) }
                .overlay { shape.strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
                .overlay { SessionCutEdge(chamfer: chamfer) }
                .clipShape(shape)
        } else { content }
    }
}

extension SessionPanel where Extra == EmptyView {
    init(title: String, under: String? = nil, back: (() -> Void)? = nil, width: CGFloat = 420, maxHeight: CGFloat = 722, density: Double = 0.9, ringed: Bool = false, chamfer: CGFloat = KN.Chamfer.session, free: Bool = false, close: @escaping () -> Void, @ViewBuilder content: () -> Content) {
        self.init(title: title, under: under, back: back, width: width, maxHeight: maxHeight, density: density, ringed: ringed, chamfer: chamfer, free: free, close: close, extra: { EmptyView() }, content: content)
    }
}

/// Défile quand le contenu dépasse, et s'estompe en bas tant qu'il reste à lire.
struct PanelScroll<Content: View>: View {
    let maxHeight: CGFloat
    @ViewBuilder let content: Content
    @State private var full: CGFloat = 0
    @State private var top: CGFloat = 0
    /// Vitrine : la fin du contenu.
    @Environment(\.panelAtEnd) private var atEnd

    var body: some View {
        let hidden = max(0, full - maxHeight), left = hidden + top
        let fade = hidden < 1 ? 0 : min(44, max(0, left / max(1, hidden * 0.15)) * 44)
        ScrollViewReader { reader in
            ScrollView(.vertical) {
                content
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(GeometryReader { g in
                        Color.clear
                            .onAppear { full = g.size.height }
                            .onChange(of: g.size.height) { _, h in full = h }
                            .onChange(of: g.frame(in: .named("panel.scroll")).minY, initial: true) { _, y in top = y }
                    })
                Color.clear.frame(height: 0).id("fin")
            }
            .coordinateSpace(.named("panel.scroll"))
            .scrollIndicators(hidden > 1 ? .automatic : .never)
            .scrollBounceBehavior(.basedOnSize)
            .frame(height: full == 0 ? nil : min(full, maxHeight))
            .mask {
                VStack(spacing: 0) {
                    Color.black
                    LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: fade)
                }
            }
            .onChange(of: hidden, initial: true) { _, _ in if atEnd { DispatchQueue.main.async { reader.scrollTo("fin", anchor: .bottom) } } }
        }
    }
}

extension EnvironmentValues {
    @Entry var panelAtEnd = false
}

/// Une icône seule, 44 points : fermer, revenir.
struct PanelIcon: View {
    let icon: KN.Icon
    let label: String
    var ringed = false
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 8, focusGap: -3) { s in
            KNIcon(icon, side: 20.1 * u, color: kn.textSecond)
                .frame(width: 44, height: 44)
                .background(s.pressed ? SessionInk.medium : s.hover ? SessionInk.soft : .clear, in: RoundedRectangle(cornerRadius: 8))
                .overlay { if ringed { RoundedRectangle(cornerRadius: 7).strokeBorder(.white, lineWidth: 2).padding(1) } }
        }
        .accessibilityLabel(Text(verbatim: label))
        .knHelp(label)
    }
}

/// Un filet d'un point, posé sur un point entier comme dans les maquettes
/// (SwiftUI le poserait au demi-point sur un écran Retina).
struct PanelHair: View {
    let ink: Color
    @Environment(\.displayScale) private var scale
    var body: some View {
        let s = scale
        ink.frame(height: 1).visualEffect { c, geo in
            let y = geo.frame(in: .global).minY
            return c.offset(y: (y - 0.51).rounded(.up) - (y * s).rounded() / s)
        }
    }
}

extension View {
    /// L'infobulle, là où il y a une souris.
    @ViewBuilder func knHelp(_ text: String) -> some View {
        #if os(tvOS)
        self
        #else
        modifier(KNTip(text: text))
        #endif
    }
}

#if !os(tvOS)
/// L'infobulle du système est une fenêtre : au-dessus de la vidéo, elle ferait composer l'image.
/// Quand la vue est dessinée dans l'image, son texte reste au lecteur d'écran.
private struct KNTip: ViewModifier {
    let text: String
    @Environment(\.knPainted) private var painted
    func body(content: Content) -> some View {
        if painted { content.accessibilityHint(Text(verbatim: text)) } else { content.help(text) }
    }
}
#endif

// MARK: - Les rangées

/// Une rangée : un nom, son aide, sa commande à droite.
struct PanelRow<Control: View>: View {
    let name: String
    var help: String?
    var warns = false
    var dimmed = false
    /// Un trait la sépare de la précédente.
    var ruled = true
    /// En part de la taille du texte de 15.
    var gap: CGFloat = 15
    @ViewBuilder let control: Control
    @Environment(\.kn) private var kn
    @Environment(\.sessionTight) private var tight
    @Environment(\.knUnit) private var u

    var body: some View {
        HStack(spacing: gap * u) {
            PanelLabel(name: name, help: tight && !warns ? nil : help, warns: warns, dimmed: dimmed).frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
            control
        }
        .padding(.vertical, tight ? 0 : 4.5 * u)
        .frame(minHeight: (tight ? 44 : 52) + (ruled && !tight ? 1 : 0))
        .padding(.top, ruled ? 1 : 0)
        .overlay(alignment: .top) { if ruled { PanelHair(ink: SessionInk.hair) } }
        .knPiece()
        .accessibilityElement(children: .contain)
    }
}

struct PanelLabel: View {
    let name: String
    var help: String?
    var warns = false
    var dimmed = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.sessionTouch) private var touch
    var body: some View {
        VStack(alignment: .leading, spacing: 1.35 * u) {
            // Un nom seul reste entier, même à l'étroit : la commande a pris sa place.
            // En grand texte, au doigt, il passe à la ligne.
            if help?.isEmpty != false, touch == nil || u < 1.3 { KNText(name, .rowName, color: dimmed ? SessionInk.quiet : kn.text, maxLines: 1).fixedSize() }
            else { KNText(name, .rowName, color: dimmed ? SessionInk.quiet : kn.text) }
            if let help, !help.isEmpty { KNText(help, .rowHelp, color: warns ? kn.warn : SessionInk.quiet) }
        }
    }
}

/// Une rangée haute : la commande sous le nom, sur toute la largeur.
struct PanelStack<Control: View>: View {
    let name: String
    var help: String?
    var warns = false
    var ruled = true
    /// Une rangée ordinaire que le doigt met sur deux lignes : moins de marge.
    var low = false
    @ViewBuilder let control: Control
    @Environment(\.sessionTight) private var tight
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 5.25 * u) {
            PanelLabel(name: name, help: help, warns: warns)
            control
        }
        .padding(.top, (low ? tight ? 0 : 4.5 : tight ? 3 : 7.5) * u).padding(.bottom, (low ? tight ? 0 : 4.5 : tight ? 6 : 7.5) * u)
        .padding(.top, ruled ? 1 : 0)
        .frame(maxWidth: .infinity, minHeight: tight ? 44 : 52, alignment: .leading)
        .overlay(alignment: .top) { if ruled { PanelHair(ink: SessionInk.hair) } }
        .knPiece()
        .accessibilityElement(children: .contain)
    }
}

/// « S'applique tout de suite », « Relance l'image un instant ».
struct PanelEffect: View {
    let icon: KN.Icon
    let text: String
    var ruled = false
    /// Un peu d'air en plus, dans un panneau étroit.
    var above: CGFloat = 0
    @Environment(\.sessionTouch) private var touch
    @Environment(\.sessionTight) private var tight
    @Environment(\.knUnit) private var u
    private var top: CGFloat { touch == nil ? (ruled ? 13.5 : 1.35 + above) : tight ? (ruled ? 6.075 : 3.375) : ruled ? 9.45 : 6.75 }
    var body: some View {
        HStack(spacing: 6.75 * u) {
            KNIcon(icon, side: 17.19 * u, color: SessionInk.quiet)
            KNText(text, .custom(13.5, weight: 560, width: 112, leading: 1.06), color: SessionInk.quiet)
        }
        .padding(.top, top * u + (ruled ? 1 : 0)).padding(.bottom, tight ? 0 : 4.725 * u)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .top) { if ruled { PanelHair(ink: SessionInk.line) } }
        .padding(.top, ruled ? (touch == nil ? 12.15 : tight ? 0 : 5.4) * u : 0)
        .knPiece()
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

// MARK: - Les commandes

/// Un choix parmi quelques-uns ; le repère glisse sous celui qui est pris.
struct PanelChoice<ID: Hashable>: View {
    struct Option: Identifiable {
        let id: ID
        let title: String
        /// Pourquoi il ne peut pas être pris ; il reste visible, barré.
        var refused: String?
    }
    let label: String
    let options: [Option]
    let selection: ID?
    /// Toute la largeur, partagée ; sinon, chacun à la sienne.
    var wide = false
    let pick: (ID) -> Void
    @Namespace private var marks
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.kn) private var kn
    @Environment(\.sessionTouch) private var touch
    @Environment(\.knUnit) private var u

    var body: some View {
        Group {
            if wide { KNShareRow(wraps: true, least: touch == nil ? 0 : 44) { buttons } } else { HStack(spacing: 0) { buttons } }
        }
        .background(SessionInk.well, in: RoundedRectangle(cornerRadius: 7))
        .overlay { RoundedRectangle(cornerRadius: 7).strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
        .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: KN.Motion.markerDuration / 1000), value: selection)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: label))
    }

    @ViewBuilder private var buttons: some View {
        ForEach(options) { o in
            let on = o.id == selection
            KNPressable(action: { if o.refused == nil { pick(o.id) } }, radius: 7, focusGap: -3) { s in
                KNText(o.title, .custom(14.1, weight: 550, leading: 1.35), color: o.refused != nil ? SessionInk.refused : on ? .white : s.hover ? kn.text : SessionInk.quiet, maxLines: 1)
                    .overlay { if o.refused != nil { SessionInk.refused.frame(height: 1).offset(y: 1) } }
                    .fixedSize()
                    .padding(.horizontal, (touch == nil ? 11.562 : 5.64) * u)
                    .frame(minWidth: wide ? nil : 44, minHeight: 44)
                    .frame(maxWidth: wide ? .infinity : nil)
                    .background {
                        if on {
                            RoundedRectangle(cornerRadius: 7).fill(SessionInk.chosen)
                                .overlay(alignment: .bottom) { kn.accent.frame(height: 2).padding(.horizontal, 11.562 * u).padding(.bottom, 5) }
                                .matchedGeometryEffect(id: "repère", in: marks)
                        }
                    }
            }
            .knHelp(o.refused ?? "")
            .accessibilityLabel(Text(verbatim: o.title))
            .accessibilityHint(Text(verbatim: o.refused ?? ""))
            .accessibilityAddTraits(on ? .isSelected : [])
        }
    }
}

struct PanelSwitch: View {
    let label: String
    let on: Bool
    var enabled = true
    let set: (Bool) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        KNPressable(action: { set(!on) }, radius: 9, focusGap: -1) { _ in
            ZStack(alignment: .topLeading) {
                RoundedRectangle(cornerRadius: 7).fill(on ? kn.fill : SessionInk.well)
                    .overlay { if !on { RoundedRectangle(cornerRadius: 7).strokeBorder(KN.color(0x8A99A3), lineWidth: 1.5) } }
                    .frame(width: 46, height: 26).offset(x: 1, y: 9)
                RoundedRectangle(cornerRadius: 4).fill(on ? kn.onFill : SessionInk.quiet)
                    .frame(width: 18, height: 18).offset(x: on ? 25 : 5, y: 13)
            }
            .frame(width: 48, height: 44, alignment: .topLeading)
            .opacity(enabled ? 1 : 0.45)
            .animation(reduce ? nil : .easeOut(duration: 0.2), value: on)
        }
        .disabled(!enabled)
        .accessibilityRepresentation { Toggle(isOn: Binding(get: { on }, set: set)) { Text(verbatim: label) }.disabled(!enabled) }
    }
}

struct PanelButton: View {
    enum Kind { case outline, bare, primary }
    let title: String
    var icon: KN.Icon?
    var kind: Kind = .outline
    /// Le côté intérieur, en part de la taille du texte.
    var inset: CGFloat = 1.05
    /// Un cran plus petit, dans une phrase.
    var small = false
    var enabled = true
    /// Retour la choisit : l'anneau du clavier est déjà sur elle.
    var ringed = false
    /// Toute la largeur.
    var wide = false
    let action: () -> Void
    @Environment(\.knDeck) private var deck
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: action, radius: 6, focusGap: -3) { s in
            let ink = kind == .primary ? kn.onFill : kind == .bare ? (s.hover ? .white : kn.textSecond) : kn.text
            HStack(spacing: (small ? 6.55 : 7.275) * u) {
                if let icon { KNIcon(icon, side: (small ? 17.55 : 19.497) * u, color: ink, filled: icon == .rec) }
                KNText(title, .custom(small ? 13.1 : 14.55, weight: 600, leading: 1.35), color: ink, maxLines: 1)
            }
            .fixedSize()
            .padding(.horizontal, (small ? 3.93 : 14.55 * (kind == .bare ? 0.8 : inset)) * u)
            .frame(maxWidth: wide ? .infinity : nil, minHeight: 44)
            .background {
                switch kind {
                case .primary: KNCutShape(radius: 6, chamfer: 9).fill(s.pressed ? kn.fillPress : s.hover ? kn.fillHover : kn.fill)
                case .outline:
                    RoundedRectangle(cornerRadius: 6).fill(s.hover ? SessionInk.soft : .clear)
                        .overlay { RoundedRectangle(cornerRadius: 6).strokeBorder(SessionInk.edge, lineWidth: 1) }
                case .bare: RoundedRectangle(cornerRadius: 6).fill(s.hover ? SessionInk.soft : .clear)
                }
            }
            .overlay { if ringed, deck == nil { RoundedRectangle(cornerRadius: 5).strokeBorder(.white, lineWidth: 2).padding(1).allowsHitTesting(false) } }
            .clipShape(KNCutShape(radius: 6, chamfer: kind == .primary ? 9 : 0))
            .opacity(enabled ? 1 : 0.45)
        }
        .disabled(!enabled)
        .accessibilityLabel(Text(verbatim: title))
    }
}

/// Une pastille qui s'enfonce : « Auto » du débit, un droit d'invité.
struct PanelPill: View {
    let title: String
    var icon: KN.Icon?
    var on = false
    var bare = false
    var enabled = true
    let action: () -> Void
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 7, focusGap: -3) { s in
            let ink: Color = on || s.hover ? .white : SessionInk.quiet
            HStack(spacing: 5.52 * u) {
                if let icon { KNIcon(icon, side: 18.49 * u, color: ink) }
                KNText(title, .custom(13.8, weight: 560, leading: 1.35), color: ink, maxLines: 1)
            }
            .fixedSize()
            .padding(.horizontal, 11.73 * u)
            .frame(minHeight: 44)
            .background(on ? SessionInk.chosen : .clear, in: RoundedRectangle(cornerRadius: 7))
            .overlay { if !bare { RoundedRectangle(cornerRadius: 7).strokeBorder(SessionInk.line, lineWidth: 1) } }
        }
        .disabled(!enabled)
        .accessibilityLabel(Text(verbatim: title))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Un curseur, de 0 à 1.
struct PanelSlider: View {
    let label: String
    /// Ce que dit la valeur (« 55 Mbit/s »).
    let spoken: String
    let value: Double
    var step = 0.05
    /// Pendant le geste, puis à la fin.
    let change: (Double, _ done: Bool) -> Void
    @Environment(\.kn) private var kn
    @FocusState private var focused: Bool
    @Environment(\.sessionTouch) private var touch
    @Environment(\.knUnit) private var u

    var body: some View {
        GeometryReader { g in
            let span = g.size.width - 18, x = span * min(1, max(0, value))
            ZStack(alignment: .leading) {
                HStack(spacing: 0) {
                    kn.accent.frame(width: g.size.width * min(1, max(0, value)))
                    KN.color(KN.Fixed.sessionLine, 0.25)
                }
                .frame(height: 4)
                .clipShape(RoundedRectangle(cornerRadius: 2))
                RoundedRectangle(cornerRadius: 4).fill(KN.color(0xF2F5F6)).frame(width: 18, height: 22).offset(x: x)
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { change(min(1, max(0, ($0.location.x - 9) / span)), false) }
                .onEnded { change(min(1, max(0, ($0.location.x - 9) / span)), true) })
        }
        .frame(width: touch == nil ? 172.5 * u : nil, height: 44)
        #if os(macOS)
        .focusable()
        .focused($focused)
        .focusEffectDisabled()
        .knFocusRing(focused, radius: 7, gap: -3)
        .knDeckTarget(radius: 7, gap: -3, slide: { change(min(1, max(0, value + $0 * step)), true) }, press: {})
        .onMoveCommand { d in
            if d == .left || d == .down { change(max(0, value - step), true) } else { change(min(1, value + step), true) }
        }
        #endif
        .accessibilityRepresentation {
            Slider(value: Binding(get: { value }, set: { change($0, true) }), in: 0...1, step: step) { Text(verbatim: label) }
                .accessibilityValue(Text(verbatim: spoken))
        }
    }
}

/// Un curseur nommé et sa valeur écrite.
struct PanelDial: View {
    let name: String
    var help: String?
    var ruled = true
    /// « Auto » : enfoncé quand l'app choisit.
    var auto: (on: Bool, title: String, act: () -> Void)?
    let spoken: String
    let value: Double
    var step = 0.05
    let change: (Double, _ done: Bool) -> Void
    @Environment(\.sessionTouch) private var touch
    @Environment(\.sessionTight) private var tight
    @Environment(\.knUnit) private var u
    var body: some View {
        if touch != nil { slim } else { row }
    }

    /// Au doigt : le nom, puis le curseur prend toute la place.
    private var slim: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 15 * u) {
                KNText(name, .rowName, maxLines: 1).fixedSize()
                HStack(spacing: 12 * u) {
                    if let auto { PanelPill(title: auto.title, on: auto.on, action: auto.act) }
                    slider(50)
                    KNText(spoken, .figure(12.6), maxLines: 1).fixedSize().frame(minWidth: 70.56 * u, alignment: .trailing)
                }
            }
            // En grand texte, le curseur garde sa course sur sa propre ligne.
            VStack(alignment: .leading, spacing: 2 * u) {
                HStack(spacing: 12 * u) { KNText(name, .rowName); Spacer(minLength: 0); KNText(spoken, .figure(12.6), maxLines: 1).fixedSize() }
                HStack(spacing: 12 * u) {
                    if let auto { PanelPill(title: auto.title, on: auto.on, action: auto.act) }
                    slider(30)
                }
            }
        }
        .padding(.vertical, tight ? 0 : 4.5 * u)
        .frame(minHeight: (tight ? 44 : 52) + (ruled ? 1 : 0))
        .padding(.top, ruled ? 1 : 0)
        .overlay(alignment: .top) { if ruled { PanelHair(ink: SessionInk.hair) } }
        .knPiece()
        .accessibilityElement(children: .contain)
    }

    private func slider(_ least: CGFloat) -> some View {
        PanelSlider(label: name, spoken: spoken, value: value, step: step, change: change).frame(minWidth: least * u, idealWidth: least * u, maxWidth: .infinity)
    }

    private var row: some View {
        // Sans aide, le nom tient en un mot : la rangée tient dans une fenêtre étroite.
        PanelRow(name: name, help: help, ruled: ruled, gap: help == nil ? 4.8 : 15) {
            HStack(spacing: 12 * u) {
                if let auto { PanelPill(title: auto.title, on: auto.on, action: auto.act) }
                PanelSlider(label: name, spoken: spoken, value: value, step: step, change: change)
                KNText(spoken, .figure(12.6), maxLines: 1).fixedSize().frame(minWidth: 88.2 * u, alignment: .trailing)
            }
        }
    }
}
