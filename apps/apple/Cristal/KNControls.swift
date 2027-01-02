// Les commandes de la 0.90 : boutons, choix à repère, interrupteurs, champs,
// lignes de menu. Tailles et rayons : brand/v3 (`KN.Size`, `KN.Radius`).

import SwiftUI

// MARK: - Focus

/// Le contour du focus : deux points de la teinte, à trois points du bord.
private struct KNFocusRing: ViewModifier {
    let on: Bool
    var radius: CGFloat = KN.Radius.control
    var gap: CGFloat = KN.Size.focusGap
    @Environment(\.kn) private var kn
    func body(content: Content) -> some View {
        content.overlay {
            if on {
                RoundedRectangle(cornerRadius: max(0, radius + gap), style: .circular)
                    .strokeBorder(kn.accent, lineWidth: KN.Size.focusWidth)
                    .padding(-(gap + KN.Size.focusWidth))
                    .allowsHitTesting(false)
            }
        }
    }
}

extension View {
    func knFocusRing(_ on: Bool, radius: CGFloat = KN.Radius.control, gap: CGFloat = KN.Size.focusGap) -> some View {
        modifier(KNFocusRing(on: on, radius: radius, gap: gap))
    }
}

/// À la télé : la commande d'une surface qui a le focus.
/// Une commande perd le focus avant ou après que la suivante le prenne : on ne conclut qu'ensuite.
@MainActor final class KNFocusSpy {
    private var holder: UUID?
    private(set) var inside = false
    /// Ce qui avait le focus a disparu sous lui : personne n'a voulu partir.
    private(set) var lost = false
    private var last: UUID?
    /// Le focus entre ou sort ; `lost` dit s'il est sorti tout seul.
    var changed: (Bool) -> Void = { _ in }
    /// Un autre panneau s'ouvre : ce qui part avec l'ancien n'est pas perdu.
    func forget() { if holder == nil { (last, lost) = (nil, false) } }
    func gone(_ id: UUID) {
        if id == last { lost = true }
        moved(id, false)
    }
    func moved(_ id: UUID, _ on: Bool) {
        if on { (holder, last, lost) = (id, id, false) } else if holder == id { holder = nil }
        DispatchQueue.main.async { [weak self] in
            guard let self, inside != (holder != nil) || lost && holder == nil else { return }
            inside = holder != nil
            changed(inside)
        }
    }
}

extension EnvironmentValues {
    @Entry var knFocusSpy: KNFocusSpy? = nil
    /// À la télé : cette commande prend le focus en arrivant (le choix sûr d'une question).
    @Entry var knFocusHere = false
    /// À la télé : le nom de la commande où le focus doit entrer (`knNamed`).
    @Entry var knWanted: String? = nil
    /// À la télé : hors d'usage, mais encore atteignable ; éteindre celle qui a le focus l'enverrait ailleurs.
    @Entry var knOff = false
    /// Tout un ensemble hors d'usage, éteint d'un bloc : ses commandes gardent leurs couleurs.
    @Entry var knInert = false
    /// Les boutons d'une feuille de téléphone prennent toute la largeur.
    @Entry var knWide = false
}

/// Où en est une commande : survolée, enfoncée, utilisable.
struct KNPress {
    var hover = false, pressed = false, enabled = true
    /// À la télé : elle a le focus.
    var lit = false
}

/// Une commande quelconque, sans dessin à elle : survol, appui, clavier et
/// focus sont dits à son contenu.
struct KNPressable<Label: View>: View {
    let action: () -> Void
    var radius: CGFloat = KN.Radius.control
    var focusGap: CGFloat = KN.Size.focusGap
    /// Son nom, pour l'essai qui vérifie que chaque bouton se touche.
    var name = ""
    /// L'action principale d'une page : elle se voit sans défiler.
    var main = false
    @ViewBuilder let label: (KNPress) -> Label
    @State private var hover = false
    @FocusState private var focused: Bool
    @Environment(\.isEnabled) private var able
    @Environment(\.knInert) private var inert
    @Environment(\.knFocusSpy) private var spy
    @Environment(\.knFocusHere) private var here
    @Environment(\.knOff) private var off
    @State private var token = UUID()
    private var enabled: Bool { (able || inert) && !off }
    /// À la télé, celui qui a le focus se remplit de clair ; ailleurs, un anneau l'entoure.
    private var lit: Bool {
        #if os(tvOS)
        focused
        #else
        false
        #endif
    }

