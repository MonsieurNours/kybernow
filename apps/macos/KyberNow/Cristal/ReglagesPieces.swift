// Les pièces des réglages de la 0.90 : une ligne, sa liste, son titre, ses
// repères. Le dessin seul ; ce qu'elles montrent vient de `ComputerDesk` et de
// `AppDesk`, pareil dans la vitrine et dans l'app.

import KyberKit
import SwiftUI

func rg(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

/// Une ligne de réglage : ce que c'est, ce que cela change, et de quoi le changer.
struct RgRow: Identifiable {
    let id: String
    var title: String
    var help: String = ""
    /// « À partir de la prochaine connexion ».
    var later = false
    /// La commande sous le texte, sur toute la largeur.
    var stack = false
    /// Entre le texte et la commande dessous, et les marges de la ligne ; nil : celles de la liste.
    var gap: CGFloat?
    var top: CGFloat?
    var bottom: CGFloat?
    /// Montré, pas réglable pour l'instant.
    var off = false
    /// Au téléphone, la commande passe sous le texte, sauf celle-ci : un interrupteur, un mot.
    var beside = false
    var control: AnyView = AnyView(EmptyView())
    /// Sous la ligne : un détail, un avis.
    var below: AnyView?
}

struct RgTitle: View {
    let text: String
    @Environment(\.rgPhone) private var phone
    init(_ text: String) { self.text = text }
    var body: some View { KNText(text, .custom(16.5, weight: 620, width: 106, leading: 1.25, tracking: -0.006), wrap: phone ? .plain : .pretty).accessibilityAddTraits(.isHeader) }
}

struct RgHelp: View {
    let text: String
    var size: CGFloat = 15
    var most: CGFloat? = 555
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ text: String, size: CGFloat = 15, most: CGFloat? = 555) { self.text = text; self.size = size; self.most = most }
    var body: some View {
        KNText(text, .custom(size, leading: 1.38), color: kn.muted).frame(maxWidth: most.map { $0 * u }, alignment: .leading)
    }
}

/// Un petit mot sous un nom ; sa ligne garde la hauteur du texte courant.
struct RgSmall: View {
    let text: String
    var size: CGFloat = 14.5
    var line: CGFloat = 23.2
    @Environment(\.kn) private var kn
    /// Étroit, il passe à la ligne : rien n'est coupé.
    @Environment(\.rgPhone) private var phone
    init(_ text: String, size: CGFloat = 14.5, line: CGFloat = 23.2) { self.text = text; self.size = size; self.line = line }
    var body: some View { KNText(text, .custom(size, leading: line / size), color: kn.muted, maxLines: phone ? 3 : 1) }
}

/// Ce que le choix veut dire, sous la commande.
struct RgEffect: View {
    let text: String
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ text: String) { self.text = text }
    var body: some View { KNText(text, .custom(15, leading: 1.38), color: kn.textSecond).padding(.top, 9 * u) }
}

/// Une mise en garde, avec son éclat ambre.
struct RgWarn: View {
    let text: String
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ text: String) { self.text = text }
    var body: some View {
        KNText(text, .custom(15, leading: 1.38), color: kn.warn)
            .padding(.leading, 15 * u)
            .overlay(alignment: .topLeading) {
                Path { $0.addLines([CGPoint(x: 8, y: 0), CGPoint(x: 8, y: 8), CGPoint(x: 0, y: 8)]); $0.closeSubpath() }
                    .fill(kn.warn).frame(width: 8, height: 8).scaleEffect(u, anchor: .topLeading).offset(y: 6.3 * u).accessibilityHidden(true)
            }
    }
}

struct RgLineView: View {
    let row: RgRow
    let first: Bool
    /// Listes serrées de la rubrique Image.
    let tight: Bool
    let aimed: Bool
    @Environment(\.rgMeasures) private var measures
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: (phone ? 8 : 4) * u) {
            if row.stack || phone && !row.beside {
                VStack(alignment: .leading, spacing: (row.gap.map { phone ? $0 + 4 : $0 } ?? (tight && row.stack ? 9 : phone ? 8 : 4)) * u) {
                    words
                    control.frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                HStack(alignment: .center, spacing: (phone ? 16 : 32) * u) {
                    words.frame(maxWidth: .infinity, alignment: .leading)
                    control.fixedSize(horizontal: true, vertical: false)
                }
            }
            if let below = row.below { below }
        }
        .padding(.top, (row.top ?? (tight && row.stack ? 15 : 13)) * u).padding(.bottom, (row.bottom ?? (tight && row.stack ? 18 : 13)) * u)
        .frame(maxWidth: .infinity, minHeight: 76 * u - (first ? 0 : 1), alignment: .leading)
        .background { if aimed { RgAimed() } }
        .padding(.top, first ? 0 : 1)
        .overlay(alignment: .top) { if !first { kn.line.frame(height: 1) } }
        .background { if measures { GeometryReader { g in Color.clear.preference(key: RgTops.self, value: [row.id: g.frame(in: .named("rg.content")).minY]) } } }
        .accessibilityElement(children: .contain)
        .id(row.id)
    }

    private var control: some View {
        row.control.modifier(RgInert(on: row.off))
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 0) {
            RgTitle(row.title)
            if !row.help.isEmpty { RgHelp(row.help).padding(.top, 3 * u) }
            if row.later {
                HStack(spacing: 7 * u) {
                    KNIcon(.horloge, side: KNIcon.side(for: 13) * u, color: kn.accent)
                    KNText(rg("prochaine"), .custom(14, leading: 1.38), color: kn.textSecond, maxLines: 1)
                }
                .padding(.top, 6 * u)
            }
        }
    }
}