    var body: some View {
        Button { if !off { action() } } label: { EmptyView() }
            .buttonStyle(Style(hover: hover, enabled: enabled, lit: lit, label: label))
            .focused($focused)
            .focusEffectDisabled()
            .knFocusRing(focused && !lit, radius: radius, gap: focusGap)
            .knDeckTarget(radius: radius, gap: focusGap, press: action)
            #if os(tvOS)
            .onChange(of: focused) { _, on in spy?.moved(token, on) }
            .onDisappear { spy?.gone(token) }
            .task(id: here) {
                guard here else { return }
                for _ in 0 ..< 12 where !focused {
                    focused = true
                    do { try await Task.sleep(for: .milliseconds(80)) } catch { return }
                }
            }
            #else
            .onHover { hover = $0 }
            #endif
            #if DEBUG && os(iOS)
            .modifier(KNTouchSpot(name: name, main: main))
            #endif
    }

    private struct Style: ButtonStyle {
        let hover, enabled, lit: Bool
        let label: (KNPress) -> Label
        func makeBody(configuration: Configuration) -> some View {
            label(KNPress(hover: hover && enabled, pressed: configuration.isPressed && enabled, enabled: enabled, lit: lit))
                .contentShape(Rectangle())
                .animation(.easeInOut(duration: KN.Motion.componentHover / 1000), value: hover)
        }
    }
}

// MARK: - Boutons

/// Un contour seul, de cette couleur, même posé sur l'image.
private struct KNOutlineKey: EnvironmentKey { static let defaultValue: Color? = nil }
extension EnvironmentValues { var knOutline: Color? { get { self[KNOutlineKey.self] } set { self[KNOutlineKey.self] = newValue } } }

/// Au téléphone : le texte d'un bouton de toute la largeur passe à la ligne plutôt que d'être coupé.
private struct KNButtonWrapsKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues { var knButtonWraps: Bool { get { self[KNButtonWrapsKey.self] } set { self[KNButtonWrapsKey.self] = newValue } } }

#if DEBUG && os(iOS)
/// Vitrine : où sont les boutons, pour l'essai qui vérifie que chacun est entier et se touche.
@MainActor final class KNTouchSpots {
    static let shared = KNTouchSpots()
    /// Seulement pendant l'essai.
    var on = false
    struct Spot: Equatable {
        let name: String, main: Bool, words: Bool, frame: CGRect
        /// Ce que montre la page qui défile et le contient ; nil : il ne défile pas.
        let seen: CGRect?
        /// Dans une rangée qui glisse de côté.
        let slides: Bool
    }
    var spots: [UUID: Spot] = [:]
}
struct KNTouchSpot: ViewModifier {
    let name: String
    let main: Bool
    /// Un texte, pas un bouton : il doit seulement tenir en largeur.
    var words = false
    @State private var id = UUID()
    @Environment(\.knDefaultKeys) private var front
    func body(content: Content) -> some View {
        if KNTouchSpots.shared.on {
            content.background {
                GeometryReader { g in
                    let f = g.frame(in: .global)
                    let spot = KNTouchSpots.Spot(name: name, main: main, words: words, frame: f, seen: g.bounds(of: .scrollView(axis: .vertical)).map { $0.offsetBy(dx: f.minX, dy: f.minY) },
                                                 slides: g.bounds(of: .scrollView(axis: .horizontal)) != nil)
                    Color.clear
                        .onChange(of: spot, initial: true) { _, s in put(front ? s : nil) }
                        .onChange(of: front) { _, on in put(on ? spot : nil) }
                }
            }
            .onDisappear { put(nil) }
        } else { content }
    }
    private func put(_ s: KNTouchSpots.Spot?) { KNTouchSpots.shared.spots[id] = s }
}
#endif

/// Une page qui vient de paraître : un appui déjà parti n'y fait rien (docs/link-ui.md). Elle reçoit
/// l'action et décide ; vide, le bouton agit tout de suite.
private struct KNGateKey: EnvironmentKey {
    static let defaultValue: ((_ action: () -> Void) -> Void)? = nil
}

extension EnvironmentValues {
    var knGate: ((_ action: () -> Void) -> Void)? {
        get { self[KNGateKey.self] }
        set { self[KNGateKey.self] = newValue }
    }
}

struct KNButton: View {
    enum Kind { case primary, outline, bare }
    enum Size { case regular, small, large }

    let title: String
    var icon: KN.Icon?
    var trailing: KN.Icon?
    var kind: Kind = .outline
    var size: Size = .regular
    /// Une touche dessinée après le nom (« ⌘K »).
    var key: String?
    /// Marge de côté propre à un écran.
    var padding: CGFloat?
    var fontSize: CGFloat?
    /// Hauteur propre à un écran.
    var height: CGFloat?
    /// Côté du picto, en part de sa taille d'office.
    var iconScale: CGFloat = 1
    /// Prend toute la largeur proposée.
    var wide = false
    /// Son texte, en couleur : une nouvelle à voir.
    var tint: Color?
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knOutline) private var outline
    @Environment(\.knWide) private var fills
    @Environment(\.knButtonWraps) private var wraps

    init(_ title: String, icon: KN.Icon? = nil, trailing: KN.Icon? = nil, kind: Kind = .outline, size: Size = .regular,
         key: String? = nil, padding: CGFloat? = nil, fontSize: CGFloat? = nil, height: CGFloat? = nil, iconScale: CGFloat = 1, wide: Bool = false, tint: Color? = nil, action: @escaping () -> Void) {
        self.tint = tint
        self.title = title
        self.icon = icon
        self.trailing = trailing
        self.kind = kind
        self.size = size
        self.key = key
        self.padding = padding
        self.fontSize = fontSize
        self.height = height
        self.iconScale = iconScale
        self.wide = wide
        self.action = action
    }

    private var text: CGFloat { fontSize ?? (size == .large ? 17 : size == .small ? 14.5 : 15) }
    private var side: CGFloat { padding ?? (size == .large ? KN.Size.buttonLargePadding : kind == .bare ? (size == .small ? KN.Size.buttonSmallPadding : KN.Size.buttonBarePadding) : size == .small ? KN.Size.buttonSmallPadding : KN.Size.buttonPadding) }
    private var tall: CGFloat { height ?? (size == .large ? KN.Size.buttonLargeHeight : KN.Size.buttonHeight) }
    @Environment(\.knGate) private var gate

    var body: some View {
        let flows = wraps && (wide || fills)
        KNPressable(action: { if let gate { gate(action) } else { action() } }, name: title, main: kind == .primary) { s in
            HStack(spacing: text * 0.55 * u) {
                if let icon { KNIcon(icon, side: KNIcon.side(for: text) * iconScale * u, color: ink(s)) }
                KNText(title, .custom(text, weight: kind == .bare ? 550 : 600), color: ink(s), wrap: .balance, maxLines: flows ? nil : 1, align: flows ? .center : .leading)
                    // Un aplat suffit à son texte.
                    .environment(\.knTextShadowOff, kind == .primary)
                    // Servi avant la touche : à égalité, chacun n'aurait que la moitié de la place, et le titre se coupe.
                    .layoutPriority(key == nil ? 0 : 1)
                if let key { KNKey(key).fixedSize().padding(.leading, 2 * u) }
                if let trailing { KNIcon(trailing, side: KNIcon.side(for: text * (size == .small ? 0.9 : 1)) * u, color: ink(s)) }
            }
            .padding(.horizontal, side * u).padding(.vertical, flows ? 6 * u : 0)
            .frame(maxWidth: wide || fills ? .infinity : nil, minHeight: tall * u)
            .background { ground(s) }
        }
        .accessibilityLabel(Text(verbatim: title))
    }

    private func ink(_ s: KNPress) -> Color {
        if !s.enabled { return kn.faint }
        if let tint { return tint }
        switch kind {
        case .primary: return kn.onFill
        case .outline: return kn.text
        case .bare: return s.hover ? kn.text : kn.textSecond
        }
    }

    @ViewBuilder private func ground(_ s: KNPress) -> some View {
        let r = RoundedRectangle(cornerRadius: KN.Radius.control * u, style: .circular)
        let wash = s.pressed ? kn.text.opacity(KN.Mix.press) : s.hover ? kn.text.opacity(KN.Mix.hover) : .clear
        if !s.enabled {
            r.strokeBorder(kn.line, lineWidth: 1)
        } else if kind == .primary {
            KNCutShape(radius: KN.Radius.control * u, chamfer: KN.Chamfer.primaryButton * u)
                .fill(s.pressed ? kn.fillPress : s.hover ? kn.fillHover : kn.fill)
        } else if kind == .outline {
            // Un grand bouton posé sur l'image a un fond ; un petit n'a que son contour.
            r.fill(outline == nil && kn.overPicture && (size == .large || tall >= 46) ? kn.background.opacity(0.42) : .clear)
                .overlay { r.fill(wash) }
                .overlay { r.strokeBorder(outline ?? kn.lineStrong, lineWidth: 1) }
        } else {
            r.fill(wash)
        }
    }
}