/// Le réglage trouvé par la recherche s'éclaire, puis s'éteint.
private struct RgAimed: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @State private var lit = true
    var body: some View {
        kn.accent.opacity(lit ? 0.13 : 0).padding(.horizontal, -14 * u)
            .onAppear { withAnimation(.easeOut(duration: 1.08).delay(1.32)) { lit = false } }
    }
}

struct RgList: View {
    let rows: [RgRow]
    var tight = false
    @Environment(\.rgAim) private var aim
    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.element.id) { i, r in
                RgLineView(row: r, first: i == 0, tight: tight, aimed: aim == r.id).knPiece(settles: true)
            }
        }
    }
}

extension EnvironmentValues {
    /// Le réglage que la recherche vient de trouver.
    @Entry var rgAim: String?
    @Entry var rgMeasures = false
    /// Les réglages au téléphone : une colonne, la commande sous son texte.
    @Entry var rgPhone = false
}

/// Montré, pas réglable : tout s'éteint à moitié, sans changer de couleur.
struct RgInert: ViewModifier {
    let on: Bool
    func body(content: Content) -> some View { content.transformEnvironment(\.knInert) { if on { $0 = true } }.disabled(on).opacity(on ? 0.45 : 1) }
}

/// Des commandes côte à côte ; au téléphone, elles passent à la ligne.
struct RgControls<Content: View>: View {
    var spacing: CGFloat = 10
    @ViewBuilder let content: () -> Content
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone
    var body: some View {
        if phone { Flow(spacing: spacing * u, line: spacing * u) { content() } } else { HStack(spacing: spacing * u) { content() } }
    }
}

/// Deux parties côte à côte ; au téléphone, l'une sous l'autre.
struct RgColumns<Content: View>: View {
    var alignment = VerticalAlignment.top
    let spacing: CGFloat
    var gap: CGFloat = 16
    @ViewBuilder let content: () -> Content
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone
    var body: some View {
        let layout = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: gap * u)) : AnyLayout(HStackLayout(alignment: alignment, spacing: spacing * u))
        layout { content() }
    }
}

/// Un grand schéma : il n'est pas dessiné au téléphone.
struct RgSectionScene: View {
    let desk: ComputerDesk
    let section: RgSection
    @Environment(\.rgPhone) private var phone
    var body: some View { if !phone { desk.scene(section) } }
}

extension View {
    /// Une liste née de son bouton le reste sur iPhone, au lieu de devenir une feuille.
    @ViewBuilder func rgPopover() -> some View {
        #if os(iOS)
        presentationCompactAdaptation(.popover)
        #else
        self
        #endif
    }
    /// Une largeur du Mac ; au téléphone, toute la place.
    func rgWidth(_ w: CGFloat) -> some View { modifier(RgWidth(w: w)) }
}

private struct RgWidth: ViewModifier {
    let w: CGFloat
    @Environment(\.rgPhone) private var phone
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View { if phone { content.frame(maxWidth: .infinity, alignment: .leading) } else { content.frame(width: w * u, alignment: .leading) } }
}

/// Un titre de groupe et son filet.
struct RgGroup: View {
    let title: String
    var top: CGFloat = 30
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNText(title, .title(18), maxLines: 1)
            .padding(.bottom, 11 * u)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .bottom) { kn.lineStrong.frame(height: 1) }
            .padding(.top, top * u)
            .accessibilityAddTraits(.isHeader)
            .knPiece(settles: true)
    }
}

/// Un interrupteur et son mot.
struct RgSwitch: View {
    let label: String
    let on: Bool
    let change: (Bool) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone
    var body: some View {
        HStack(spacing: 10 * u) {
            if !phone { RgState(rg(on ? "yes" : "no"), color: kn.muted, weight: 500).accessibilityHidden(true) }
            KNToggle(label: label, isOn: on, change: change)
        }
    }
}