/// Une touche du clavier, dessinée.
struct KNKey: View {
    let label: String
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ label: String) { self.label = label }
    var body: some View {
        KNText(label, .custom(12, weight: 500, leading: 1, mono: true), color: kn.muted, maxLines: 1)
            .padding(.horizontal, 6 * u).padding(.vertical, 5 * u)
            .overlay { RoundedRectangle(cornerRadius: 5 * u, style: .circular).strokeBorder(kn.lineStrong, lineWidth: 1) }
            .accessibilityHidden(true)
    }
}

/// Un bouton carré, un picto seul.
struct KNIconButton: View {
    let icon: KN.Icon
    let label: String
    var side: CGFloat = 44
    var picto: CGFloat = KNIcon.side(for: 16)
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: KN.Radius.group * u, name: label) { s in
            KNIcon(icon, side: picto * u, color: s.hover ? kn.text : kn.textSecond)
                .frame(width: side * u, height: side * u)
                .background { RoundedRectangle(cornerRadius: KN.Radius.group * u, style: .circular).fill(s.hover || s.pressed ? kn.text.opacity(s.pressed ? KN.Mix.press : KN.Mix.hover) : .clear) }
        }
        .accessibilityLabel(Text(verbatim: label))
    }
}

// MARK: - Choix

/// Dans une `KNShareRow`, garde sa largeur : la place libre va aux autres (`flex: none`).
struct KNHeld: LayoutValueKey { static let defaultValue = false }

/// Une rangée dont les éléments se partagent la place libre à parts égales
/// (`flex: 1 1 auto`) ; sans largeur imposée, chacun garde la sienne.
struct KNShareRow: Layout {
    var spacing: CGFloat = 0
    /// Trop large, elle passe à la ligne ; chaque ligne partage sa place.
    var wraps = false
    /// Trop large, chacun se resserre et son texte passe à la ligne (téléphone).
    var shrinks = false
    /// Au doigt, aucune part sous cette largeur.
    var least: CGFloat = 0
    /// Entre deux lignes.
    var line: CGFloat = 0

    private func narrow(_ s: [CGSize], _ width: CGFloat) -> [CGFloat]? {
        let all = s.map(\.width).reduce(0, +) + spacing * CGFloat(max(0, s.count - 1))
        guard shrinks, width.isFinite, all > width + 0.5 else { return nil }
        let k = (width - all) / max(1, s.map(\.width).reduce(0, +))
        let fair = s.map { $0.width * (1 + k) }, short = fair.filter { $0 < least }
        guard !short.isEmpty, short.count < fair.count else { return fair }
        // Ce qu'une part trop étroite prend pour arriver à `least`, les autres le rendent, chacune selon sa largeur.
        let owed = short.reduce(CGFloat(0)) { $0 + least - $1 }, wide = fair.filter { $0 >= least }.reduce(0, +)
        return fair.map { $0 < least ? least : $0 * (1 - owed / wide) }
    }

    private func rows(_ s: [CGSize], _ width: CGFloat) -> [Range<Int>] {
        guard wraps, width.isFinite else { return [0..<s.count] }
        var out: [Range<Int>] = [], from = 0, x: CGFloat = 0
        for (i, z) in s.enumerated() {
            if i > from, x + z.width > width + 0.5 { out.append(from..<i); from = i; x = 0 }
            x += z.width + spacing
        }
        return out + [from..<s.count]
    }
    private func natural(_ s: ArraySlice<CGSize>) -> CGFloat { s.map(\.width).reduce(0, +) + spacing * CGFloat(max(0, s.count - 1)) }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let s = subviews.map { $0.sizeThatFits(.unspecified) }, all = rows(s, proposal.width ?? .infinity)
        if let w = proposal.width, let thin = narrow(s, w) {
            return CGSize(width: w, height: zip(subviews, thin).map { $0.sizeThatFits(ProposedViewSize(width: $1, height: nil)).height }.max() ?? 0)
        }
        let least = all.map { natural(s[$0]) }.max() ?? 0
        let w = proposal.width.map { $0.isFinite ? max(least, $0) : least } ?? least
        return CGSize(width: w, height: all.map { s[$0].map(\.height).max() ?? 0 }.reduce(0, +) + line * CGFloat(all.count - 1))
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let s = subviews.map { $0.sizeThatFits(.unspecified) }
        var y = b.minY
        if let thin = narrow(s, b.width) {
            var x = b.minX
            for (i, w) in thin.enumerated() { subviews[i].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: w, height: b.height)); x += w + spacing }
            return
        }
        for row in rows(s, b.width) where !row.isEmpty {
            let held = row.filter { subviews[$0][KNHeld.self] }, more = (b.width - natural(s[row])) / CGFloat(max(1, row.count - held.count)), h = row.count == s.count ? b.height : s[row].map(\.height).max() ?? 0
            // Ce qu'une part trop étroite prend pour arriver à `least`, les autres le rendent.
            let short = row.filter { !held.contains($0) && s[$0].width + more < least }, owed = short.reduce(CGFloat(0)) { $0 + least - s[$1].width - more }
            let back = short.count + held.count == row.count ? 0 : owed / CGFloat(row.count - short.count - held.count)
            var x = b.minX
            for i in row {
                let w = held.contains(i) ? s[i].width : short.contains(i) ? least : s[i].width + more - back
                subviews[i].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: w, height: h))
                x += w + spacing
            }
            y += h + line
        }
    }
}

/// Un choix parmi quelques-uns ; le repère glisse sous celui qui est pris.
struct KNChoice<ID: Hashable>: View {
    struct Option: Identifiable {
        let id: ID
        let title: String
        var enabled = true
    }
    /// Ce que l'on choisit, dit au lecteur d'écran.
    let label: String
    let options: [Option]
    let selection: ID?
    var padding: CGFloat = KN.Size.fieldPadding
    /// Un choix impossible est barré.
    var strikes = false
    /// Au téléphone : toute la largeur, sur deux lignes s'il le faut.
    var narrow = false
    let choose: (ID) -> Void
    @Namespace private var space
    @FocusState private var focused: ID?
    /// Au téléphone, trop large, il passe sur deux rangées.
    @Environment(\.knButtonWraps) private var flows
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        KNShareRow(wraps: flows && !narrow, shrinks: narrow, least: flows ? 40 : 0) {
            ForEach(options) { o in
                Item(title: o.title, on: o.id == selection, padding: padding, struck: strikes && !o.enabled, narrow: narrow) { choose(o.id) }
                    .background {
                        if o.id == selection {
                            RoundedRectangle(cornerRadius: KN.Radius.control * u, style: .circular)
                                .fill(kn.choiceActive)
                                .overlay { RoundedRectangle(cornerRadius: KN.Radius.control * u, style: .circular).strokeBorder(kn.lineStrong, lineWidth: 1) }
                                .matchedGeometryEffect(id: "repere", in: space)
                        }
                    }
                    .focused($focused, equals: o.id)
                    .disabled(!o.enabled)
            }
        }
        .padding(KN.Size.choicePadding * u)
        .background {
            let r = RoundedRectangle(cornerRadius: KN.Radius.group * u, style: .circular)
            r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
        }
        .animation(reduce ? nil : KN.Motion.markerCurve.animation(KN.Motion.markerDuration), value: selection)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: label))
        #if os(macOS)
        .onMoveCommand { d in
            guard let i = options.firstIndex(where: { $0.id == (focused ?? selection) }) else { return }
            let step = d == .right || d == .down ? 1 : -1
            var j = i
            repeat { j = (j + step + options.count) % options.count } while !options[j].enabled && j != i
            focused = options[j].id
            choose(options[j].id)
        }
        #endif
    }

    private struct Item: View {
        let title: String
        let on: Bool
        let padding: CGFloat
        var struck = false
        var narrow = false
        let action: () -> Void
        @Environment(\.kn) private var kn
        @Environment(\.knUnit) private var u
        var body: some View {
            KNPressable(action: action, radius: KN.Radius.control * u, name: title) { s in
                KNText(title, narrow ? .custom(14.5, weight: 550, leading: 1.15) : KNStyle(KN.Text.choice), color: !s.enabled ? kn.faint : on || s.hover ? kn.text : kn.muted, maxLines: narrow ? nil : 1, align: narrow ? .center : .leading)
                    .overlay { if struck { kn.faint.frame(height: 1).offset(y: u) } }
                    .padding(.horizontal, padding * u)
                    .frame(maxWidth: .infinity, minHeight: KN.Size.buttonHeight * u)
            }
            .accessibilityLabel(Text(verbatim: title))
            .accessibilityAddTraits(on ? .isSelected : [])
        }
    }
}

// MARK: - Interrupteur