struct RgState: View {
    let text: String
    var dot: KNDot.State?
    var color: Color?
    var weight: CGFloat = 550
    var icon: KN.Icon?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ text: String, dot: KNDot.State? = nil, color: Color? = nil, weight: CGFloat = 500, icon: KN.Icon? = nil) {
        self.text = text; self.dot = dot; self.color = color; self.weight = weight; self.icon = icon
    }
    var body: some View {
        HStack(spacing: 9 * u) {
            if let dot { KNDot(state: dot, text: 15 * u) }
            if let icon { KNIcon(icon, side: KNIcon.side(for: 14) * u, color: kn.muted) }
            KNText(text, .custom(15, weight: weight), color: color ?? kn.muted, maxLines: 1)
        }
        .accessibilityElement(children: .combine)
    }
}

/// À qui vaut un réglage : la moitié claire, l'ordinateur ; la moitié de cristal, cet appareil.
struct RgScope: View {
    let computer: Bool
    let side: CGFloat
    @Environment(\.kn) private var kn
    var body: some View {
        Canvas { c, size in
            let k = size.width / 50
            c.scaleBy(x: k, y: k)
            c.translateBy(x: 1, y: 1)
            let top = KN.path(KN.Mark.topLeft), bottom = KN.path(KN.Mark.bottomRight)
            let quiet = StrokeStyle(lineWidth: 2.5)
            if computer {
                c.fill(top, with: .color(kn.dark ? kn.plaster : kn.textSecond))
                c.stroke(bottom, with: .color(kn.faint), style: quiet)
            } else {
                c.stroke(top, with: .color(kn.faint), style: quiet)
                c.fill(bottom, with: .color(kn.accent))
            }
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}

/// Une case de choix : le petit carré du symbole.
struct RgBox: View {
    let on: Bool
    var refused = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let r = RoundedRectangle(cornerRadius: 4 * u, style: .circular)
        Group {
            if refused {
                Path { $0.move(to: CGPoint(x: 0, y: 16 * u)); $0.addLine(to: CGPoint(x: 16 * u, y: 0)) }.stroke(kn.faint, lineWidth: 1.6 * u).clipShape(r)
            } else if on {
                r.fill(LinearGradient(stops: [.init(color: kn.dark ? kn.plaster : kn.textSecond, location: 0.45), .init(color: .clear, location: 0.45),
                                              .init(color: .clear, location: 0.55), .init(color: kn.accent, location: 0.55)], startPoint: .topLeading, endPoint: .bottomTrailing))
            } else {
                r.strokeBorder(kn.faint, lineWidth: 1.6 * u)
            }
        }
        .frame(width: 16 * u, height: 16 * u)
    }
}

/// Un choix parmi quelques mots, tiré d'un réglage.
struct RgChoice: View {
    let label: String
    let titles: [String]
    let selection: Int?
    var refused: Set<Int> = []
    var order: [Int]?
    /// Serré sur toute la largeur (rubrique Image).
    var wide = false
    var padding: CGFloat?
    let choose: (Int) -> Void
    @Environment(\.rgPhone) private var phone
    var body: some View {
        KNChoice(label: label, options: (order ?? Array(titles.indices)).map { .init(id: $0, title: titles[$0], enabled: !refused.contains($0)) },
                 selection: selection, padding: phone ? 5 : padding ?? (wide ? 10 : KN.Size.fieldPadding), strikes: true, narrow: phone, choose: choose)
            .fixedSize(horizontal: !wide && !phone, vertical: true)
    }
}

/// Un curseur : la piste, sa part remplie, ce que le réseau a tenu, et la
/// poignée à deux moitiés. `value`, `limit` : de 0 à 1.
struct RgSlider: View {
    let label: String
    let spoken: String
    let value: Double
    var limit: Double = 1
    var step: Double = 0.02
    let change: (Double, Bool) -> Void
    @State private var held: Double?
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width, v = held ?? value
            ZStack(alignment: .topLeading) {
                Canvas { c, size in
                    let r = CGRect(origin: .zero, size: size)
                    c.clip(to: Path(roundedRect: r, cornerRadius: 2 * u))
                    c.fill(Path(r), with: .color(kn.line))
                    // Au-delà de ce que le réseau a tenu : des hachures ambre.
                    if limit < 1 {
                        var x = -size.height
                        while x < size.width { var p = Path(); p.move(to: CGPoint(x: x, y: size.height)); p.addLine(to: CGPoint(x: x + size.height, y: 0)); c.stroke(p, with: .color(kn.warn), lineWidth: 2 * u); x += 9.9 * u }
                    }
                    c.fill(Path(CGRect(x: 0, y: 0, width: size.width * limit, height: size.height)), with: .color(kn.lineStrong))
                    c.fill(Path(CGRect(x: 0, y: 0, width: size.width * v, height: size.height)), with: .color(kn.accent))
                }
                .frame(height: 12 * u).offset(y: 16 * u)
                let thumb = RoundedRectangle(cornerRadius: 5 * u, style: .circular)
                thumb.fill(LinearGradient(stops: [.init(color: kn.text, location: 0.46), .init(color: kn.background, location: 0.46),
                                                  .init(color: kn.background, location: 0.54), .init(color: kn.accent, location: 0.54)],
                                          startPoint: UnitPoint(x: -0.136, y: 0.088), endPoint: UnitPoint(x: 1.136, y: 0.912)))
                    .background { RoundedRectangle(cornerRadius: 8 * u, style: .circular).fill(kn.background).padding(-3 * u) }
                    .frame(width: 22 * u, height: 34 * u)
                    .knFocusRing(focused, radius: 5 * u, gap: 5)
                    .offset(x: w * v - 11 * u, y: 5 * u)
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { g in let n = min(1, max(0, g.location.x / w)); held = n; change(n, false) }
                .onEnded { g in held = nil; change(min(1, max(0, g.location.x / w)), true) })
        }
        .frame(height: 44 * u)
        .focusable(enabled).focused($focused).focusEffectDisabled()
        #if os(macOS)
        .onMoveCommand { d in change(min(1, max(0, value + (d == .right || d == .up ? step : -step))), true) }
        #endif
        .accessibilityElement()
        .accessibilityLabel(Text(verbatim: label))
        .accessibilityValue(Text(verbatim: spoken))
        .accessibilityAdjustableAction { d in change(min(1, max(0, value + (d == .increment ? step : -step))), true) }
    }
}