struct KNToggle: View {
    let label: String
    let isOn: Bool
    let change: (Bool) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        KNPressable(action: { change(!isOn) }, radius: KN.Radius.toggle * u) { s in
            ZStack(alignment: .leading) {
                RoundedRectangle(cornerRadius: KN.Radius.toggle * u, style: .circular)
                    .fill(isOn ? (s.enabled ? kn.fill : kn.faint) : kn.band)
                    .overlay { if !isOn { RoundedRectangle(cornerRadius: KN.Radius.toggle * u, style: .circular).strokeBorder(kn.faint, lineWidth: 1.5) } }
                    .frame(width: KN.Size.toggleWidth * u, height: KN.Size.toggleHeight * u)
                RoundedRectangle(cornerRadius: KN.Radius.knob * u, style: .circular)
                    .fill(isOn ? kn.onFill : kn.faint)
                    .frame(width: KN.Size.toggleKnob * u, height: KN.Size.toggleKnob * u)
                    .offset(x: (4 + (isOn ? KN.Size.toggleTravel : 0)) * u)
            }
            .frame(width: 52 * u, height: 44 * u)
            .animation(reduce ? nil : KN.Curves.out.animation(200), value: isOn)
        }
        .accessibilityRepresentation { Toggle(isOn: Binding(get: { isOn }, set: change)) { Text(verbatim: label) } }
    }
}

// MARK: - Champ

struct KNField: View {
    var title: String?
    var prompt = ""
    @Binding var text: String
    var icon: KN.Icon?
    var secure = false
    /// Le message d'erreur, sous le champ ; le contour devient rouge.
    var error: String?
    /// Vitrine : le repère du champ choisi, sans ouvrir de clavier.
    var marked = false
    /// Contour rouge, le message étant écrit ailleurs.
    var bad = false
    var height: CGFloat = KN.Size.fieldHeight
    var fontSize: CGFloat = 16
    var mono = false
    /// Prêt à taper dès qu'il paraît.
    var starts = false
    var submit: () -> Void = {}
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 6 * u) {
            if let title { KNText(title, KN.Text.fieldLabel).accessibilityHidden(true) }
            Group {
                if secure { SecureField("", text: $text) } else { TextField("", text: $text) }
            }
            .textFieldStyle(.plain)
            .font(Font((mono ? KNStyle.custom(15, mono: true) : KNStyle(KN.Text.field, size: fontSize)).scaled(u).font()))
            .foregroundStyle(kn.text)
            .focused($focused)
            .focusEffectDisabled()
            .onSubmit(submit)
            .background(alignment: .leading) { if text.isEmpty { KNText(prompt, mono ? .custom(15, mono: true) : .custom(fontSize), color: icon == nil ? kn.faint : kn.muted).accessibilityHidden(true) } }
            .padding(.leading, (icon == nil ? KN.Size.fieldPadding : 44) * u)
            .padding(.trailing, KN.Size.fieldPadding * u)
            .frame(height: height * u)
            .background {
                let r = RoundedRectangle(cornerRadius: KN.Radius.field * u, style: .circular)
                r.fill(kn.band).overlay { r.strokeBorder(error == nil && !bad ? kn.lineStrong : kn.bad, lineWidth: error == nil && !bad ? 1 : 1.5) }
            }
            .overlay(alignment: .leading) { if let icon { KNIcon(icon, side: KNIcon.side(for: 16) * u, color: kn.muted).padding(.leading, 14 * u) } }
            .knFocusRing(focused || marked, radius: KN.Radius.field * u)
            .onAppear { if starts { focused = true } }
            .accessibilityLabel(Text(verbatim: title ?? prompt))
            if let error { KNText(error, .custom(14.5, weight: 550), color: kn.bad) }
        }
    }
}

// MARK: - Menu

/// Une ligne de menu : un picto, une phrase.
struct KNMenuRow: View {
    let icon: KN.Icon?
    let title: String
    var detail: String?
    var height: CGFloat = 46
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knButtonWraps) private var wraps

    init(_ title: String, icon: KN.Icon?, detail: String? = nil, height: CGFloat = 46, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.detail = detail
        self.height = height
        self.action = action
    }

    var body: some View {
        KNPressable(action: action, radius: KN.Radius.field * u, focusGap: -2 - KN.Size.focusWidth) { s in
            HStack(spacing: 13 * u) {
                if let icon { KNIcon(icon, side: KNIcon.side(for: 16) * u, color: kn.muted) }
                KNText(title, .body(16, weight: 550), color: s.enabled ? kn.text : kn.faint, maxLines: wraps ? nil : 1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let detail { KNText(detail, .body(14.5), color: kn.muted, maxLines: 1) }
            }
            .padding(.horizontal, 14 * u)
            .frame(minHeight: height * u)
            .background { RoundedRectangle(cornerRadius: KN.Radius.field * u, style: .circular).fill(s.pressed ? kn.text.opacity(KN.Mix.press) : s.hover ? kn.text.opacity(KN.Mix.hover) : .clear) }
        }
        .accessibilityLabel(Text(verbatim: title))
        .knItem()
    }
}