/// Un petit bouton rond de ligne : lire, supprimer, montrer.
struct RgIconButton: View {
    let icon: KN.Icon
    let label: String
    var color: Color?
    var filled = false
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 8 * u) { s in
            KNIcon(icon, side: KNIcon.side(for: 16) * u, color: color ?? (s.hover ? kn.text : kn.muted), filled: filled)
                .frame(width: 44 * u, height: 44 * u)
                .background { RoundedRectangle(cornerRadius: 8 * u, style: .circular).fill(s.hover ? kn.surface : .clear) }
        }
        .accessibilityLabel(Text(verbatim: label)).help(label)
    }
}

/// Une liste déroulante, née de son bouton.
struct RgPicker: View {
    let label: String
    let titles: [String]
    let selection: Int?
    /// Le texte du bouton, s'il n'est pas celui du choix.
    var face: String?
    var small = true
    let choose: (Int) -> Void
    @State private var open = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: { open.toggle() }, radius: 8 * u) { s in
            HStack(spacing: 10 * u) {
                KNText(face ?? selection.flatMap { titles.indices.contains($0) ? titles[$0] : nil } ?? "–", .custom(14.5, weight: 550), maxLines: 1)
                KNIcon(.bas, side: KNIcon.side(for: 12) * u, color: kn.muted).rotationEffect(.degrees(open ? 180 : 0))
            }
            .fixedSize()
            .padding(.horizontal, 12 * u).frame(minHeight: 44 * u)
            .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(s.hover ? kn.surface : kn.band).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) } }
        }
        .accessibilityLabel(Text(verbatim: label + ", " + (selection.flatMap { titles.indices.contains($0) ? titles[$0] : nil } ?? "")))
        .popover(isPresented: $open, arrowEdge: .bottom) { RgMenu(titles: titles, selection: selection) { open = false; choose($0) }.environment(\.kn, kn).environment(\.knUnit, u).rgPopover() }
    }
}

struct RgMenu: View {
    let titles: [String]
    let selection: Int?
    let choose: (Int) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let ground = kn.dark ? kn.relief : kn.surface
        VStack(spacing: 0) {
            ForEach(Array(titles.enumerated()), id: \.offset) { i, title in
                KNPressable(action: { choose(i) }, radius: 7 * u, focusGap: -2) { s in
                    HStack(spacing: 20 * u) {
                        KNText(title, .custom(15, weight: 550), maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                        if i == selection { KNIcon(.ok, side: KNIcon.side(for: 14) * u, color: kn.accent) }
                    }
                    .padding(.horizontal, 12 * u).frame(minHeight: 44 * u)
                    .background { RoundedRectangle(cornerRadius: 7 * u, style: .circular).fill(s.hover ? kn.accent.opacity(0.14) : .clear) }
                }
                .accessibilityAddTraits(i == selection ? .isSelected : [])
            }
        }
        .padding(5 * u)
        .frame(minWidth: 180 * u)
        .fixedSize()
        .background(ground)
    }
}