/// La dalle d'une surface : fond plein, bord fin, coin coupé s'il y en a un.
struct KNPanelGround: ViewModifier {
    var radius: CGFloat = KN.Radius.card
    var chamfer: CGFloat = 0
    var strong = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        let shape = KNCutShape(radius: radius * u, chamfer: chamfer * u)
        content
            .background { shape.fill(kn.surface).overlay { shape.strokeBorder(strong ? kn.lineStrong : kn.line, lineWidth: 1) } }
            .contentShape(shape)
    }
}

extension View {
    func knPanel(radius: CGFloat = KN.Radius.card, chamfer: CGFloat = 0, strong: Bool = false) -> some View { modifier(KNPanelGround(radius: radius, chamfer: chamfer, strong: strong)) }
}

/// Un mot bref en bas de la fenêtre. Toujours sombre, quel que soit le thème.
struct KNNotice: View {
    let text: String
    var icon: KN.Icon = .ok
    var warning = false
    var size: CGFloat = 16
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let night = KNPalette(dark: true, tint: kn.tint)
        HStack(spacing: 12 * u) {
            KNIcon(icon, side: KNIcon.side(for: size) * u, color: warning ? night.warn : night.accent)
            KNText(text, .body(size, weight: 550), color: night.text)
        }
        .padding(EdgeInsets(top: 10 * u, leading: 16 * u, bottom: 10 * u, trailing: 20 * u))
        .frame(minHeight: 48 * u)
        .background {
            let r = RoundedRectangle(cornerRadius: KN.Radius.window * u, style: .circular)
            r.fill(night.surface).overlay { r.strokeBorder(night.lineStrong, lineWidth: 1) }
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Images

/// Le bloc en petit, pour une liste : la teinte de l'ordinateur, ou éteint.
/// Le même que `CrystalBlockImage`, au thème de la palette.
struct KNMiniBlock: View {
    let side: CGFloat
    var alive = true
    @Environment(\.kn) private var kn
    var body: some View {
        let glacier = kn.tint == .glacier
        KNImage("p-\(alive ? (glacier ? "glacier" : "spectre") : "eteint")-\(kn.dark ? "nuit" : "jour")")
            .aspectRatio(contentMode: .fit)
            .frame(width: side, height: side)
            .accessibilityHidden(true)
    }
}

/// Une image des produits de `brand/v3`, lue une fois dans le paquet.
struct KNImage: View {
    let name: String
    init(_ name: String) { self.name = name }
    var body: some View {
        if let cg = KNImages.shared.image(name) {
            Image(decorative: cg, scale: 1).resizable().interpolation(.high)
        }
    }
}

final class KNImages: @unchecked Sendable {
    static let shared = KNImages()
    private var made: [String: CGImage] = [:]
    private let lock = NSLock()
    func image(_ name: String) -> CGImage? {
        lock.withLock {
            if let i = made[name] { return i }
            guard let url = Bundle.main.url(forResource: name, withExtension: "webp") ?? Bundle.main.url(forResource: name, withExtension: "png"),
                  let s = CGImageSourceCreateWithURL(url as CFURL, nil), let i = CGImageSourceCreateImageAtIndex(s, 0, nil) else { return nil }
            made[name] = i
            return i
        }
    }
}

/// Le symbole d'un produit, en volume plat : deux moitiés, un trait.
struct KNMark: View {
    enum Product { case link, station, share, kybernow }
    let product: Product
    let side: CGFloat
    @Environment(\.kn) private var kn
    @Environment(\.displayScale) private var scale

    var body: some View {
        // Une marge d'un point : la toile s'arrondit au pixel, pas le dessin.
        GeometryReader { geo in
        let at = geo.frame(in: .global).origin
        Canvas { ctx, _ in
            // La toile se pose sur un pixel ; le dessin garde sa vraie place.
            ctx.translateBy(x: 1 + at.x - (at.x * scale).rounded() / scale, y: 1 + at.y - (at.y * scale).rounded() / scale)
            ctx.scaleBy(x: side / 50, y: side / 50)
            ctx.translateBy(x: 1, y: 1)
            func crystal(_ under: String, _ facets: [(String, UInt32)]?) {
                guard let facets else { return }
                _ = under
                for (d, c) in facets {
                    let p = KN.path(d)
                    ctx.fill(p, with: .color(KN.color(c)))
                    ctx.stroke(p, with: .color(KN.color(c)), lineWidth: KN.Mark.facetStroke)
                }
            }
            let top = product == .station || product == .share || product == .kybernow
            let bottom = product == .link || product == .share || product == .kybernow
            if top { crystal(KN.Mark.topLeftUnder, KN.Mark.topLeftFacets[kn.tint]) } else { ctx.fill(KN.path(KN.Mark.topLeft), with: .color(kn.plaster)) }
            if bottom { crystal(KN.Mark.bottomRightUnder, KN.Mark.bottomRightFacets[kn.tint]) } else { ctx.fill(KN.path(KN.Mark.bottomRight), with: .color(kn.plaster)) }
            var seam = Path()
            seam.move(to: KN.Mark.seam.from)
            seam.addLine(to: KN.Mark.seam.to)
            ctx.stroke(seam, with: .color(kn.sheath), style: StrokeStyle(lineWidth: KN.Mark.sheathWidth, lineCap: .round))
            ctx.stroke(seam, with: .color(KN.color(KN.Fixed.core)), style: StrokeStyle(lineWidth: KN.Mark.coreWidth, lineCap: .round))
        }
        }
        .frame(width: side + 2, height: side + 2)
        .padding(-1)
        .accessibilityHidden(true)
    }
}

/// Le logo de KyberNow Link ou Share : le symbole, le nom, et « Link » sur sa cale.
struct KNLogo: View {
    /// Corps du nom, en points de la maquette.
    var size: CGFloat = 25
    var product = KNMark.Product.link
    var wedge: Color?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let tag = max(0.26 * size, 9)
        HStack(alignment: .top, spacing: 0.34 * size * u) {
            KNMark(product: product, side: 1.042 * size * u).padding(.top, -0.02 * size * u).padding(.leading, -0.02 * size * u)
            VStack(alignment: .trailing, spacing: 0) {
                HStack(spacing: 0) {
                    KNText("Kyber", .custom(size, weight: 480, width: 125, leading: 1), maxLines: 1).fixedSize()
                    KNText("Now", .custom(size, weight: 720, width: 125, leading: 1), maxLines: 1).fixedSize()
                }
                KNText(product == .share ? "SHARE" : "LINK", .custom(tag, weight: 500, leading: 1.42, tracking: 0.02, mono: true), color: kn.textSecond, maxLines: 1).fixedSize()
                    .padding(.leading, 1.55 * tag * u).padding(.trailing, 0.38 * tag * u)
                    .background { LogoWedge(cut: 1.42 * tag * u).fill(wedge ?? kn.line) }
                    .padding(.top, -0.02 * tag * u).padding(.trailing, 0.2 * tag * u)
            }
        }
        .fixedSize()
        .accessibilityElement().accessibilityLabel(Text(verbatim: product == .share ? "KyberNow Share" : "KyberNow Link"))
    }
}

private struct LogoWedge: Shape {
    let cut: CGFloat
    func path(in r: CGRect) -> Path {
        Path { $0.addLines([CGPoint(x: r.minX + cut, y: r.minY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]); $0.closeSubpath() }
    }
}

private struct KNNamed: ViewModifier {
    let name: String
    @Environment(\.knWanted) private var wanted
    @Environment(\.knFocusHere) private var here
    func body(content: Content) -> some View { content.environment(\.knFocusHere, here || wanted == name) }
}

extension View {
    /// Une rangée entière, à la télé : en haut comme en bas, le focus y passe même si
    /// sa commande n'est pas juste au-dessus ou au-dessous.
    @ViewBuilder func knRow() -> some View {
        #if os(tvOS)
        frame(maxWidth: .infinity, alignment: .leading).focusSection()
        #else
        self
        #endif
    }

    /// Un nom par lequel la télé envoie le focus à cette commande.
    @ViewBuilder func knNamed(_ name: String) -> some View {
        #if os(tvOS)
        modifier(KNNamed(name: name))
        #else
        self
        #endif
    }

    /// Hors d'usage. À la télé, la commande garde le focus et ne fait rien.
    @ViewBuilder func knDisabled(_ off: Bool) -> some View {
        #if os(tvOS)
        environment(\.knOff, off).accessibilityRespondsToUserInteraction(!off)
        #else
        disabled(off)
        #endif
    }
}
